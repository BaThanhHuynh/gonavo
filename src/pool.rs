use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;

type TaskFn = unsafe fn(*const (), usize);

#[derive(Clone, Copy)]
struct Job {
    func: TaskFn,
    data: *const (),
    count: usize,
    first: usize,
    steal: bool,
}

unsafe impl Send for Job {}

struct WorkerSlot {
    job: Mutex<Option<Job>>,
    wake: Condvar,
}

struct Shared {
    next: AtomicUsize,
    remaining: AtomicUsize,
    done_lock: Mutex<()>,
    done: Condvar,
    panic: Mutex<Option<Box<dyn Any + Send + 'static>>>,
}

pub struct WorkerPool {
    busy: AtomicBool,
    shared: Arc<Shared>,
    slots: Vec<Arc<WorkerSlot>>,
}

impl WorkerPool {
    fn new(workers: usize) -> Self {
        let shared = Arc::new(Shared {
            next: AtomicUsize::new(0),
            remaining: AtomicUsize::new(0),
            done_lock: Mutex::new(()),
            done: Condvar::new(),
            panic: Mutex::new(None),
        });
        let mut slots = Vec::with_capacity(workers);
        for _ in 0..workers {
            let slot = Arc::new(WorkerSlot {
                job: Mutex::new(None),
                wake: Condvar::new(),
            });
            let worker_shared = Arc::clone(&shared);
            let worker_slot = Arc::clone(&slot);
            if thread::Builder::new()
                .name("gonavo-worker".to_owned())
                .spawn(move || worker_loop(worker_shared, worker_slot))
                .is_ok()
            {
                slots.push(slot);
            }
        }
        Self {
            busy: AtomicBool::new(false),
            shared,
            slots,
        }
    }

    pub fn run<F: Fn(usize) + Sync>(&self, count: usize, work: F) {
        if count <= 1 || self.slots.is_empty() {
            for index in 0..count {
                work(index);
            }
            return;
        }
        if self
            .busy
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            for index in 0..count {
                work(index);
            }
            return;
        }
        struct Reset<'a>(&'a AtomicBool);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _reset = Reset(&self.busy);

        unsafe fn invoke<F: Fn(usize) + Sync>(data: *const (), index: usize) {
            let f = unsafe { &*(data as *const F) };
            f(index);
        }

        let active = (count - 1).min(self.slots.len());
        let steal = count > active + 1;
        if steal {
            self.shared.next.store(active + 1, Ordering::Release);
        }
        self.shared.remaining.store(active, Ordering::Release);
        *self.shared.panic.lock().unwrap() = None;

        let data = std::ptr::from_ref(&work).cast();
        for (w, slot) in self.slots[..active].iter().enumerate() {
            let mut guard = slot.job.lock().unwrap();
            *guard = Some(Job {
                func: invoke::<F>,
                data,
                count,
                first: w + 1,
                steal,
            });
            slot.wake.notify_one();
        }

        let caller_panic = catch_unwind(AssertUnwindSafe(|| {
            work(0);
            if steal {
                loop {
                    let index = self.shared.next.fetch_add(1, Ordering::AcqRel);
                    if index >= count {
                        break;
                    }
                    work(index);
                }
            }
        }))
        .err();

        let mut done_guard = self.shared.done_lock.lock().unwrap();
        while self.shared.remaining.load(Ordering::Acquire) > 0 {
            done_guard = self.shared.done.wait(done_guard).unwrap();
        }
        drop(done_guard);

        let worker_panic = self.shared.panic.lock().unwrap().take();
        if let Some(payload) = caller_panic.or(worker_panic) {
            resume_unwind(payload);
        }
    }
}

fn worker_loop(shared: Arc<Shared>, slot: Arc<WorkerSlot>) {
    loop {
        let job = {
            let mut guard = slot.job.lock().unwrap();
            loop {
                if let Some(job) = guard.take() {
                    break job;
                }
                guard = slot.wake.wait(guard).unwrap();
            }
        };

        let result = catch_unwind(AssertUnwindSafe(|| {
            unsafe { (job.func)(job.data, job.first) };
            if job.steal {
                loop {
                    let index = shared.next.fetch_add(1, Ordering::AcqRel);
                    if index >= job.count {
                        break;
                    }
                    unsafe { (job.func)(job.data, index) };
                }
            }
        }));
        if let Err(payload) = result {
            let mut panic_slot = shared.panic.lock().unwrap();
            if panic_slot.is_none() {
                *panic_slot = Some(payload);
            }
        }
        if shared.remaining.fetch_sub(1, Ordering::AcqRel) == 1 {
            let _guard = shared.done_lock.lock().unwrap();
            shared.done.notify_one();
        }
    }
}

thread_local! {
    static ISOLATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn isolate_worker() {
    ISOLATED.set(true);
}

pub fn run_scan<F: Fn(usize) + Sync>(count: usize, work: F) {
    if count <= 1 || ISOLATED.get() {
        for index in 0..count {
            work(index);
        }
        return;
    }
    scan_pool().run(count, work);
}

pub fn run_drives<F: Fn(usize) + Sync>(count: usize, work: F) {
    if count <= 1 || ISOLATED.get() {
        for index in 0..count {
            work(index);
        }
        return;
    }
    drive_pool().run(count, work);
}

pub fn scan_pool() -> &'static WorkerPool {
    static POOL: OnceLock<WorkerPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = thread::available_parallelism().map_or(1, |n| n.get());
        WorkerPool::new(cores.saturating_sub(1).clamp(1, 3))
    })
}

pub fn drive_pool() -> &'static WorkerPool {
    static POOL: OnceLock<WorkerPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = thread::available_parallelism().map_or(1, |n| n.get());
        WorkerPool::new(cores.saturating_sub(1).clamp(1, 3))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn executes_all_indices_and_handles_nested_calls_without_deadlock() {
        let pool = scan_pool();
        for count in [0usize, 1, 2, 3, 4, 64] {
            let sum = AtomicU32::new(0);
            pool.run(count, |index| {
                sum.fetch_add(index as u32 + 1, Ordering::Relaxed);
                pool.run(3, |inner| {
                    sum.fetch_add(inner as u32, Ordering::Relaxed);
                });
            });
            let expected = (count * (count + 1) / 2) as u32 + (count as u32) * 3;
            assert_eq!(sum.load(Ordering::Relaxed), expected);
        }
    }
}

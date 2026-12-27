use crate::broker::{CliQuery, content_paths, launcher_query, request_scope, search_catalog};
use crate::catalog::{Catalog, Record, SearchIndex};
use crate::settings::Settings;
use std::collections::VecDeque;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{
    ERROR_BAD_NET_NAME, ERROR_BAD_NETPATH, ERROR_CONNECTION_ABORTED, ERROR_DEV_NOT_EXIST,
    ERROR_HOST_UNREACHABLE, ERROR_NETNAME_DELETED, ERROR_NETWORK_UNREACHABLE, ERROR_NOT_READY,
    ERROR_SEM_TIMEOUT, ERROR_UNEXP_NET_ERR,
};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::WindowsProgramming::DRIVE_REMOTE;

const ROOT_ID: u64 = 5;
const FIRST_ID: u64 = 16;
const MAX_ENTRIES: usize = 400_000;
const TTL: Duration = Duration::from_secs(300);
const RETRY: Duration = Duration::from_secs(10);
const DRIVE_CHECK: Duration = Duration::from_secs(2);
const WALKERS: usize = 4;
const LOST_CONNECTION: [u32; 10] = [
    ERROR_NOT_READY,
    ERROR_BAD_NETPATH,
    ERROR_DEV_NOT_EXIST,
    ERROR_UNEXP_NET_ERR,
    ERROR_NETNAME_DELETED,
    ERROR_BAD_NET_NAME,
    ERROR_SEM_TIMEOUT,
    ERROR_NETWORK_UNREACHABLE,
    ERROR_HOST_UNREACHABLE,
    ERROR_CONNECTION_ABORTED,
];
const SKIPPED: [&str; 2] = ["system volume information", "$recycle.bin"];

struct Built {
    catalog: Catalog,
    index: SearchIndex,
}

#[derive(Default)]
struct State {
    built: Option<Built>,
    next_scan: Option<Instant>,
    used: Option<Instant>,
    scanning: bool,
}

struct Drive {
    letter: u8,
    root: PathBuf,
    state: Arc<Mutex<State>>,
}

pub struct ExtraDrives {
    drives: Vec<Drive>,
    checked: Option<Instant>,
    notify: Arc<dyn Fn(u8) + Send + Sync>,
}

pub fn network_drives() -> impl Iterator<Item = u8> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(move |index| mask & (1 << index) != 0)
        .map(|index| b'A' + index)
        .filter(|&letter| is_network(letter))
}

pub fn letter_of(path: &Path) -> Option<u8> {
    match path.to_str()?.as_bytes() {
        [letter, b':', ..] if letter.is_ascii_alphabetic() => Some(letter.to_ascii_uppercase()),
        _ => None,
    }
}

pub fn is_network(letter: u8) -> bool {
    let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_REMOTE }
}

impl ExtraDrives {
    pub fn new(notify: impl Fn(u8) + Send + Sync + 'static) -> Self {
        Self {
            drives: Vec::new(),
            checked: None,
            notify: Arc::new(notify),
        }
    }

    fn sync(&mut self) {
        if self
            .checked
            .is_none_or(|checked| checked.elapsed() >= DRIVE_CHECK)
        {
            self.checked = Some(Instant::now());
            let settings = Settings::load();
            let wanted: Vec<(u8, PathBuf)> = network_drives()
                .map(|letter| (letter, PathBuf::from(format!("{}:\\", letter as char))))
                .filter(|(_, root)| settings.searches(root))
                .collect();
            self.drives
                .retain(|drive| wanted.iter().any(|(letter, _)| *letter == drive.letter));
            for (letter, root) in wanted {
                if !self.drives.iter().any(|drive| drive.letter == letter) {
                    self.drives.push(Drive {
                        letter,
                        root,
                        state: Arc::default(),
                    });
                }
            }
        }
        self.kick_stale();
    }

    fn kick_stale(&self) {
        for drive in &self.drives {
            let mut state = drive.state.lock().unwrap();
            if state.scanning || state.next_scan.is_some_and(|at| Instant::now() < at) {
                continue;
            }
            state.scanning = true;
            drop(state);
            let (letter, root) = (drive.letter, drive.root.clone());
            let shared = Arc::clone(&drive.state);
            let notify = Arc::clone(&self.notify);
            thread::spawn(move || {
                let built = build(&root);
                let ready = built.is_ok();
                let mut state = shared.lock().unwrap();
                state.next_scan = Some(Instant::now() + if ready { TTL } else { RETRY });
                state.scanning = false;
                if let Ok(built) = built {
                    state.built = Some(built);
                }
                drop(state);
                if ready {
                    notify(letter);
                }
            });
        }
    }

    pub fn search(&mut self, req: &CliQuery<'_>) -> Vec<(PathBuf, bool)> {
        self.sync();
        let Ok(scope) = request_scope(req) else {
            return Vec::new();
        };
        let mut items = Vec::new();
        for drive in &self.drives {
            if scope
                .as_ref()
                .is_some_and(|(letter, _)| *letter != drive.letter)
            {
                continue;
            }
            let mut state = drive.state.lock().unwrap();
            state.used = Some(Instant::now());
            let Some(built) = state.built.as_ref() else {
                continue;
            };
            let prefix = format!("{}:\\", drive.letter as char);
            search_catalog(
                &built.catalog,
                &built.index,
                req,
                scope.as_ref().map(|(_, parts)| parts.as_slice()),
                &prefix,
                &mut items,
            );
        }
        items
    }

    pub fn content_candidates(
        &mut self,
        extensions: &[String],
        scope: Option<&Path>,
        limit: usize,
    ) -> Vec<PathBuf> {
        self.sync();
        let mut req = launcher_query("");
        req.scope = scope;
        let Ok(scope) = request_scope(&req) else {
            return Vec::new();
        };
        let in_scope = |drive: &&Drive| {
            scope
                .as_ref()
                .is_none_or(|(letter, _)| *letter == drive.letter)
        };
        let per_drive = limit / self.drives.iter().filter(in_scope).count().max(1);
        let mut paths = Vec::new();
        for drive in self.drives.iter().filter(in_scope) {
            let mut state = drive.state.lock().unwrap();
            state.used = Some(Instant::now());
            let Some(built) = state.built.as_ref() else {
                continue;
            };
            content_paths(
                &built.catalog,
                &built.index,
                extensions,
                scope.as_ref().map(|(_, parts)| parts.as_slice()),
                &format!("{}:\\", drive.letter as char),
                per_drive,
                &mut paths,
            );
        }
        paths
    }

    pub fn is_empty(&self) -> bool {
        self.drives.is_empty()
    }

    pub fn trim_idle(&mut self, idle: Duration) -> usize {
        let mut released = 0;
        for drive in &self.drives {
            let mut state = drive.state.lock().unwrap();
            let quiet = state.used.is_none_or(|at| at.elapsed() >= idle);
            if !state.scanning && state.built.is_some() && quiet {
                state.built = None;
                state.next_scan = None;
                released += 1;
            }
        }
        released
    }
}

fn build(root: &Path) -> io::Result<Built> {
    let mut catalog = Catalog::new(0, 0);
    walk(root, &mut catalog, MAX_ENTRIES)?;
    catalog.remove_unreachable();
    catalog.shrink_to_fit();
    let index = catalog.search_index();
    Ok(Built { catalog, index })
}

fn connection_lost(error: &io::Error) -> bool {
    error
        .raw_os_error()
        .is_some_and(|code| LOST_CONNECTION.contains(&(code as u32)))
}

fn walk(root: &Path, catalog: &mut Catalog, limit: usize) -> io::Result<usize> {
    let next_id = AtomicU64::new(FIRST_ID);
    let count = AtomicUsize::new(0);
    let failure = Mutex::new(None);
    let queue = Queue {
        state: Mutex::new((VecDeque::from([(root.to_path_buf(), ROOT_ID)]), 0)),
        ready: Condvar::new(),
    };
    thread::scope(|scope| {
        let (sender, receiver) = mpsc::channel::<Vec<Record>>();
        for _ in 0..WALKERS {
            let sender = sender.clone();
            let (queue, next_id, count, failure) = (&queue, &next_id, &count, &failure);
            scope.spawn(move || {
                while let Some((folder, parent)) = queue.take() {
                    let (records, folders) =
                        match read_folder(&folder, parent, next_id, count, limit) {
                            Ok(found) => found,
                            Err(error) => {
                                let fatal = parent == ROOT_ID || connection_lost(&error);
                                if fatal {
                                    *failure.lock().unwrap() = Some(error);
                                }
                                queue.finish(Vec::new(), fatal);
                                continue;
                            }
                        };
                    let full =
                        count.load(Ordering::Relaxed) >= limit || failure.lock().unwrap().is_some();
                    queue.finish(folders, full);
                    if !records.is_empty() && sender.send(records).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        for records in receiver {
            for record in records {
                catalog.insert(record);
            }
        }
    });
    match failure.into_inner().unwrap() {
        Some(error) => Err(error),
        None => Ok(count.load(Ordering::Relaxed).min(limit)),
    }
}

struct Queue {
    state: Mutex<(VecDeque<(PathBuf, u64)>, usize)>,
    ready: Condvar,
}

impl Queue {
    fn take(&self) -> Option<(PathBuf, u64)> {
        let mut state = self.state.lock().unwrap();
        loop {
            if let Some(next) = state.0.pop_front() {
                state.1 += 1;
                return Some(next);
            }
            if state.1 == 0 {
                return None;
            }
            state = self.ready.wait(state).unwrap();
        }
    }

    fn finish(&self, folders: Vec<(PathBuf, u64)>, full: bool) {
        let mut state = self.state.lock().unwrap();
        state.1 -= 1;
        if full {
            state.0.clear();
        } else {
            state.0.extend(folders);
        }
        self.ready.notify_all();
    }
}

type Listing = (Vec<Record>, Vec<(PathBuf, u64)>);

fn read_folder(
    folder: &Path,
    parent: u64,
    next_id: &AtomicU64,
    count: &AtomicUsize,
    limit: usize,
) -> io::Result<Listing> {
    let mut records = Vec::new();
    let mut folders = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) if parent == ROOT_ID || connection_lost(&error) => return Err(error),
            Err(_) => break,
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        if parent == ROOT_ID && SKIPPED.contains(&name.to_string_lossy().to_lowercase().as_str()) {
            continue;
        }
        if count.fetch_add(1, Ordering::Relaxed) >= limit {
            break;
        }
        let directory = kind.is_dir();
        let meta = entry.metadata().ok();
        let size = meta
            .as_ref()
            .filter(|_| !directory)
            .map_or(0, |meta| meta.len());
        let modified = meta
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |elapsed| {
                elapsed.as_secs().min(u64::from(u32::MAX)) as u32
            });
        let id = next_id.fetch_add(1, Ordering::Relaxed);
        records.push(Record {
            id,
            parent,
            reason: 0,
            directory,
            name: name.encode_wide().collect(),
            size,
            modified,
        });
        if directory {
            folders.push((entry.path(), id));
        }
    }
    Ok((records, folders))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::broker::launcher_query;
    use crate::catalog::EntryKind;

    fn temp_tree(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("gonavo-walk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("Projects").join("alpha")).unwrap();
        fs::create_dir_all(base.join("Photos")).unwrap();
        fs::write(base.join("Projects").join("alpha").join("report.pdf"), b"x").unwrap();
        fs::write(base.join("Projects").join("notes.txt"), vec![b'a'; 4096]).unwrap();
        fs::write(base.join("Photos").join("beach.jpg"), b"jpg").unwrap();
        base
    }

    fn search(catalog: &Catalog, index: &SearchIndex, req: &CliQuery<'_>) -> Vec<String> {
        let mut items = Vec::new();
        let scope = request_scope(req).unwrap();
        search_catalog(
            catalog,
            index,
            req,
            scope.as_ref().map(|(_, parts)| parts.as_slice()),
            "X:\\",
            &mut items,
        );
        items
            .into_iter()
            .map(|(path, _)| path.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn walked_tree_is_searchable_with_filters() {
        let base = temp_tree("filters");
        let mut catalog = Catalog::new(0, 0);
        assert_eq!(walk(&base, &mut catalog, MAX_ENTRIES).unwrap(), 6);
        catalog.remove_unreachable();
        let index = catalog.search_index();

        let found = search(&catalog, &index, &launcher_query("report"));
        assert_eq!(found, [r"X:\Projects\alpha\report.pdf"]);

        let mut folders = launcher_query("p");
        folders.kind = EntryKind::Folders;
        let found = search(&catalog, &index, &folders);
        assert!(found.contains(&r"X:\Projects".to_owned()));
        assert!(found.contains(&r"X:\Photos".to_owned()));
        assert!(found.iter().all(|path| !path.contains('.')));

        let scope = PathBuf::from(r"X:\Projects");
        let mut scoped = launcher_query("");
        scoped.scope = Some(&scope);
        scoped.kind = EntryKind::Files;
        let mut found = search(&catalog, &index, &scoped);
        found.sort();
        assert_eq!(
            found,
            [r"X:\Projects\alpha\report.pdf", r"X:\Projects\notes.txt"]
        );

        let mut large = launcher_query("");
        large.min_size = Some(1024);
        large.kind = EntryKind::Files;
        assert_eq!(search(&catalog, &index, &large), [r"X:\Projects\notes.txt"]);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn walk_stops_at_the_entry_limit() {
        let base = temp_tree("limit");
        let mut catalog = Catalog::new(0, 0);
        assert_eq!(walk(&base, &mut catalog, 3).unwrap(), 3);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn idle_indexes_are_released_and_busy_ones_kept() {
        let base = temp_tree("idle");
        let drive = |used: Option<Instant>| Drive {
            letter: b'X',
            root: base.clone(),
            state: Arc::new(Mutex::new(State {
                built: Some(build(&base).unwrap()),
                next_scan: Some(Instant::now() + TTL),
                used,
                scanning: false,
            })),
        };
        let old = Instant::now().checked_sub(Duration::from_secs(700));
        let mut extra = ExtraDrives {
            drives: vec![drive(old), drive(Some(Instant::now()))],
            ..ExtraDrives::new(|_| {})
        };
        assert_eq!(extra.trim_idle(Duration::from_secs(600)), 1);
        assert!(extra.drives[0].state.lock().unwrap().built.is_none());
        assert!(extra.drives[1].state.lock().unwrap().built.is_some());
        assert_eq!(extra.trim_idle(Duration::from_secs(600)), 0);
        let _ = fs::remove_dir_all(&base);
    }

    fn mounted(root: &Path) -> (ExtraDrives, mpsc::Receiver<u8>) {
        let (sender, ready) = mpsc::channel();
        let mut extra = ExtraDrives::new(move |letter| {
            let _ = sender.send(letter);
        });
        extra.checked = Some(Instant::now() + Duration::from_secs(3600));
        extra.drives.push(Drive {
            letter: b'X',
            root: root.to_path_buf(),
            state: Arc::default(),
        });
        (extra, ready)
    }

    fn names(items: Vec<(PathBuf, bool)>) -> Vec<String> {
        items
            .into_iter()
            .map(|(path, _)| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn first_scan_announces_results_for_the_query_in_effect() {
        let base = temp_tree("announce");
        let (mut extra, ready) = mounted(&base);
        assert!(extra.search(&launcher_query("report")).is_empty());
        extra.search(&launcher_query("beach"));
        assert_eq!(ready.recv_timeout(Duration::from_secs(10)), Ok(b'X'));
        assert_eq!(names(extra.search(&launcher_query("beach"))), ["beach.jpg"]);
        assert!(ready.recv_timeout(Duration::from_millis(200)).is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn failed_scan_keeps_the_previous_index_and_retries_soon() {
        let base = temp_tree("offline");
        let (mut extra, ready) = mounted(&base);
        extra.search(&launcher_query("report"));
        ready.recv_timeout(Duration::from_secs(10)).unwrap();
        let away = base.with_extension("away");
        let _ = fs::remove_dir_all(&away);
        fs::rename(&base, &away).unwrap();
        let state = Arc::clone(&extra.drives[0].state);
        let rescan = |extra: &mut ExtraDrives| {
            state.lock().unwrap().next_scan = None;
            extra.search(&launcher_query("report"));
            let started = Instant::now();
            while state.lock().unwrap().scanning {
                assert!(started.elapsed() < Duration::from_secs(10));
                thread::sleep(Duration::from_millis(5));
            }
        };
        rescan(&mut extra);
        assert!(ready.try_recv().is_err());
        assert_eq!(
            names(extra.search(&launcher_query("report"))),
            ["report.pdf"]
        );
        let retry = state.lock().unwrap().next_scan.unwrap();
        assert!(retry <= Instant::now() + RETRY);
        fs::rename(&away, &base).unwrap();
        fs::write(base.join("report-2.pdf"), b"x").unwrap();
        rescan(&mut extra);
        ready.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(extra.search(&launcher_query("report")).len(), 2);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn content_candidates_apply_the_scope_before_the_limit() {
        let base = temp_tree("content");
        for i in 0..20 {
            fs::write(base.join("Photos").join(format!("caption_{i}.txt")), b"new").unwrap();
        }
        let (mut extra, ready) = mounted(&base);
        extra.search(&launcher_query("notes"));
        ready.recv_timeout(Duration::from_secs(10)).unwrap();
        let scoped = extra.content_candidates(&[], Some(Path::new(r"X:\Projects")), 1);
        assert_eq!(scoped, [PathBuf::from(r"X:\Projects\notes.txt")]);
        let elsewhere = extra.content_candidates(&[], Some(Path::new(r"D:\Projects")), 8);
        assert!(elsewhere.is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn network_and_service_drives_never_overlap() {
        let service = crate::broker::local_drives();
        assert!(network_drives().all(|letter| service & (1 << (letter - b'A')) == 0));
        assert_eq!(letter_of(Path::new(r"z:\Docs")), Some(b'Z'));
        assert_eq!(letter_of(Path::new(r"\\server\share")), None);
    }

    #[test]
    #[ignore]
    fn walk_speed_and_search_latency() {
        let root = PathBuf::from(
            std::env::var("GONAVO_WALK_BENCH_DIR").expect("set GONAVO_WALK_BENCH_DIR"),
        );
        let started = Instant::now();
        let mut catalog = Catalog::new(0, 0);
        let count = walk(&root, &mut catalog, MAX_ENTRIES).unwrap();
        let walked = started.elapsed();
        catalog.remove_unreachable();
        catalog.shrink_to_fit();
        let index = catalog.search_index();
        let built = started.elapsed();
        let mut samples = Vec::new();
        let mut hits = 0;
        for _ in 0..50 {
            let began = Instant::now();
            let mut items = Vec::new();
            search_catalog(
                &catalog,
                &index,
                &launcher_query("lens"),
                None,
                "X:\\",
                &mut items,
            );
            samples.push(began.elapsed());
            hits = items.len();
        }
        samples.sort();
        println!(
            "entries,{count},walk_ms,{:.0},build_ms,{:.0},per_1k_ms,{:.2},search_p50_us,{},search_p95_us,{},hits,{hits}",
            walked.as_secs_f64() * 1000.0,
            built.as_secs_f64() * 1000.0,
            walked.as_secs_f64() * 1000.0 / (count.max(1) as f64 / 1000.0),
            samples[25].as_micros(),
            samples[47].as_micros()
        );
    }
}

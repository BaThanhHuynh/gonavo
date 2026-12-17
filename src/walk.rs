use crate::broker::{CliQuery, content_paths, request_scope, search_catalog};
use crate::catalog::{Catalog, Record, SearchIndex};
use crate::settings::Settings;
use std::collections::VecDeque;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOTE, DRIVE_REMOVABLE};

const ROOT_ID: u64 = 5;
const FIRST_ID: u64 = 16;
const MAX_ENTRIES: usize = 400_000;
const LOCAL_TTL: Duration = Duration::from_secs(60);
const REMOTE_TTL: Duration = Duration::from_secs(300);
const DRIVE_CHECK: Duration = Duration::from_secs(2);
const WALKERS: usize = 4;
const SKIPPED: [&str; 2] = ["system volume information", "$recycle.bin"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    Local,
    Remote,
}

struct Built {
    catalog: Catalog,
    index: SearchIndex,
}

struct State {
    built: Option<Built>,
    built_at: Option<Instant>,
    used: Option<Instant>,
    scanning: bool,
}

struct Drive {
    letter: u8,
    reach: Reach,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
pub struct ExtraDrives {
    drives: Vec<Drive>,
    checked: Option<Instant>,
}

pub fn extra_drives() -> u32 {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|index| mask & (1 << index) != 0 && reach(b'A' + index).is_some())
        .fold(0, |mask, index| mask | (1 << index))
}

fn root_of(letter: u8) -> Vec<u16> {
    format!("{}:\\\0", letter as char).encode_utf16().collect()
}

fn reach(letter: u8) -> Option<Reach> {
    let root = root_of(letter);
    match unsafe { GetDriveTypeW(root.as_ptr()) } {
        DRIVE_REMOVABLE => Some(Reach::Local),
        DRIVE_REMOTE => Some(Reach::Remote),
        DRIVE_FIXED if !is_ntfs(&root) => Some(Reach::Local),
        _ => None,
    }
}

fn is_ntfs(root: &[u16]) -> bool {
    let mut fs = [0u16; 32];
    let success = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    };
    success == 0
        || fs
            .into_iter()
            .take_while(|&unit| unit != 0)
            .eq("NTFS".encode_utf16())
}

impl ExtraDrives {
    pub fn new() -> Self {
        Self::default()
    }

    fn sync(&mut self) {
        if self
            .checked
            .is_some_and(|checked| checked.elapsed() < DRIVE_CHECK)
        {
            self.kick_stale();
            return;
        }
        self.checked = Some(Instant::now());
        let settings = Settings::load();
        let raw = unsafe { GetLogicalDrives() };
        let wanted: Vec<(u8, Reach)> = (0..26u8)
            .filter(|index| raw & (1 << index) != 0)
            .map(|index| b'A' + index)
            .filter(|&letter| settings.searches(Path::new(&format!("{}:\\", letter as char))))
            .filter_map(|letter| reach(letter).map(|reach| (letter, reach)))
            .collect();
        self.drives
            .retain(|drive| wanted.contains(&(drive.letter, drive.reach)));
        for (letter, reach) in wanted {
            if !self.drives.iter().any(|drive| drive.letter == letter) {
                self.drives.push(Drive {
                    letter,
                    reach,
                    state: Arc::new(Mutex::new(State {
                        built: None,
                        built_at: None,
                        used: None,
                        scanning: false,
                    })),
                });
            }
        }
        self.kick_stale();
    }

    fn kick_stale(&self) {
        for drive in &self.drives {
            let ttl = match drive.reach {
                Reach::Local => LOCAL_TTL,
                Reach::Remote => REMOTE_TTL,
            };
            let mut state = drive.state.lock().unwrap();
            if state.scanning || state.built_at.is_some_and(|at| at.elapsed() < ttl) {
                continue;
            }
            state.scanning = true;
            drop(state);
            let letter = drive.letter;
            let shared = Arc::clone(&drive.state);
            thread::spawn(move || {
                let built = build(letter);
                let mut state = shared.lock().unwrap();
                state.built = Some(built);
                state.built_at = Some(Instant::now());
                state.scanning = false;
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

    pub fn content_candidates(&mut self, extensions: &[String], limit: usize) -> Vec<PathBuf> {
        self.sync();
        let mut paths = Vec::new();
        let per_drive = limit / self.drives.len().max(1);
        for drive in &self.drives {
            let mut state = drive.state.lock().unwrap();
            state.used = Some(Instant::now());
            let Some(built) = state.built.as_ref() else {
                continue;
            };
            let prefix = format!("{}:\\", drive.letter as char);
            content_paths(&built.catalog, extensions, &prefix, per_drive, &mut paths);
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
            let quiet = state
                .used
                .or(state.built_at)
                .is_none_or(|at| at.elapsed() >= idle);
            if !state.scanning && state.built.is_some() && quiet {
                state.built = None;
                state.built_at = None;
                released += 1;
            }
        }
        released
    }
}

fn build(letter: u8) -> Built {
    let mut catalog = Catalog::new(0, 0);
    let root = PathBuf::from(format!("{}:\\", letter as char));
    walk(&root, &mut catalog, MAX_ENTRIES);
    catalog.remove_unreachable();
    catalog.shrink_to_fit();
    let index = catalog.search_index();
    Built { catalog, index }
}

fn walk(root: &Path, catalog: &mut Catalog, limit: usize) -> usize {
    let next_id = AtomicU64::new(FIRST_ID);
    let count = AtomicUsize::new(0);
    let queue = Queue {
        state: Mutex::new((VecDeque::from([(root.to_path_buf(), ROOT_ID)]), 0)),
        ready: Condvar::new(),
    };
    thread::scope(|scope| {
        let (sender, receiver) = mpsc::channel::<Vec<Record>>();
        for _ in 0..WALKERS {
            let sender = sender.clone();
            let (queue, next_id, count) = (&queue, &next_id, &count);
            scope.spawn(move || {
                while let Some((folder, parent)) = queue.take() {
                    let (records, folders) = read_folder(&folder, parent, next_id, count, limit);
                    queue.finish(folders, count.load(Ordering::Relaxed) >= limit);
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
    count.load(Ordering::Relaxed).min(limit)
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

fn read_folder(
    folder: &Path,
    parent: u64,
    next_id: &AtomicU64,
    count: &AtomicUsize,
    limit: usize,
) -> (Vec<Record>, Vec<(PathBuf, u64)>) {
    let mut records = Vec::new();
    let mut folders = Vec::new();
    let Ok(entries) = fs::read_dir(folder) else {
        return (records, folders);
    };
    for entry in entries.flatten() {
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
    (records, folders)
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
        assert_eq!(walk(&base, &mut catalog, MAX_ENTRIES), 6);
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
        assert_eq!(walk(&base, &mut catalog, 3), 3);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn idle_indexes_are_released_and_busy_ones_kept() {
        let base = temp_tree("idle");
        let drive = |used: Option<Instant>| {
            let mut catalog = Catalog::new(0, 0);
            walk(&base, &mut catalog, MAX_ENTRIES);
            let index = catalog.search_index();
            Drive {
                letter: b'X',
                reach: Reach::Local,
                state: Arc::new(Mutex::new(State {
                    built: Some(Built { catalog, index }),
                    built_at: Some(Instant::now()),
                    used,
                    scanning: false,
                })),
            }
        };
        let old = Instant::now().checked_sub(Duration::from_secs(700));
        let mut extra = ExtraDrives {
            drives: vec![drive(old), drive(Some(Instant::now()))],
            checked: Some(Instant::now()),
        };
        assert_eq!(extra.trim_idle(Duration::from_secs(600)), 1);
        assert!(extra.drives[0].state.lock().unwrap().built.is_none());
        assert!(extra.drives[1].state.lock().unwrap().built.is_some());
        assert_eq!(extra.trim_idle(Duration::from_secs(600)), 0);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    #[ignore]
    fn walk_speed_and_search_latency() {
        let root = PathBuf::from(
            std::env::var("GONAVO_WALK_BENCH_DIR").expect("set GONAVO_WALK_BENCH_DIR"),
        );
        let started = Instant::now();
        let mut catalog = Catalog::new(0, 0);
        let count = walk(&root, &mut catalog, MAX_ENTRIES);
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

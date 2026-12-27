use crate::catalog::{Catalog, Component, SearchIndex, invalid_data, validate_name};
use crate::pipe::{open_file, wide};
use crate::visibility::{FileIds, Root, open_child};
use std::fs::File;
use std::io;
use std::mem::{offset_of, size_of};
use std::os::windows::io::AsRawHandle;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_DIRECTORY_INFORMATION, FILE_ID_BOTH_DIR_INFORMATION, FileDirectoryInformation,
    FileIdBothDirectoryInformation, NtQueryDirectoryFile,
};
use windows_sys::Win32::Foundation::{
    HANDLE, INVALID_HANDLE_VALUE, STATUS_NO_MORE_FILES, STATUS_NO_SUCH_FILE, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    BusType1394, BusTypeFileBackedVirtual, BusTypeMmc, BusTypeSd, BusTypeUsb, CreateFileW,
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FindCloseChangeNotification,
    FindFirstChangeNotificationW, FindNextChangeNotification, GetDriveTypeW, GetLogicalDrives,
    GetVolumeInformationW, GetVolumeNameForVolumeMountPointW, OPEN_EXISTING,
};
use windows_sys::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode};
use windows_sys::Win32::System::IO::{CancelSynchronousIo, DeviceIoControl, IO_STATUS_BLOCK};
use windows_sys::Win32::System::Ioctl::{
    IOCTL_STORAGE_GET_HOTPLUG_INFO, IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR,
    STORAGE_HOTPLUG_INFO, STORAGE_PROPERTY_QUERY,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, WaitForSingleObject,
};
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

fn root_path(letter: u8) -> [u16; 4] {
    [letter.into(), b':'.into(), b'\\'.into(), 0]
}

fn volume_key(letter: u8) -> Option<String> {
    let mut name = [0u16; 64];
    if unsafe {
        GetVolumeNameForVolumeMountPointW(
            root_path(letter).as_ptr(),
            name.as_mut_ptr(),
            name.len() as u32,
        )
    } == 0
    {
        return None;
    }
    let end = name.iter().position(|&c| c == 0)?;
    let path = String::from_utf16(&name[..end]).ok()?;
    let key = path.strip_prefix(r"\\?\Volume{")?.strip_suffix(r"}\")?;
    (key.len() == 36 && key.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-'))
        .then(|| key.to_ascii_lowercase())
}

fn hotplug(letter: u8) -> bool {
    let path = wide(&format!(r"\\.\{}:", letter as char));
    let Ok(file) = open_file(unsafe {
        CreateFileW(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    }) else {
        return false;
    };
    let mut written = 0;
    let mut info = STORAGE_HOTPLUG_INFO::default();
    let ok = unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            IOCTL_STORAGE_GET_HOTPLUG_INFO,
            null(),
            0,
            (&mut info as *mut STORAGE_HOTPLUG_INFO).cast(),
            size_of::<STORAGE_HOTPLUG_INFO>() as u32,
            &mut written,
            null_mut(),
        )
    };
    if ok != 0 && (info.MediaRemovable || info.MediaHotplug || info.DeviceHotplug) {
        return true;
    }
    let query = STORAGE_PROPERTY_QUERY::default();
    let mut buffer = [0u8; 1024];
    let ok = unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&query as *const STORAGE_PROPERTY_QUERY).cast(),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
            &mut written,
            null_mut(),
        )
    };
    let offset = offset_of!(STORAGE_DEVICE_DESCRIPTOR, BusType);
    if ok == 0 || (written as usize) < offset + 4 {
        return false;
    }
    let bus = i32::from_le_bytes(buffer[offset..offset + 4].try_into().unwrap());
    buffer[offset_of!(STORAGE_DEVICE_DESCRIPTOR, RemovableMedia)] != 0
        || [
            BusTypeUsb,
            BusTypeSd,
            BusTypeMmc,
            BusType1394,
            BusTypeFileBackedVirtual,
        ]
        .contains(&bus)
}

pub(crate) fn internal_mask() -> u32 {
    let raw = unsafe { GetLogicalDrives() };
    let mut mask = 0;
    for i in 0..26 {
        let letter = b'A' + i;
        if raw & (1 << i) != 0
            && unsafe { GetDriveTypeW(root_path(letter).as_ptr()) } == DRIVE_FIXED
            && !hotplug(letter)
            && Mount::detect(letter).is_some_and(|m| m.ntfs)
        {
            mask |= 1 << i;
        }
    }
    mask
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Mount {
    letter: u8,
    key: String,
    serial: u32,
    ntfs: bool,
    label: String,
}

fn filesystem(name: &str) -> Option<bool> {
    if name.eq_ignore_ascii_case("NTFS") {
        Some(true)
    } else if ["FAT", "FAT32", "exFAT"]
        .iter()
        .any(|f| name.eq_ignore_ascii_case(f))
    {
        Some(false)
    } else {
        None
    }
}

impl Mount {
    fn detect(letter: u8) -> Option<Self> {
        let root = root_path(letter);
        if !matches!(
            unsafe { GetDriveTypeW(root.as_ptr()) },
            DRIVE_REMOVABLE | DRIVE_FIXED
        ) {
            return None;
        }
        let key = volume_key(letter)?;
        let mut serial = 0;
        let mut name = [0u16; 128];
        let mut fs = [0u16; 32];
        if unsafe {
            GetVolumeInformationW(
                root.as_ptr(),
                name.as_mut_ptr(),
                name.len() as u32,
                &mut serial,
                null_mut(),
                null_mut(),
                fs.as_mut_ptr(),
                fs.len() as u32,
            )
        } == 0
        {
            return None;
        }
        let decode = |buf: &[u16]| {
            String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
        };
        Some(Self {
            letter,
            key,
            serial,
            ntfs: filesystem(&decode(&fs))?,
            label: decode(&name),
        })
    }

    fn open(&self, ids: FileIds) -> io::Result<Root> {
        if volume_key(self.letter).as_ref() != Some(&self.key) {
            return Err(io::ErrorKind::NotConnected.into());
        }
        Root::open_with_ids(&self.key, ids, Some(self.serial))
    }
}

pub(crate) fn list() -> Vec<(char, String)> {
    background();
    let raw = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| raw & (1 << i) != 0)
        .filter_map(|i| Mount::detect(b'A' + i))
        .map(|m| (m.letter as char, m.label))
        .collect()
}

pub(crate) struct Index {
    mount: Mount,
    ids: FileIds,
    pub(crate) data: (Catalog, SearchIndex),
}

impl Index {
    pub(crate) fn letter(&self) -> u8 {
        self.mount.letter
    }

    pub(crate) fn root(&self) -> io::Result<Root> {
        self.mount.open(self.ids.clone())
    }
}

fn background() {
    crate::pool::isolate_worker();
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
        SetThreadErrorMode(SEM_FAILCRITICALERRORS, null_mut());
    }
}

struct Builder<'a> {
    catalog: Catalog,
    ids: Option<Vec<u64>>,
    next: u64,
    stop: &'a AtomicBool,
}

struct Folder {
    file: File,
    children: std::vec::IntoIter<(Component, Option<u64>)>,
}

impl Builder<'_> {
    fn check(&self) -> io::Result<()> {
        if self.stop.load(Ordering::Acquire) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        Ok(())
    }

    fn folder(&mut self, file: File, parent: u64, buffer: &mut [u64]) -> io::Result<Folder> {
        let mut children = Vec::new();
        let mut first = true;
        let class = if self.ids.is_some() {
            FileIdBothDirectoryInformation
        } else {
            FileDirectoryInformation
        };
        loop {
            self.check()?;
            let mut status = IO_STATUS_BLOCK::default();
            let code = unsafe {
                NtQueryDirectoryFile(
                    file.as_raw_handle(),
                    null_mut(),
                    None,
                    null(),
                    &mut status,
                    buffer.as_mut_ptr().cast(),
                    std::mem::size_of_val(buffer) as u32,
                    class,
                    false,
                    null(),
                    first,
                )
            };
            if code == STATUS_NO_MORE_FILES || code == STATUS_NO_SUCH_FILE {
                break;
            }
            if code < 0
                || status.Information == 0
                || status.Information > std::mem::size_of_val(buffer)
            {
                return Err(invalid_data());
            }
            first = false;
            let bytes = unsafe {
                std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), status.Information)
            };
            self.records(parent, bytes, &mut children)?;
        }
        Ok(Folder {
            file,
            children: children.into_iter(),
        })
    }

    fn records(
        &mut self,
        parent: u64,
        mut bytes: &[u8],
        children: &mut Vec<(Component, Option<u64>)>,
    ) -> io::Result<()> {
        let name_offset = if self.ids.is_some() {
            offset_of!(FILE_ID_BOTH_DIR_INFORMATION, FileName)
        } else {
            offset_of!(FILE_DIRECTORY_INFORMATION, FileName)
        };
        loop {
            if bytes.len() < name_offset {
                return Err(invalid_data());
            }
            let u32_at =
                |offset: usize| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
            let u64_at =
                |offset: usize| u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap());
            let next = u32_at(0) as usize;
            let end = if next == 0 { bytes.len() } else { next };
            let len = u32_at(offset_of!(FILE_DIRECTORY_INFORMATION, FileNameLength)) as usize;
            if end > bytes.len()
                || end < name_offset
                || len > end - name_offset
                || !len.is_multiple_of(2)
                || !next.is_multiple_of(8)
            {
                return Err(invalid_data());
            }
            let attributes = u32_at(offset_of!(FILE_DIRECTORY_INFORMATION, FileAttributes));
            let name: Vec<u16> = bytes[name_offset..name_offset + len]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&s| u16::from_le_bytes(s))
                .collect();
            if attributes & FILE_ATTRIBUTE_REPARSE_POINT == 0 && validate_name(&name).is_ok() {
                let actual = self.ids.as_mut().map(|ids| {
                    let id = u64_at(offset_of!(FILE_ID_BOTH_DIR_INFORMATION, FileId));
                    ids.push(id);
                    id
                });
                let size = u64_at(offset_of!(FILE_DIRECTORY_INFORMATION, EndOfFile));
                let modified = crate::ntfs::filetime_to_unix_secs(u64_at(offset_of!(
                    FILE_DIRECTORY_INFORMATION,
                    LastWriteTime
                )));
                let directory = attributes & FILE_ATTRIBUTE_DIRECTORY != 0;
                let id = self.next;
                self.next += 1;
                self.catalog.insert_link_utf16(
                    id,
                    parent,
                    directory,
                    &name,
                    if directory { 0 } else { size },
                    modified,
                );
                if directory {
                    children.push((
                        Component {
                            id,
                            name,
                            directory,
                        },
                        actual,
                    ));
                }
            }
            if next == 0 {
                break;
            }
            bytes = &bytes[next..];
        }
        Ok(())
    }
}

fn scan(mount: &Mount, stop: &AtomicBool) -> io::Result<Index> {
    let ids = if mount.ntfs {
        FileIds::Native
    } else {
        FileIds::Fat
    };
    let root = mount.open(ids)?.into_directory();
    let mut builder = Builder {
        catalog: Catalog::new(0, 0),
        ids: mount.ntfs.then(|| vec![0; 16]),
        next: 16,
        stop,
    };
    let mut buffer = vec![0u64; 8192];
    let mut stack = vec![builder.folder(root, 5, &mut buffer)?];
    while let Some(folder) = stack.last_mut() {
        builder.check()?;
        let Some((child, expected)) = folder.children.next() else {
            stack.pop();
            continue;
        };
        if let Some(file) = open_child(&folder.file, &child, expected)
            && let Ok(sub) = builder.folder(file, child.id, &mut buffer)
        {
            stack.push(sub);
        }
    }
    builder.check()?;
    let index = builder.catalog.search_index();
    builder.catalog.shrink_to_fit();
    let ids = builder
        .ids
        .map_or(FileIds::Fat, |ids| FileIds::Mapped(Arc::new(ids)));
    Ok(Index {
        mount: mount.clone(),
        ids,
        data: (builder.catalog, index),
    })
}

struct Changes(HANDLE);

impl Changes {
    fn new(mount: &Mount) -> Option<Self> {
        let path = wide(&format!(r"\\?\Volume{{{}}}\", mount.key));
        let flags = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let handle = unsafe { FindFirstChangeNotificationW(path.as_ptr(), 1, flags) };
        (handle != INVALID_HANDLE_VALUE).then(|| Self(handle))
    }

    fn changed(&self) -> io::Result<bool> {
        match unsafe { WaitForSingleObject(self.0, 0) } {
            WAIT_TIMEOUT => Ok(false),
            WAIT_OBJECT_0 if unsafe { FindNextChangeNotification(self.0) } != 0 => Ok(true),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for Changes {
    fn drop(&mut self) {
        unsafe {
            FindCloseChangeNotification(self.0);
        }
    }
}

struct Slot {
    mount: Mount,
    stop: AtomicBool,
    data: Mutex<Option<Arc<Index>>>,
    revision: Arc<AtomicU64>,
}

#[derive(Default)]
struct PendingChanges {
    first: Option<Duration>,
    last: Duration,
}

impl PendingChanges {
    fn record(&mut self, elapsed: Duration) {
        self.first.get_or_insert(elapsed);
        self.last = elapsed;
    }

    fn ready(&self, elapsed: Duration, scan_time: Duration) -> bool {
        self.first.is_some_and(|first| {
            elapsed >= scan_time.min(Duration::from_secs(30))
                && (elapsed.saturating_sub(self.last) >= Duration::from_millis(650)
                    || elapsed.saturating_sub(first) >= Duration::from_secs(5))
        })
    }
}

impl Slot {
    fn update(&self, index: Option<Index>) {
        let previous = {
            let mut data = self.data.lock().unwrap();
            if self.stop.load(Ordering::Acquire) {
                return;
            }
            std::mem::replace(&mut *data, index.map(Arc::new))
        };
        self.revision.fetch_add(1, Ordering::Release);
        drop(previous);
    }

    fn run(&self) {
        background();
        while !self.stop.load(Ordering::Acquire) {
            let watch = Changes::new(&self.mount);
            let scanning = Instant::now();
            let Ok(index) = scan(&self.mount, &self.stop) else {
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
                if Mount::detect(self.mount.letter).as_ref() != Some(&self.mount) {
                    return;
                }
                self.update(None);
                thread::park_timeout(Duration::from_secs(3));
                continue;
            };
            if Mount::detect(self.mount.letter).as_ref() != Some(&self.mount) {
                return;
            }
            self.update(Some(index));
            let scan_time = scanning.elapsed();
            let started = Instant::now();
            let mut changes = PendingChanges::default();
            loop {
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
                match watch.as_ref().map(Changes::changed) {
                    Some(Ok(true)) => changes.record(started.elapsed()),
                    Some(Err(_)) => return,
                    None if started.elapsed() >= Duration::from_secs(60) => break,
                    _ => {}
                }
                if changes.ready(started.elapsed(), scan_time) {
                    break;
                }
                thread::park_timeout(Duration::from_millis(300));
            }
        }
    }
}

struct Worker {
    slot: Arc<Slot>,
    thread: JoinHandle<()>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.slot.stop.store(true, Ordering::Release);
        self.thread.thread().unpark();
        unsafe {
            CancelSynchronousIo(self.thread.as_raw_handle());
        }
        let previous = self.slot.data.lock().unwrap().take();
        self.slot.revision.fetch_add(1, Ordering::Release);
        drop(previous);
    }
}

#[derive(Default)]
struct State {
    slots: Mutex<Vec<Arc<Slot>>>,
    revision: Arc<AtomicU64>,
    stop: AtomicBool,
}

pub(crate) struct Media {
    state: Arc<State>,
    monitor: JoinHandle<()>,
}

impl Media {
    pub(crate) fn start(mut internal: u32) -> io::Result<Self> {
        let state = Arc::new(State::default());
        let shared = state.clone();
        let monitor = thread::Builder::new()
            .name("volume-monitor".into())
            .spawn(move || {
                background();
                let mut workers: Vec<Worker> = Vec::new();
                while !shared.stop.load(Ordering::Acquire) {
                    let raw = unsafe { GetLogicalDrives() };
                    if raw != 0 {
                        internal &= raw;
                        let mask = raw & !internal;
                        let before = workers.len();
                        workers.retain(|w| {
                            let m = &w.slot.mount;
                            mask & (1 << (m.letter - b'A')) != 0
                                && !w.thread.is_finished()
                                && volume_key(m.letter).as_ref() == Some(&m.key)
                        });
                        let mut changed =
                            before != workers.len() || shared.revision.load(Ordering::Acquire) == 0;
                        for i in 0..26 {
                            let letter = b'A' + i;
                            if mask & (1 << i) == 0
                                || workers.iter().any(|w| w.slot.mount.letter == letter)
                            {
                                continue;
                            }
                            let Some(mount) = Mount::detect(letter) else {
                                continue;
                            };
                            let slot = Arc::new(Slot {
                                mount,
                                stop: AtomicBool::new(false),
                                data: Mutex::default(),
                                revision: shared.revision.clone(),
                            });
                            let worker = slot.clone();
                            if let Ok(thread) = thread::Builder::new()
                                .name("volume-index".into())
                                .spawn(move || worker.run())
                            {
                                workers.push(Worker { slot, thread });
                                changed = true;
                            }
                        }
                        if changed {
                            let next = workers.iter().map(|w| w.slot.clone()).collect();
                            let old = std::mem::replace(&mut *shared.slots.lock().unwrap(), next);
                            shared.revision.fetch_add(1, Ordering::Release);
                            drop(old);
                        }
                    }
                    thread::park_timeout(Duration::from_millis(750));
                }
            })?;
        Ok(Self { state, monitor })
    }

    pub(crate) fn revision(&self) -> u64 {
        let slots = self.state.slots.lock().unwrap();
        let revision = self.state.revision.load(Ordering::Acquire);
        if slots.is_empty() && revision != 0 {
            0
        } else {
            revision + 1
        }
    }

    pub(crate) fn indexes(&self) -> Vec<Arc<Index>> {
        self.state
            .slots
            .lock()
            .unwrap()
            .iter()
            .filter(|slot| !slot.stop.load(Ordering::Acquire))
            .filter_map(|slot| slot.data.lock().unwrap().clone())
            .collect()
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Release);
        self.monitor.thread().unpark();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;

    #[test]
    fn batches_writes_and_limits_repeated_full_walks() {
        let ms = Duration::from_millis;
        let mut changes = PendingChanges::default();
        assert!(!changes.ready(ms(10000), ms(0)));
        changes.record(ms(0));
        changes.record(ms(500));
        assert!(!changes.ready(ms(700), ms(20)));
        assert!(changes.ready(ms(1150), ms(20)));
        changes.record(ms(4900));
        assert!(changes.ready(ms(5000), ms(20)));
        assert!(!changes.ready(ms(5000), ms(10000)));
        assert!(changes.ready(ms(10000), ms(10000)));
        assert!(changes.ready(ms(30000), ms(60000)));
    }

    #[test]
    fn unplug_cancels_worker_and_releases_index_even_with_a_live_slot() {
        let slot = Arc::new(Slot {
            mount: Mount {
                letter: b'X',
                key: String::new(),
                serial: 1,
                ntfs: false,
                label: String::new(),
            },
            stop: AtomicBool::new(false),
            data: Mutex::default(),
            revision: Arc::default(),
        });
        let publish = || {
            let mut catalog = Catalog::new(0, 0);
            let index = catalog.search_index();
            slot.update(Some(Index {
                mount: slot.mount.clone(),
                ids: FileIds::Fat,
                data: (catalog, index),
            }));
        };
        publish();
        let weak = Arc::downgrade(slot.data.lock().unwrap().as_ref().unwrap());
        let waiting = slot.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = Worker {
            slot: slot.clone(),
            thread: thread::spawn(move || {
                while !waiting.stop.load(Ordering::Acquire) {
                    thread::park();
                }
                tx.send(()).unwrap();
            }),
        };
        drop(worker);
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(weak.upgrade().is_none());
        publish();
        assert!(slot.data.lock().unwrap().is_none());
    }

    #[test]
    fn supports_ntfs_fat_and_exfat_but_not_network_filesystems() {
        for name in ["FAT", "fat32", "exFAT", "EXFAT"] {
            assert_eq!(filesystem(name), Some(false));
        }
        assert_eq!(filesystem("NTFS"), Some(true));
        assert_eq!(filesystem("ReFS"), None);
        assert_eq!(filesystem("CDFS"), None);
    }

    #[test]
    fn reads_real_directory_records_and_rejects_cancelled_walks() {
        let path = std::env::current_dir().unwrap().join("src");
        let open = || {
            File::options()
                .read(true)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                .open(&path)
                .unwrap()
        };
        for mapped in [false, true] {
            let stop = AtomicBool::new(false);
            let mut builder = Builder {
                catalog: Catalog::new(0, 0),
                ids: mapped.then(|| vec![0; 16]),
                next: 16,
                stop: &stop,
            };
            let mut buf = [0u64; 512];
            let folder = builder.folder(open(), 5, &mut buf).unwrap();
            let index = builder.catalog.search_index();
            let matches = index.ranked_ids(&builder.catalog, "settings_window.rs", 2);
            assert_eq!(matches.len(), 1);
            let item = builder
                .catalog
                .path_components(matches[0])
                .unwrap()
                .pop()
                .unwrap();
            let expected = builder.ids.as_ref().map(|ids| ids[item.id as usize]);
            assert!(open_child(&folder.file, &item, expected).is_some());
            assert!(open_child(&folder.file, &item, Some(u64::MAX)).is_none());
            let meta = builder.catalog.entry_meta(matches[0]).unwrap();
            assert_eq!(
                meta.1,
                path.join("settings_window.rs").metadata().unwrap().len()
            );
            assert_ne!(meta.2, 0);
            stop.store(true, Ordering::Release);
            assert!(
                matches!(builder.folder(open(),5,&mut buf), Err(e) if e.kind()==io::ErrorKind::Interrupted)
            );
        }
    }

    #[test]
    fn rejects_malformed_lengths_and_skips_reparse_points() {
        let stop = AtomicBool::new(false);
        let mut builder = Builder {
            catalog: Catalog::new(0, 0),
            ids: None,
            next: 16,
            stop: &stop,
        };
        let mut bytes = [0u8; 72];
        let mut children = Vec::new();
        bytes[60..64].copy_from_slice(&10u32.to_le_bytes());
        assert!(builder.records(5, &bytes, &mut children).is_err());
        bytes[60..64].copy_from_slice(&2u32.to_le_bytes());
        bytes[64] = b'a';
        bytes[56..60].copy_from_slice(
            &(FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY).to_le_bytes(),
        );
        builder.records(5, &bytes, &mut children).unwrap();
        assert!(children.is_empty());
        assert_eq!(builder.next, 16);
        bytes[56..60].copy_from_slice(&FILE_ATTRIBUTE_DIRECTORY.to_le_bytes());
        builder.records(5, &bytes, &mut children).unwrap();
        assert_eq!(children.len(), 1);
        assert_eq!(builder.next, 17);
    }
}

use crate::catalog::{
    Catalog, EntryKind, Filter, FolderSizes, QueryFilter, Scope, SearchIndex, SortBy,
};
use crate::media::{self, Media};
use crate::ntfs::Volume;
use crate::pipe::{Endpoint, IO_TIMEOUT, REQUEST_LIMIT, RESPONSE_LIMIT, read_frame, write_frame};
use crate::visibility::Root;
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact, SetProcessWorkingSetSizeEx};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    ProcessPowerThrottling, SetProcessInformation,
};
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

const RESULT_LIMIT: usize = 20;
const LAUNCHER_LIMIT: usize = 30;
pub const CLI_MAX_LIMIT: usize = 1000;
const DRIVE_LIMIT: usize = 26;
const CONTENT_PREFIX: &str = "\x01content\t";
const CLI_PREFIX: &str = "\0query\t";
const CLI_V2_PREFIX: &str = "\0query2\t";
const EXCLUDE_SEP: char = '\x1f';
const MAX_EXCLUDES: usize = 64;
const HIT_FLAG_DIR: u8 = 1;
const HIT_FLAG_SIZE: u8 = 2;
const CONTENT_LIMIT: usize = 6144;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliHit {
    pub path: PathBuf,
    pub folder: bool,
    pub size: Option<u64>,
    pub modified: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliQuery<'a> {
    pub query: &'a str,
    pub limit: usize,
    pub kind: EntryKind,
    pub scope: Option<&'a Path>,
    pub exclude: &'a [PathBuf],
    pub exact: bool,
    pub no_nested: bool,
    pub max_depth: Option<u32>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub modified_after: Option<u32>,
    pub modified_before: Option<u32>,
    pub sort: SortBy,
    pub reverse: bool,
    pub want_meta: bool,
}

impl CliQuery<'_> {
    fn is_v1_compatible(&self) -> bool {
        !self.query.trim().is_empty()
            && self.exclude.is_empty()
            && !self.exact
            && !self.no_nested
            && self.max_depth.is_none()
            && self.min_size.is_none()
            && self.max_size.is_none()
            && self.modified_after.is_none()
            && self.modified_before.is_none()
            && self.sort == SortBy::Name
            && !self.reverse
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedCli<'a> {
    limit: usize,
    kind: EntryKind,
    scope: Option<(u8, Vec<&'a str>)>,
    query: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedCliV2<'a> {
    limit: usize,
    filter: QueryFilter,
    scope: Option<(u8, Vec<&'a str>)>,
    excludes: Vec<(u8, Vec<&'a str>)>,
    want_meta: bool,
    query: &'a str,
}

impl ParsedCliV2<'_> {
    fn allows_fuzzy(&self) -> bool {
        !self.query.trim().is_empty()
            && !self.filter.exact
            && self.filter.sort == SortBy::Name
            && !self.filter.reverse
            && !self.filter.needs_meta()
    }
}

pub fn compact_heap() {
    unsafe {
        let heap = GetProcessHeap();
        if !heap.is_null() {
            HeapCompact(heap, 0);
        }
        SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
    }
}

fn prefer_performance() {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            std::ptr::from_ref(&state).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
}

enum Source {
    Internal(Volume),
    Attached(Arc<media::Index>),
}

struct Drive {
    letter: u8,
    source: Source,
    snapshot: Option<PathBuf>,
    state: Option<(Catalog, SearchIndex)>,
}

struct Found {
    response: Vec<u8>,
    journal: Duration,
    access: Duration,
    root: Option<Root>,
}

impl Found {
    fn new(journal: Duration) -> Self {
        Self {
            response: Vec::new(),
            journal,
            access: Duration::ZERO,
            root: None,
        }
    }

    fn collect(
        self,
        response: &mut Vec<u8>,
        journal: &mut Duration,
        access: &mut Duration,
        roots: &mut Vec<Mutex<Option<Root>>>,
    ) {
        response.extend_from_slice(&self.response);
        *journal += self.journal;
        *access += self.access;
        roots.push(Mutex::new(self.root));
    }
}

fn each_drive_indexed<T: Send>(
    drives: &mut [Drive],
    work: impl Fn(usize, &mut Drive) -> T + Sync,
) -> Vec<T> {
    let Some((first, rest)) = drives.split_first_mut() else {
        return Vec::new();
    };
    if rest.is_empty() {
        return vec![work(0, first)];
    }
    let count = drives.len();
    let inputs: Vec<Mutex<Option<&mut Drive>>> = drives
        .iter_mut()
        .map(|drive| Mutex::new(Some(drive)))
        .collect();
    let outputs: Vec<Mutex<Option<T>>> = (0..count).map(|_| Mutex::new(None)).collect();
    crate::pool::run_drives(count, |idx| {
        if let Some(drive) = inputs[idx].lock().unwrap().take() {
            let value = work(idx, drive);
            *outputs[idx].lock().unwrap() = Some(value);
        }
    });
    outputs
        .into_iter()
        .map(|slot| slot.into_inner().unwrap().unwrap())
        .collect()
}

fn each_drive<T: Send>(drives: &mut [Drive], work: impl Fn(&mut Drive) -> T + Sync) -> Vec<T> {
    each_drive_indexed(drives, |_, drive| work(drive))
}

impl Drive {
    fn attached(index: Arc<media::Index>) -> Self {
        Self {
            letter: index.letter(),
            source: Source::Attached(index),
            snapshot: None,
            state: None,
        }
    }

    fn index(&self) -> Option<&(Catalog, SearchIndex)> {
        match &self.source {
            Source::Internal(_) => self.state.as_ref(),
            Source::Attached(index) => Some(&index.data),
        }
    }

    fn root(&self) -> io::Result<Root> {
        match &self.source {
            Source::Internal(volume) => Root::open(&volume.key),
            Source::Attached(index) => index.root(),
        }
    }

    fn name(&self) -> String {
        format!("{}:", self.letter as char)
    }
}

fn local_drives_from_raw(mask: u32) -> u32 {
    (0..26u8)
        .filter(|index| mask & (1 << index) != 0)
        .filter(|index| {
            let root = [
                u16::from(b'A' + index),
                u16::from(b':'),
                u16::from(b'\\'),
                0,
            ];
            matches!(
                unsafe { GetDriveTypeW(root.as_ptr()) },
                DRIVE_FIXED | DRIVE_REMOVABLE
            )
        })
        .fold(0, |mask, index| mask | (1 << index))
}

pub fn local_drives() -> u32 {
    local_drives_from_raw(unsafe { GetLogicalDrives() })
}

fn sync_drives(drives: &mut Vec<Drive>, mask: u32, log: bool, cache: Option<&Path>) {
    drives.retain(|drive| mask & (1 << (drive.letter - b'A')) != 0);
    for index in 0..26u8 {
        let letter = b'A' + index;
        if mask & (1 << index) == 0 || drives.iter().any(|drive| drive.letter == letter) {
            continue;
        }
        let name = format!("{}:", letter as char);
        let opened = Volume::open(&name).and_then(|volume| {
            let snapshot = cache.map(|dir| dir.join(format!("{}.bin", volume.key)));
            let state = load_or_build(&volume, snapshot.as_deref())?;
            Ok(Drive {
                letter,
                source: Source::Internal(volume),
                snapshot,
                state: Some(state),
            })
        });
        match opened {
            Ok(drive) => {
                if log {
                    let (files, folders) = drive.index().unwrap().0.counts();
                    println!("Đã lập chỉ mục ổ {name}: {files} tệp, {folders} thư mục.");
                }
                drives.push(drive);
            }
            Err(error) => {
                if log {
                    eprintln!("Bỏ qua ổ {name}: {error}");
                }
            }
        }
    }
    drives.sort_by_key(|drive| drive.letter);
    compact_heap();
}

pub fn serve(log: bool) -> io::Result<()> {
    serve_with_cache(log, None)
}

pub(crate) fn serve_with_cache(log: bool, cache: Option<&Path>) -> io::Result<()> {
    prefer_performance();
    let endpoint = Endpoint::new();
    let server = endpoint.listen()?;
    let mut internal = Vec::new();
    sync_drives(&mut internal, media::internal_mask(), log, cache);
    let mask = drive_mask(&internal);
    let media_endpoint = Endpoint::media();
    let secondary = media_endpoint.listen()?;
    let media = Media::start(mask)?;
    std::thread::Builder::new()
        .name("volume-queries".into())
        .spawn(move || {
            crate::pool::isolate_worker();
            let _ = serve_requests(media_endpoint, secondary, Vec::new(), Some(media), false);
        })?;
    serve_requests(endpoint, server, internal, None, log)
}

fn drive_mask(drives: &[Drive]) -> u32 {
    drives
        .iter()
        .fold(0, |mask, d| mask | (1 << (d.letter - b'A')))
}

const MEDIA_REVISION: &str = "\x01revision";

fn serve_requests(
    endpoint: Endpoint,
    mut server: crate::pipe::Server,
    mut internal: Vec<Drive>,
    media: Option<Media>,
    log: bool,
) -> io::Result<()> {
    let mut trace = std::env::var_os("GONAVO_BROKER_TIMING_FILE")
        .filter(|_| media.is_none())
        .map(|path| OpenOptions::new().append(true).create(true).open(path))
        .transpose()?;
    if log {
        println!("Bộ lập chỉ mục đã sẵn sàng.");
    }
    loop {
        server.accept(|pipe| {
            let request = read_frame(pipe, REQUEST_LIMIT)?;
            let query = std::str::from_utf8(&request).map_err(io::Error::other)?;
            drop(endpoint.impersonate(pipe)?);
            if let Some(media) = &media
                && query == MEDIA_REVISION
            {
                write_frame(pipe, &media.revision().to_le_bytes())?;
                return read_frame(pipe, 0).map(|_| ());
            }
            if !valid_request(query) {
                return Err(invalid_request());
            }
            let mut attached;
            let drives = if let Some(media) = &media {
                attached = media
                    .indexes()
                    .into_iter()
                    .map(Drive::attached)
                    .collect::<Vec<_>>();
                &mut attached
            } else {
                &mut internal
            };
            let start = Instant::now();
            let deadline = start + IO_TIMEOUT / 2;
            let mut response = Vec::new();
            let mut journal = Duration::ZERO;
            let mut access_time = Duration::ZERO;
            if let Some(rest) = query.strip_prefix(CONTENT_PREFIX) {
                let (extensions, scope) =
                    decode_content_request(rest).ok_or_else(invalid_request)?;
                let in_scope =
                    |letter: u8| scope.as_ref().is_none_or(|(wanted, _)| *wanted == letter);
                let active_drives = drives
                    .iter()
                    .filter(|drive| in_scope(drive.letter))
                    .count()
                    .max(1);
                let per_drive = (CONTENT_LIMIT / active_drives).max(256);
                let drive_budget = RESPONSE_LIMIT / active_drives;
                for drive in drives.iter_mut().filter(|drive| in_scope(drive.letter)) {
                    if Instant::now() >= deadline {
                        break;
                    }
                    if refresh(drive).is_err() {
                        continue;
                    }
                    let Some((catalog, index)) = drive.index() else {
                        continue;
                    };
                    let parts = scope.as_ref().map(|(_, parts)| parts.as_slice());
                    let slots = content_slots(catalog, index, &extensions, parts, per_drive);
                    if slots.is_empty() {
                        continue;
                    }
                    let _identity = endpoint.impersonate(pipe)?;
                    if let Ok(mut root) = drive.root() {
                        let drive_limit = (response.len() + drive_budget).min(RESPONSE_LIMIT);
                        visible_response_limit(
                            &mut root,
                            catalog,
                            &slots,
                            &format!("{}\\", drive.name()),
                            deadline,
                            per_drive,
                            drive_limit,
                            false,
                            &mut access_time,
                            &mut response,
                        );
                    }
                }
                write_frame(pipe, &response)?;
                read_frame(pipe, 0)?;
                return Ok(());
            }
            let measure = trace.is_some();
            let client = &*pipe;
            if let Some(rest) = query.strip_prefix(CLI_V2_PREFIX) {
                let parsed = decode_cli_v2_request(rest).ok_or_else(invalid_request)?;
                let target_letter = parsed.scope.as_ref().map(|(letter, _)| *letter);
                let drive_excluded = |letter: u8| {
                    parsed
                        .excludes
                        .iter()
                        .any(|(ex_letter, parts)| *ex_letter == letter && parts.is_empty())
                };
                let active_drives = drives
                    .iter()
                    .filter(|drive| {
                        target_letter.is_none_or(|letter| drive.letter == letter)
                            && !drive_excluded(drive.letter)
                    })
                    .count();
                let drive_budget = RESPONSE_LIMIT / active_drives.max(1);
                let needs_meta = parsed.want_meta || parsed.filter.needs_meta();
                let query_needs_folder_sizes =
                    parsed.filter.kind != EntryKind::Files && parsed.filter.needs_size();
                let display_wants_folder_sizes =
                    parsed.filter.kind != EntryKind::Files && parsed.want_meta;
                let ranked = each_drive(drives, |drive| -> io::Result<Found> {
                    if target_letter.is_some_and(|letter| drive.letter != letter)
                        || drive_excluded(drive.letter)
                    {
                        return Ok(Found::new(Duration::ZERO));
                    }
                    let began = Instant::now();
                    let refreshed = refresh(drive);
                    if refreshed.is_ok() && needs_meta {
                        sync_meta_drive(drive, deadline);
                    }
                    let mut found = Found::new(began.elapsed());
                    if refreshed.is_err() {
                        return Ok(found);
                    }
                    let Some((catalog, index)) = drive.index() else {
                        return Ok(found);
                    };
                    let under = match &parsed.scope {
                        None => None,
                        Some((_, parts)) => match index.directory_scope(catalog, parts) {
                            Scope::All => None,
                            Scope::Under(id) => Some(id),
                            Scope::Missing => return Ok(found),
                        },
                    };
                    if parsed.filter.exact
                        && !index.has_exact_match(catalog, parsed.query, parsed.filter.kind)
                    {
                        return Ok(found);
                    }
                    let mut opened_root: Option<Root> = None;
                    if let Some(scope_id) = under {
                        let _identity = endpoint.impersonate(client)?;
                        let Ok(mut root) = drive.root() else {
                            return Ok(found);
                        };
                        let visible_scope = catalog
                            .slot_of_id(scope_id)
                            .and_then(|slot| catalog.path_components(slot))
                            .is_some_and(|components| root.visible(&components));
                        if !visible_scope {
                            found.root = Some(root);
                            return Ok(found);
                        }
                        opened_root = Some(root);
                    }
                    let drive_filter =
                        drive_query_filter(drive.letter, index, catalog, &parsed, under);
                    let mut folder_sizes = query_needs_folder_sizes
                        .then(|| catalog.folder_sizes(under, &drive_filter.exclude));
                    let initial_budget =
                        v2_candidate_budget(parsed.limit, drive_filter.sort, under.is_some());
                    let slots = index.query_filtered(
                        catalog,
                        parsed.query,
                        initial_budget,
                        &drive_filter,
                        folder_sizes.as_ref(),
                    );
                    if slots.is_empty() {
                        found.root = opened_root;
                        return Ok(found);
                    }
                    let _identity = endpoint.impersonate(client)?;
                    let Some(mut root) = opened_root.or_else(|| drive.root().ok()) else {
                        return Ok(found);
                    };
                    if folder_sizes.is_none()
                        && display_wants_folder_sizes
                        && slots.iter().any(|&slot| {
                            catalog
                                .entry_meta(slot)
                                .is_some_and(|(directory, _, _)| directory)
                        })
                    {
                        folder_sizes = Some(catalog.folder_sizes(under, &drive_filter.exclude));
                    }
                    let prefix = format!("{}\\", drive.name());
                    let returned = visible_v2_response(
                        &mut root,
                        catalog,
                        &slots,
                        folder_sizes.as_ref(),
                        &prefix,
                        deadline,
                        parsed.limit,
                        drive_budget,
                        measure,
                        &mut found.access,
                        &mut found.response,
                    );
                    if returned < parsed.limit
                        && slots.len() == initial_budget
                        && drive_filter.sort != SortBy::Name
                        && Instant::now() < deadline
                        && found.response.len() + 256 < drive_budget
                    {
                        let expanded = (initial_budget.saturating_mul(8)).min(65_536);
                        let more = index.query_filtered(
                            catalog,
                            parsed.query,
                            expanded,
                            &drive_filter,
                            folder_sizes.as_ref(),
                        );
                        if more.len() > initial_budget {
                            visible_v2_response(
                                &mut root,
                                catalog,
                                &more[initial_budget..],
                                folder_sizes.as_ref(),
                                &prefix,
                                deadline,
                                parsed.limit - returned,
                                drive_budget,
                                measure,
                                &mut found.access,
                                &mut found.response,
                            );
                        }
                    }
                    found.root = Some(root);
                    Ok(found)
                });
                let mut roots = Vec::with_capacity(drives.len());
                for found in ranked {
                    found?.collect(&mut response, &mut journal, &mut access_time, &mut roots);
                }
                if response.is_empty() && Instant::now() < deadline && parsed.allows_fuzzy() {
                    let fuzzy = each_drive_indexed(drives, |idx, drive| -> io::Result<Found> {
                        if target_letter.is_some_and(|letter| drive.letter != letter)
                            || drive_excluded(drive.letter)
                        {
                            return Ok(Found::new(Duration::ZERO));
                        }
                        let mut found = Found::new(Duration::ZERO);
                        if Instant::now() >= deadline {
                            return Ok(found);
                        }
                        let Some((catalog, index)) = drive.index() else {
                            return Ok(found);
                        };
                        let under = match &parsed.scope {
                            None => None,
                            Some((_, parts)) => match index.directory_scope(catalog, parts) {
                                Scope::All => None,
                                Scope::Under(id) => Some(id),
                                Scope::Missing => return Ok(found),
                            },
                        };
                        let drive_filter =
                            drive_query_filter(drive.letter, index, catalog, &parsed, under);
                        let slots = index.fuzzy_ids_query_filtered(
                            catalog,
                            parsed.query,
                            fuzzy_budget(parsed.limit),
                            &drive_filter,
                        );
                        if slots.is_empty() {
                            return Ok(found);
                        }
                        let _identity = endpoint.impersonate(client)?;
                        let existing = roots.get(idx).and_then(|slot| slot.lock().unwrap().take());
                        if let Some(mut root) = existing.or_else(|| drive.root().ok()) {
                            let has_dirs = display_wants_folder_sizes
                                && slots.iter().any(|&slot| {
                                    catalog
                                        .entry_meta(slot)
                                        .is_some_and(|(directory, _, _)| directory)
                                });
                            let folder_sizes = has_dirs
                                .then(|| catalog.folder_sizes(under, &drive_filter.exclude));
                            visible_v2_response(
                                &mut root,
                                catalog,
                                &slots,
                                folder_sizes.as_ref(),
                                &format!("{}\\", drive.name()),
                                deadline,
                                parsed.limit,
                                drive_budget,
                                measure,
                                &mut found.access,
                                &mut found.response,
                            );
                            found.root = Some(root);
                        }
                        Ok(found)
                    });
                    for found in fuzzy {
                        found?.collect(&mut response, &mut journal, &mut access_time, &mut roots);
                    }
                }
                let searched = start.elapsed();
                write_frame(pipe, &response)?;
                drop(roots);
                read_frame(pipe, 0)?;
                if let Some(trace) = trace.as_mut() {
                    let _ = writeln!(
                        trace,
                        "{},{},{},{}",
                        journal.as_micros(),
                        0,
                        access_time.as_micros(),
                        searched
                            .saturating_sub(journal)
                            .saturating_sub(access_time)
                            .as_micros()
                    );
                }
                return Ok(());
            }
            if let Some(rest) = query.strip_prefix(CLI_PREFIX) {
                let parsed = decode_cli_request(rest).ok_or_else(invalid_request)?;
                let target_letter = parsed.scope.as_ref().map(|(letter, _)| *letter);
                let active_drives = drives
                    .iter()
                    .filter(|drive| target_letter.is_none_or(|letter| drive.letter == letter))
                    .count();
                let drive_budget = RESPONSE_LIMIT / active_drives.max(1);
                let ranked = each_drive(drives, |drive| -> io::Result<Found> {
                    if target_letter.is_some_and(|letter| drive.letter != letter) {
                        return Ok(Found::new(Duration::ZERO));
                    }
                    let began = Instant::now();
                    let refreshed = refresh(drive);
                    let mut found = Found::new(began.elapsed());
                    if refreshed.is_err() {
                        return Ok(found);
                    }
                    let Some((catalog, index)) = drive.index() else {
                        return Ok(found);
                    };
                    let slots = cli_slots(index, catalog, &parsed, false);
                    if slots.is_empty() {
                        return Ok(found);
                    }
                    let _identity = endpoint.impersonate(client)?;
                    if let Ok(mut root) = drive.root() {
                        visible_response_limit(
                            &mut root,
                            catalog,
                            &slots,
                            &format!("{}\\", drive.name()),
                            deadline,
                            parsed.limit,
                            drive_budget,
                            measure,
                            &mut found.access,
                            &mut found.response,
                        );
                        found.root = Some(root);
                    }
                    Ok(found)
                });
                let mut roots = Vec::with_capacity(drives.len());
                for found in ranked {
                    found?.collect(&mut response, &mut journal, &mut access_time, &mut roots);
                }
                if response.is_empty() && Instant::now() < deadline {
                    let fuzzy = each_drive_indexed(drives, |idx, drive| -> io::Result<Found> {
                        if target_letter.is_some_and(|letter| drive.letter != letter) {
                            return Ok(Found::new(Duration::ZERO));
                        }
                        let mut found = Found::new(Duration::ZERO);
                        if Instant::now() >= deadline {
                            return Ok(found);
                        }
                        let Some((catalog, index)) = drive.index() else {
                            return Ok(found);
                        };
                        let slots = cli_slots(index, catalog, &parsed, true);
                        if slots.is_empty() {
                            return Ok(found);
                        }
                        let _identity = endpoint.impersonate(client)?;
                        let existing = roots.get(idx).and_then(|slot| slot.lock().unwrap().take());
                        if let Some(mut root) = existing.or_else(|| drive.root().ok()) {
                            visible_response_limit(
                                &mut root,
                                catalog,
                                &slots,
                                &format!("{}\\", drive.name()),
                                deadline,
                                parsed.limit,
                                drive_budget,
                                measure,
                                &mut found.access,
                                &mut found.response,
                            );
                            found.root = Some(root);
                        }
                        Ok(found)
                    });
                    for found in fuzzy {
                        found?.collect(&mut response, &mut journal, &mut access_time, &mut roots);
                    }
                }
                let searched = start.elapsed();
                write_frame(pipe, &response)?;
                drop(roots);
                read_frame(pipe, 0)?;
                if let Some(trace) = trace.as_mut() {
                    let _ = writeln!(
                        trace,
                        "{},{},{},{}",
                        journal.as_micros(),
                        0,
                        access_time.as_micros(),
                        searched
                            .saturating_sub(journal)
                            .saturating_sub(access_time)
                            .as_micros()
                    );
                }
                return Ok(());
            }
            let drive_budget = RESPONSE_LIMIT / drives.len().max(1);
            let ranked = each_drive(drives, |drive| -> io::Result<Found> {
                let began = Instant::now();
                let refreshed = refresh(drive);
                let mut found = Found::new(began.elapsed());
                if refreshed.is_err() {
                    return Ok(found);
                }
                let Some((catalog, index)) = drive.index() else {
                    return Ok(found);
                };
                let slots = index.ranked_ids(catalog, query, RESULT_LIMIT * 6);
                if slots.is_empty() {
                    return Ok(found);
                }
                let _identity = endpoint.impersonate(client)?;
                if let Ok(mut root) = drive.root() {
                    visible_response(
                        &mut root,
                        catalog,
                        &slots,
                        &format!("{}\\", drive.name()),
                        deadline,
                        drive_budget,
                        measure,
                        &mut found.access,
                        &mut found.response,
                    );
                    found.root = Some(root);
                }
                Ok(found)
            });
            let mut roots = Vec::with_capacity(drives.len());
            for found in ranked {
                found?.collect(&mut response, &mut journal, &mut access_time, &mut roots);
            }
            if response.is_empty() && Instant::now() < deadline {
                let fuzzy = each_drive_indexed(drives, |idx, drive| -> io::Result<Found> {
                    let mut found = Found::new(Duration::ZERO);
                    if Instant::now() >= deadline {
                        return Ok(found);
                    }
                    let Some((catalog, index)) = drive.index() else {
                        return Ok(found);
                    };
                    let slots = index.fuzzy_ids(catalog, query, RESULT_LIMIT * 4);
                    if slots.is_empty() {
                        return Ok(found);
                    }
                    let _identity = endpoint.impersonate(client)?;
                    let existing = roots.get(idx).and_then(|slot| slot.lock().unwrap().take());
                    if let Some(mut root) = existing.or_else(|| drive.root().ok()) {
                        visible_response(
                            &mut root,
                            catalog,
                            &slots,
                            &format!("{}\\", drive.name()),
                            deadline,
                            drive_budget,
                            measure,
                            &mut found.access,
                            &mut found.response,
                        );
                        found.root = Some(root);
                    }
                    Ok(found)
                });
                for found in fuzzy {
                    found?.collect(&mut response, &mut journal, &mut access_time, &mut roots);
                }
            }
            let searched = start.elapsed();
            write_frame(pipe, &response)?;
            drop(roots);
            read_frame(pipe, 0)?;
            if let Some(trace) = trace.as_mut() {
                let _ = writeln!(
                    trace,
                    "{},{},{},{}",
                    journal.as_micros(),
                    0,
                    access_time.as_micros(),
                    searched
                        .saturating_sub(journal)
                        .saturating_sub(access_time)
                        .as_micros()
                );
            }
            Ok(())
        })?;
    }
}

fn refresh(drive: &mut Drive) -> io::Result<()> {
    let Source::Internal(volume) = &drive.source else {
        return Ok(());
    };
    let mut current = match drive.state.take() {
        Some(previous) => previous,
        None => load_or_build(volume, drive.snapshot.as_deref())?,
    };
    let changes = volume.refresh(&mut current.0, volume.journal()?);
    match changes {
        Ok(Some(true)) => current.1.update(&mut current.0),
        Ok(Some(false)) => {}
        Ok(None) => {
            drop(current);
            current = build(volume, drive.snapshot.as_deref())?;
            compact_heap();
        }
        Err(error) => return Err(error),
    }
    drive.state = Some(current);
    Ok(())
}

fn sync_meta_drive(drive: &mut Drive, deadline: Instant) {
    if let Source::Internal(volume) = &drive.source
        && let Some((catalog, _)) = drive.state.as_mut()
    {
        volume.sync_meta(catalog, deadline);
    }
}

fn load_or_build(volume: &Volume, path: Option<&Path>) -> io::Result<(Catalog, SearchIndex)> {
    if let Some(path) = path
        && let Ok(file) = std::fs::File::open(path)
    {
        let journal = volume.journal()?;
        if let Ok(mut catalog) = Catalog::read_if_current(file, |catalog| journal.covers(catalog)) {
            let mut index = catalog.search_index();
            let cursor = catalog.cursor;
            if let Ok(Some(changed)) = volume.refresh(&mut catalog, volume.journal()?) {
                if catalog.cursor.saturating_sub(cursor) >= 8 * 1024 * 1024 {
                    if changed {
                        catalog.remove_unreachable();
                        index = catalog.search_index();
                    }
                    let _ = catalog.store(path);
                } else if changed {
                    index.update(&mut catalog);
                }
                return Ok((catalog, index));
            }
        }
    }
    build(volume, path)
}

fn build(volume: &Volume, path: Option<&Path>) -> io::Result<(Catalog, SearchIndex)> {
    for _ in 0..3 {
        let mut catalog = volume.build(volume.journal()?)?;
        if volume.refresh(&mut catalog, volume.journal()?)?.is_some() {
            catalog.remove_unreachable();
            let index = catalog.search_index();
            if let Some(path) = path {
                let _ = catalog.store(path);
            }
            return Ok((catalog, index));
        }
    }
    Err(io::Error::other(
        "Không dựng được chỉ mục do nhật ký NTFS thay đổi",
    ))
}

#[allow(clippy::too_many_arguments)]
fn visible_response(
    root: &mut Root,
    catalog: &Catalog,
    slots: &[crate::catalog::Slot],
    prefix: &str,
    deadline: Instant,
    byte_limit: usize,
    measure_access: bool,
    access_time: &mut Duration,
    response: &mut Vec<u8>,
) {
    visible_response_limit(
        root,
        catalog,
        slots,
        prefix,
        deadline,
        RESULT_LIMIT,
        byte_limit,
        measure_access,
        access_time,
        response,
    );
}

#[allow(clippy::too_many_arguments)]
fn visible_response_limit(
    root: &mut Root,
    catalog: &Catalog,
    slots: &[crate::catalog::Slot],
    prefix: &str,
    deadline: Instant,
    limit: usize,
    byte_limit: usize,
    measure_access: bool,
    access_time: &mut Duration,
    response: &mut Vec<u8>,
) {
    let mut returned = 0;
    let prefix_utf16: Vec<u16> = prefix.encode_utf16().collect();
    let mut path: Vec<u16> = Vec::with_capacity(260);
    let est = limit.min(slots.len()).min(64).saturating_mul(128);
    if response.capacity() < response.len() + est {
        response.reserve(est);
    }
    for &slot in slots {
        if Instant::now() >= deadline {
            break;
        }
        let Some(components) = catalog.path_components(slot) else {
            continue;
        };
        let start = measure_access.then(Instant::now);
        let visible = root.visible(&components);
        if let Some(start) = start {
            *access_time += start.elapsed();
        }
        if !visible {
            continue;
        }
        path.clear();
        path.extend_from_slice(&prefix_utf16);
        for (position, component) in components.iter().enumerate() {
            if position > 0 {
                path.push(u16::from(b'\\'));
            }
            path.extend_from_slice(&component.name);
        }
        let needed = 4 + path.len() * 2;
        if response.len() + needed > byte_limit {
            break;
        }
        response.reserve(needed);
        response.extend_from_slice(&(path.len() as u32).to_le_bytes());
        for &unit in &path {
            response.extend_from_slice(&unit.to_le_bytes());
        }
        returned += 1;
        if returned == limit {
            break;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn visible_v2_response(
    root: &mut Root,
    catalog: &Catalog,
    slots: &[crate::catalog::Slot],
    folder_sizes: Option<&FolderSizes>,
    prefix: &str,
    deadline: Instant,
    limit: usize,
    byte_limit: usize,
    measure_access: bool,
    access_time: &mut Duration,
    response: &mut Vec<u8>,
) -> usize {
    let mut returned = 0;
    let has_mft_meta = catalog.has_mft_meta();
    let prefix_utf16: Vec<u16> = prefix.encode_utf16().collect();
    let mut path: Vec<u16> = Vec::with_capacity(260);
    let est = limit.min(slots.len()).min(64).saturating_mul(144);
    if response.capacity() < response.len() + est {
        response.reserve(est);
    }
    for &slot in slots {
        if Instant::now() >= deadline {
            break;
        }
        let Some((directory, file_size, modified)) = catalog.entry_meta(slot) else {
            continue;
        };
        let Some(components) = catalog.path_components(slot) else {
            continue;
        };
        let start = measure_access.then(Instant::now);
        let visible = root.visible(&components);
        if let Some(start) = start {
            *access_time += start.elapsed();
        }
        if !visible {
            continue;
        }
        path.clear();
        path.extend_from_slice(&prefix_utf16);
        for (position, component) in components.iter().enumerate() {
            if position > 0 {
                path.push(u16::from(b'\\'));
            }
            path.extend_from_slice(&component.name);
        }
        let needed = 17 + path.len() * 2;
        if response.len() + needed > byte_limit {
            break;
        }
        let (has_size, size) = if directory {
            match folder_sizes {
                Some(sizes) if has_mft_meta => (true, sizes.get(slot)),
                _ => (false, 0),
            }
        } else if has_mft_meta {
            (true, file_size)
        } else {
            (false, 0)
        };
        let flags = u8::from(directory) | if has_size { HIT_FLAG_SIZE } else { 0 };
        response.reserve(needed);
        response.push(flags);
        response.extend_from_slice(&modified.to_le_bytes());
        response.extend_from_slice(&size.to_le_bytes());
        response.extend_from_slice(&(path.len() as u32).to_le_bytes());
        for &unit in &path {
            response.extend_from_slice(&unit.to_le_bytes());
        }
        returned += 1;
        if returned == limit {
            break;
        }
    }
    returned
}

fn encode_content_request(extensions: &[String], scope: Option<&Path>) -> io::Result<String> {
    let mut request = format!("{CONTENT_PREFIX}{}", extensions.join(","));
    if let Some(scope) = scope {
        request.push('\t');
        request.push_str(scope.to_str().ok_or_else(invalid_request)?);
    }
    if !valid_request(&request) {
        return Err(invalid_request());
    }
    Ok(request)
}

type ContentRequest<'a> = (Vec<String>, Option<(u8, Vec<&'a str>)>);

fn decode_content_request(rest: &str) -> Option<ContentRequest<'_>> {
    if rest.contains('\0') {
        return None;
    }
    let (extensions, scope) = match rest.split_once('\t') {
        Some((extensions, scope)) => (extensions, Some(parse_scope(scope)?)),
        None => (rest, None),
    };
    let extensions = extensions
        .split(',')
        .filter(|extension| !extension.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    Some((extensions, scope))
}

fn content_slots(
    catalog: &Catalog,
    index: &SearchIndex,
    extensions: &[String],
    scope: Option<&[&str]>,
    limit: usize,
) -> Vec<crate::catalog::Slot> {
    let under = match scope.map(|parts| index.directory_scope(catalog, parts)) {
        None | Some(Scope::All) => None,
        Some(Scope::Under(id)) => Some(id),
        Some(Scope::Missing) => return Vec::new(),
    };
    catalog.content_slots(extensions, under, limit)
}

pub fn content_candidates(extensions: &[String], scope: Option<&Path>) -> io::Result<Vec<PathBuf>> {
    let request = encode_content_request(extensions, scope)?;
    let mut pipe = Endpoint::new().connect()?;
    write_frame(&mut pipe, request.as_bytes())?;
    let response = read_frame(&mut pipe, RESPONSE_LIMIT)?;
    write_frame(&mut pipe, &[])?;
    let mut paths = decode_paths_limit(&response, CONTENT_LIMIT)?;
    if let Ok(bytes) = media_request(request.as_bytes())
        && let Ok(attached) = decode_paths_limit(&bytes, CONTENT_LIMIT)
    {
        paths.extend(attached);
    }
    prioritize_content_paths(&mut paths);
    Ok(paths)
}

fn prioritize_content_paths(paths: &mut Vec<PathBuf>) {
    paths.retain(|p| !crate::content::is_ignored_path(&p.to_string_lossy().to_ascii_lowercase()));
    paths.sort_by_key(|p| {
        let lower = p.to_string_lossy().to_ascii_lowercase();
        (
            crate::content::is_office_path(&lower),
            crate::content::path_priority(&lower),
        )
    });
}

pub fn query(query: &str) -> io::Result<Vec<PathBuf>> {
    if !valid_query(query) {
        return Err(invalid_request());
    }
    let mut pipe = Endpoint::new().connect()?;
    write_frame(&mut pipe, query.as_bytes())?;
    let response = read_frame(&mut pipe, RESPONSE_LIMIT)?;
    write_frame(&mut pipe, &[])?;
    let mut paths = decode_paths(&response)?;
    if let Ok(bytes) = media_request(query.as_bytes())
        && let Ok(attached) = decode_paths(&bytes)
    {
        paths.extend(attached);
    }
    Ok(paths)
}

fn media_request(request: &[u8]) -> io::Result<Vec<u8>> {
    let mut pipe = Endpoint::media().connect()?;
    write_frame(&mut pipe, request)?;
    let response = read_frame(&mut pipe, RESPONSE_LIMIT)?;
    write_frame(&mut pipe, &[])?;
    Ok(response)
}

pub(crate) fn media_revision() -> io::Result<u64> {
    let bytes = media_request(MEDIA_REVISION.as_bytes())?;
    Ok(u64::from_le_bytes(
        bytes.try_into().map_err(|_| invalid_request())?,
    ))
}

pub(crate) fn attached_files(
    req: &CliQuery<'_>,
    local: Option<&Media>,
) -> io::Result<Vec<(PathBuf, bool)>> {
    let Some(local) = local else {
        return query_media(req).map(typed_paths);
    };
    let scope = request_scope(req)?;
    let mut items = Vec::new();
    for index in local.indexes() {
        if scope
            .as_ref()
            .is_some_and(|(letter, _)| *letter != index.letter())
        {
            continue;
        }
        let (catalog, search) = &index.data;
        let parts = scope.as_ref().map(|(_, parts)| parts.as_slice());
        let slots = catalog_slots(catalog, search, req, parts);
        let Ok(mut root) = index.root() else {
            continue;
        };
        let prefix = format!("{}:\\", index.letter() as char);
        let slots: Vec<_> = slots
            .into_iter()
            .filter(|&slot| {
                catalog
                    .path_components(slot)
                    .is_some_and(|p| root.visible(&p))
            })
            .take(req.limit)
            .collect();
        append_local_typed(catalog, &slots, &prefix, req.limit, &mut items);
    }
    Ok(items)
}

pub fn launcher_query(query: &str) -> CliQuery<'_> {
    CliQuery {
        query,
        limit: LAUNCHER_LIMIT,
        kind: EntryKind::Any,
        scope: None,
        exclude: &[],
        exact: false,
        no_nested: false,
        max_depth: None,
        min_size: None,
        max_size: None,
        modified_after: None,
        modified_before: None,
        sort: SortBy::Name,
        reverse: false,
        want_meta: false,
    }
}

pub fn query_launcher(query: &str) -> io::Result<Vec<(PathBuf, bool)>> {
    if !valid_query(query) {
        return Err(invalid_request());
    }
    query_launcher_with(&launcher_query(query))
}

pub fn query_launcher_with(req: &CliQuery<'_>) -> io::Result<Vec<(PathBuf, bool)>> {
    query_internal(req).map(typed_paths)
}

fn typed_paths(hits: Vec<CliHit>) -> Vec<(PathBuf, bool)> {
    hits.into_iter().map(|hit| (hit.path, hit.folder)).collect()
}

fn query_media(req: &CliQuery<'_>) -> io::Result<Vec<CliHit>> {
    let encoded = encode_cli_v2_request(req)?;
    decode_cli_hits(
        &media_request(encoded.as_bytes())?,
        CLI_MAX_LIMIT * DRIVE_LIMIT,
    )
}

pub fn query_cli(req: &CliQuery<'_>) -> io::Result<Vec<CliHit>> {
    let mut hits = query_internal(req)?;
    if (req.scope.is_none() || hits.is_empty())
        && let Ok(extra) = query_media(req)
    {
        hits.extend(extra);
    }
    Ok(hits)
}

fn query_internal(req: &CliQuery<'_>) -> io::Result<Vec<CliHit>> {
    let encoded = encode_cli_v2_request(req)?;
    let mut pipe = Endpoint::new().connect()?;
    write_frame(&mut pipe, encoded.as_bytes())?;
    let response = match read_frame(&mut pipe, RESPONSE_LIMIT) {
        Ok(response) => response,
        Err(error) if is_legacy_disconnect(&error) => {
            if !req.is_v1_compatible() {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "legacy service v2",
                ));
            }
            return query_cli_v1(req);
        }
        Err(error) => return Err(error),
    };
    write_frame(&mut pipe, &[])?;
    decode_cli_hits(&response, CLI_MAX_LIMIT * DRIVE_LIMIT)
}

fn query_cli_v1(req: &CliQuery<'_>) -> io::Result<Vec<CliHit>> {
    let encoded = encode_cli_request(req)?;
    let mut pipe = Endpoint::new().connect()?;
    write_frame(&mut pipe, encoded.as_bytes())?;
    let paths = match read_frame(&mut pipe, RESPONSE_LIMIT) {
        Ok(response) => {
            write_frame(&mut pipe, &[])?;
            decode_paths_limit(&response, CLI_MAX_LIMIT * DRIVE_LIMIT)?
        }
        Err(error) if is_legacy_disconnect(&error) => {
            if req.scope.is_some() {
                return Err(io::Error::new(io::ErrorKind::Unsupported, "legacy service"));
            }
            query(req.query)?
        }
        Err(error) => return Err(error),
    };
    Ok(paths
        .into_iter()
        .map(|path| {
            let folder = path.is_dir();
            CliHit {
                path,
                folder,
                size: None,
                modified: None,
            }
        })
        .collect())
}

fn is_legacy_disconnect(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::BrokenPipe | io::ErrorKind::UnexpectedEof
    ) || matches!(error.raw_os_error(), Some(109 | 232 | 233))
}

fn candidate_budget(limit: usize) -> usize {
    limit
        .saturating_mul(6)
        .min(limit.saturating_mul(2).saturating_add(120))
        .min(4096)
}

fn v2_candidate_budget(limit: usize, sort: SortBy, scoped: bool) -> usize {
    if sort != SortBy::Name {
        if scoped {
            limit.saturating_add(16).min(4096)
        } else {
            limit.saturating_mul(2).saturating_add(64).min(4096)
        }
    } else {
        candidate_budget(limit)
    }
}

fn fuzzy_budget(limit: usize) -> usize {
    limit
        .saturating_mul(4)
        .min(limit.saturating_mul(2).saturating_add(80))
        .min(2048)
}

fn drive_query_filter(
    drive_letter: u8,
    index: &SearchIndex,
    catalog: &Catalog,
    parsed: &ParsedCliV2<'_>,
    under: Option<u64>,
) -> QueryFilter {
    let mut exclude = Vec::new();
    for (letter, parts) in &parsed.excludes {
        if *letter == drive_letter
            && let Scope::Under(id) = index.directory_scope(catalog, parts)
        {
            exclude.push(id);
        }
    }
    QueryFilter {
        under,
        exclude,
        ..parsed.filter.clone()
    }
}

fn cli_slots(
    index: &SearchIndex,
    catalog: &Catalog,
    parsed: &ParsedCli<'_>,
    fuzzy: bool,
) -> Vec<crate::catalog::Slot> {
    let under = match &parsed.scope {
        None => None,
        Some((_, parts)) => match index.directory_scope(catalog, parts) {
            Scope::All => None,
            Scope::Under(id) => Some(id),
            Scope::Missing => return Vec::new(),
        },
    };
    let filter = Filter {
        kind: parsed.kind,
        under,
    };
    if fuzzy {
        index.fuzzy_ids_filtered(catalog, parsed.query, fuzzy_budget(parsed.limit), filter)
    } else {
        index.ranked_ids_filtered(
            catalog,
            parsed.query,
            candidate_budget(parsed.limit),
            filter,
        )
    }
}

fn encode_cli_v2_request(req: &CliQuery<'_>) -> io::Result<String> {
    if req.limit == 0 || req.query.contains('\0') {
        return Err(invalid_request());
    }
    if req.query.trim().is_empty() && (req.exact || !has_non_query_constraint(req)) {
        return Err(invalid_request());
    }
    if req.max_depth == Some(0)
        || req.exclude.len() > MAX_EXCLUDES
        || (req.min_size.is_some() && req.max_size.is_some() && req.min_size > req.max_size)
        || (req.modified_after.is_some()
            && req.modified_before.is_some()
            && req.modified_after > req.modified_before)
    {
        return Err(invalid_request());
    }
    let limit = req.limit.min(CLI_MAX_LIMIT);
    let kind = match req.kind {
        EntryKind::Any => 'a',
        EntryKind::Files => 'f',
        EntryKind::Folders => 'd',
    };
    let mut flags = String::with_capacity(4);
    if req.exact {
        flags.push('e');
    }
    if req.no_nested {
        flags.push('n');
    }
    if req.reverse {
        flags.push('r');
    }
    if req.want_meta {
        flags.push('m');
    }
    let sort = match req.sort {
        SortBy::Name => 'n',
        SortBy::Size => 's',
        SortBy::Modified => 'm',
    };
    let scope = match req.scope {
        None => "",
        Some(path) => {
            let text = path.to_str().ok_or_else(invalid_request)?;
            if text.bytes().any(|byte| byte < 0x20) || parse_scope(text).is_none() {
                return Err(invalid_request());
            }
            text
        }
    };
    let mut excludes = String::new();
    for (idx, path) in req.exclude.iter().enumerate() {
        let text = path.to_str().ok_or_else(invalid_request)?;
        if text.bytes().any(|byte| byte < 0x20) || parse_scope(text).is_none() {
            return Err(invalid_request());
        }
        if idx > 0 {
            excludes.push(EXCLUDE_SEP);
        }
        excludes.push_str(text);
    }
    let min_size = req.min_size.map_or_else(String::new, |v| v.to_string());
    let max_size = req.max_size.map_or_else(String::new, |v| v.to_string());
    let mod_after = req
        .modified_after
        .map_or_else(String::new, |v| v.to_string());
    let mod_before = req
        .modified_before
        .map_or_else(String::new, |v| v.to_string());
    let max_depth = req.max_depth.map_or_else(String::new, |v| v.to_string());
    let encoded = format!(
        "{CLI_V2_PREFIX}{limit}\t{kind}\t{flags}\t{sort}\t{min_size}\t{max_size}\t{mod_after}\t{mod_before}\t{max_depth}\t{scope}\t{excludes}\t{}",
        req.query
    );
    if encoded.len() > REQUEST_LIMIT {
        return Err(invalid_request());
    }
    Ok(encoded)
}

fn has_non_query_constraint(req: &CliQuery<'_>) -> bool {
    req.scope.is_some()
        || !req.exclude.is_empty()
        || req.kind != EntryKind::Any
        || req.sort != SortBy::Name
        || req.min_size.is_some()
        || req.max_size.is_some()
        || req.modified_after.is_some()
        || req.modified_before.is_some()
        || req.max_depth.is_some()
}

fn decode_cli_v2_request(rest: &str) -> Option<ParsedCliV2<'_>> {
    if rest.contains('\0') {
        return None;
    }
    let mut fields = rest.splitn(12, '\t');
    let limit = fields.next()?.parse::<usize>().ok()?;
    if limit == 0 || limit > CLI_MAX_LIMIT {
        return None;
    }
    let kind = match fields.next()? {
        "a" => EntryKind::Any,
        "f" => EntryKind::Files,
        "d" => EntryKind::Folders,
        _ => return None,
    };
    let flags_text = fields.next()?;
    let mut exact = false;
    let mut no_nested = false;
    let mut reverse = false;
    let mut want_meta = false;
    for byte in flags_text.bytes() {
        match byte {
            b'e' => exact = true,
            b'n' => no_nested = true,
            b'r' => reverse = true,
            b'm' => want_meta = true,
            _ => return None,
        }
    }
    let sort = match fields.next()? {
        "n" => SortBy::Name,
        "s" => SortBy::Size,
        "m" => SortBy::Modified,
        _ => return None,
    };
    let parse_opt_u64 = |s: &str| -> Option<Option<u64>> {
        if s.is_empty() {
            Some(None)
        } else {
            Some(Some(s.parse::<u64>().ok()?))
        }
    };
    let parse_opt_u32 = |s: &str| -> Option<Option<u32>> {
        if s.is_empty() {
            Some(None)
        } else {
            Some(Some(s.parse::<u32>().ok()?))
        }
    };
    let min_size = parse_opt_u64(fields.next()?)?;
    let max_size = parse_opt_u64(fields.next()?)?;
    if min_size.is_some() && max_size.is_some() && min_size > max_size {
        return None;
    }
    let modified_after = parse_opt_u32(fields.next()?)?;
    let modified_before = parse_opt_u32(fields.next()?)?;
    if modified_after.is_some() && modified_before.is_some() && modified_after > modified_before {
        return None;
    }
    let max_depth = parse_opt_u32(fields.next()?)?;
    if max_depth == Some(0) {
        return None;
    }
    let scope_text = fields.next()?;
    if scope_text.bytes().any(|byte| byte < 0x20) {
        return None;
    }
    let scope = if scope_text.is_empty() {
        None
    } else {
        Some(parse_scope(scope_text)?)
    };
    let excludes_text = fields.next()?;
    let mut excludes = Vec::new();
    if !excludes_text.is_empty() {
        for item in excludes_text.split(EXCLUDE_SEP) {
            if item.is_empty() || item.bytes().any(|byte| byte < 0x20) {
                return None;
            }
            excludes.push(parse_scope(item)?);
            if excludes.len() > MAX_EXCLUDES {
                return None;
            }
        }
    }
    let query = fields.next()?;
    if query.contains('\0') {
        return None;
    }
    if query.trim().is_empty() {
        let constrained = scope.is_some()
            || !excludes.is_empty()
            || kind != EntryKind::Any
            || sort != SortBy::Name
            || min_size.is_some()
            || max_size.is_some()
            || modified_after.is_some()
            || modified_before.is_some()
            || max_depth.is_some();
        if exact || !constrained {
            return None;
        }
    }
    Some(ParsedCliV2 {
        limit,
        filter: QueryFilter {
            kind,
            under: None,
            exclude: Vec::new(),
            exact,
            no_nested,
            max_depth,
            min_size,
            max_size,
            modified_after,
            modified_before,
            sort,
            reverse,
        },
        scope,
        excludes,
        want_meta,
        query,
    })
}

fn encode_cli_request(req: &CliQuery<'_>) -> io::Result<String> {
    if req.limit == 0 || !valid_query(req.query) {
        return Err(invalid_request());
    }
    let limit = req.limit.min(CLI_MAX_LIMIT);
    let kind = match req.kind {
        EntryKind::Any => 'a',
        EntryKind::Files => 'f',
        EntryKind::Folders => 'd',
    };
    let scope = match req.scope {
        None => "",
        Some(path) => {
            let text = path.to_str().ok_or_else(invalid_request)?;
            if text.bytes().any(|byte| byte < 0x20) || parse_scope(text).is_none() {
                return Err(invalid_request());
            }
            text
        }
    };
    let encoded = format!("{CLI_PREFIX}{limit}\t{kind}\t{scope}\t{}", req.query);
    if encoded.len() > REQUEST_LIMIT {
        return Err(invalid_request());
    }
    Ok(encoded)
}

fn decode_cli_request(rest: &str) -> Option<ParsedCli<'_>> {
    if rest.contains('\0') {
        return None;
    }
    let mut fields = rest.splitn(4, '\t');
    let limit = fields.next()?.parse::<usize>().ok()?;
    if limit == 0 || limit > CLI_MAX_LIMIT {
        return None;
    }
    let kind = match fields.next()? {
        "a" => EntryKind::Any,
        "f" => EntryKind::Files,
        "d" => EntryKind::Folders,
        _ => return None,
    };
    let scope_text = fields.next()?;
    if scope_text.bytes().any(|byte| byte < 0x20) {
        return None;
    }
    let scope = if scope_text.is_empty() {
        None
    } else {
        Some(parse_scope(scope_text)?)
    };
    let query = fields.next()?;
    if !valid_query(query) {
        return None;
    }
    Some(ParsedCli {
        limit,
        kind,
        scope,
        query,
    })
}

fn parse_scope(text: &str) -> Option<(u8, Vec<&str>)> {
    let bytes = text.as_bytes();
    if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return None;
    }
    let letter = bytes[0].to_ascii_uppercase();
    let tail = &text[2..];
    if !tail.is_empty() && !tail.starts_with('\\') && !tail.starts_with('/') {
        return None;
    }
    let parts: Vec<&str> = tail
        .split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    Some((letter, parts))
}

#[derive(Default)]
pub struct LocalIndex {
    initialized: bool,
    drives: Vec<Drive>,
}

impl LocalIndex {
    pub fn new() -> Self {
        Self::default()
    }

    fn initialize(&mut self) {
        if !self.initialized {
            sync_drives(&mut self.drives, media::internal_mask(), false, None);
            self.initialized = true;
        }
    }

    pub fn query(&mut self, query: &str) -> io::Result<Vec<PathBuf>> {
        Ok(self
            .query_typed(query)?
            .into_iter()
            .map(|(path, _)| path)
            .collect())
    }

    pub fn query_typed(&mut self, query: &str) -> io::Result<Vec<(PathBuf, bool)>> {
        if !valid_query(query) {
            return Err(invalid_request());
        }
        self.initialize();
        if self.drives.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "No accessible NTFS drives",
            ));
        }
        let mut items = Vec::new();
        for drive in self.drives.iter_mut() {
            if refresh(drive).is_err() {
                continue;
            }
            let Some((catalog, index)) = drive.index() else {
                continue;
            };
            let prefix = format!("{}\\", drive.name());
            append_local_typed(
                catalog,
                &index.ranked_ids(catalog, query, LAUNCHER_LIMIT * 2),
                &prefix,
                LAUNCHER_LIMIT,
                &mut items,
            );
        }
        if items.is_empty() {
            for drive in self.drives.iter() {
                let Some((catalog, index)) = drive.index() else {
                    continue;
                };
                let prefix = format!("{}\\", drive.name());
                append_local_typed(
                    catalog,
                    &index.fuzzy_ids(catalog, query, LAUNCHER_LIMIT * 2),
                    &prefix,
                    LAUNCHER_LIMIT,
                    &mut items,
                );
            }
        }
        Ok(items)
    }

    pub fn query_with(&mut self, req: &CliQuery<'_>) -> io::Result<Vec<(PathBuf, bool)>> {
        let scope = request_scope(req)?;
        self.initialize();
        if self.drives.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "No accessible NTFS drives",
            ));
        }
        let mut items = Vec::new();
        for drive in self.drives.iter_mut() {
            if scope
                .as_ref()
                .is_some_and(|(letter, _)| *letter != drive.letter)
                || refresh(drive).is_err()
            {
                continue;
            }
            let Some((catalog, index)) = drive.index() else {
                continue;
            };
            let prefix = format!("{}\\", drive.name());
            search_catalog(
                catalog,
                index,
                req,
                scope.as_ref().map(|(_, parts)| parts.as_slice()),
                &prefix,
                &mut items,
            );
        }
        Ok(items)
    }

    pub fn content_candidates(
        &mut self,
        extensions: &[String],
        scope: Option<&Path>,
    ) -> io::Result<Vec<PathBuf>> {
        let scope = match scope {
            Some(path) => Some(
                path.to_str()
                    .and_then(parse_scope)
                    .ok_or_else(invalid_request)?,
            ),
            None => None,
        };
        self.initialize();
        if self.drives.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "No accessible NTFS drives",
            ));
        }
        let in_scope = |letter: u8| scope.as_ref().is_none_or(|(wanted, _)| *wanted == letter);
        let active = self
            .drives
            .iter()
            .filter(|drive| in_scope(drive.letter))
            .count();
        let per_drive = (CONTENT_LIMIT / active.max(1)).max(256);
        let mut paths = Vec::new();
        for drive in self.drives.iter_mut() {
            if !in_scope(drive.letter) || refresh(drive).is_err() {
                continue;
            }
            let Some((catalog, index)) = drive.index() else {
                continue;
            };
            let prefix = format!("{}\\", drive.name());
            let parts = scope.as_ref().map(|(_, parts)| parts.as_slice());
            content_paths(
                catalog, index, extensions, parts, &prefix, per_drive, &mut paths,
            );
        }
        prioritize_content_paths(&mut paths);
        Ok(paths)
    }
}

pub(crate) fn request_scope<'a>(req: &CliQuery<'a>) -> io::Result<Option<(u8, Vec<&'a str>)>> {
    match req.scope {
        None => Ok(None),
        Some(path) => path
            .to_str()
            .and_then(parse_scope)
            .map(Some)
            .ok_or_else(invalid_request),
    }
}

pub(crate) fn search_catalog(
    catalog: &Catalog,
    index: &SearchIndex,
    req: &CliQuery<'_>,
    scope: Option<&[&str]>,
    prefix: &str,
    out: &mut Vec<(PathBuf, bool)>,
) {
    let slots = catalog_slots(catalog, index, req, scope);
    append_local_typed(catalog, &slots, prefix, req.limit, out);
}

fn catalog_slots(
    catalog: &Catalog,
    index: &SearchIndex,
    req: &CliQuery<'_>,
    scope: Option<&[&str]>,
) -> Vec<crate::catalog::Slot> {
    let under = match scope {
        None => None,
        Some(parts) => match index.directory_scope(catalog, parts) {
            Scope::All => None,
            Scope::Under(id) => Some(id),
            Scope::Missing => return Vec::new(),
        },
    };
    let filter = QueryFilter {
        kind: req.kind,
        under,
        exclude: Vec::new(),
        exact: req.exact,
        no_nested: req.no_nested,
        max_depth: req.max_depth,
        min_size: req.min_size,
        max_size: req.max_size,
        modified_after: req.modified_after,
        modified_before: req.modified_before,
        sort: req.sort,
        reverse: req.reverse,
    };
    let folder_sizes = (filter.kind != EntryKind::Files && filter.needs_size())
        .then(|| catalog.folder_sizes(under, &filter.exclude));
    let slots = index.query_filtered(
        catalog,
        req.query,
        v2_candidate_budget(req.limit, filter.sort, under.is_some()),
        &filter,
        folder_sizes.as_ref(),
    );
    if slots.is_empty() && !req.query.trim().is_empty() {
        return index.fuzzy_ids_query_filtered(
            catalog,
            req.query,
            fuzzy_budget(req.limit),
            &filter,
        );
    }
    slots
}

pub(crate) fn content_paths(
    catalog: &Catalog,
    index: &SearchIndex,
    extensions: &[String],
    scope: Option<&[&str]>,
    prefix: &str,
    limit: usize,
    out: &mut Vec<PathBuf>,
) {
    let slots = content_slots(catalog, index, extensions, scope, limit);
    append_local_paths_limit(catalog, &slots, prefix, limit, out);
}

fn append_local_typed(
    catalog: &Catalog,
    slots: &[crate::catalog::Slot],
    prefix: &str,
    limit: usize,
    out: &mut Vec<(PathBuf, bool)>,
) {
    let mut returned = 0;
    let prefix_utf16: Vec<u16> = prefix.encode_utf16().collect();
    let mut path: Vec<u16> = Vec::with_capacity(260);
    for &slot in slots {
        let Some((directory, _, _)) = catalog.entry_meta(slot) else {
            continue;
        };
        let Some(components) = catalog.path_components(slot) else {
            continue;
        };
        path.clear();
        path.extend_from_slice(&prefix_utf16);
        for (position, component) in components.iter().enumerate() {
            if position > 0 {
                path.push(u16::from(b'\\'));
            }
            path.extend_from_slice(&component.name);
        }
        out.push((PathBuf::from(OsString::from_wide(&path)), directory));
        returned += 1;
        if returned == limit {
            break;
        }
    }
}

fn append_local_paths_limit(
    catalog: &Catalog,
    slots: &[crate::catalog::Slot],
    prefix: &str,
    limit: usize,
    out: &mut Vec<PathBuf>,
) {
    let mut returned = 0;
    let prefix_utf16: Vec<u16> = prefix.encode_utf16().collect();
    let mut path: Vec<u16> = Vec::with_capacity(260);
    for &slot in slots {
        let Some(components) = catalog.path_components(slot) else {
            continue;
        };
        path.clear();
        path.extend_from_slice(&prefix_utf16);
        for (position, component) in components.iter().enumerate() {
            if position > 0 {
                path.push(u16::from(b'\\'));
            }
            path.extend_from_slice(&component.name);
        }
        out.push(PathBuf::from(OsString::from_wide(&path)));
        returned += 1;
        if returned == limit {
            break;
        }
    }
}

fn decode_paths(response: &[u8]) -> io::Result<Vec<PathBuf>> {
    decode_paths_limit(response, RESULT_LIMIT * DRIVE_LIMIT)
}

fn decode_paths_limit(mut response: &[u8], max_paths: usize) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    let mut name = Vec::with_capacity(260);
    while !response.is_empty() {
        let (header, rest) = response.split_at_checked(4).ok_or_else(invalid_request)?;
        let length = u32::from_le_bytes(header.try_into().unwrap()) as usize;
        if length == 0 || length > RESPONSE_LIMIT / 2 || paths.len() == max_paths {
            return Err(invalid_request());
        }
        let (raw, rest) = rest
            .split_at_checked(length * 2)
            .ok_or_else(invalid_request)?;
        name.clear();
        name.extend(
            raw.as_chunks::<2>()
                .0
                .iter()
                .map(|&unit| u16::from_le_bytes(unit)),
        );
        if name.contains(&0) {
            return Err(invalid_request());
        }
        paths.push(PathBuf::from(OsString::from_wide(&name)));
        response = rest;
    }
    Ok(paths)
}

fn decode_cli_hits(mut response: &[u8], max_paths: usize) -> io::Result<Vec<CliHit>> {
    let mut hits = Vec::new();
    let mut name = Vec::with_capacity(260);
    while !response.is_empty() {
        let (header, rest) = response.split_at_checked(17).ok_or_else(invalid_request)?;
        let flags = header[0];
        if flags & !(HIT_FLAG_DIR | HIT_FLAG_SIZE) != 0 {
            return Err(invalid_request());
        }
        let modified = u32::from_le_bytes(header[1..5].try_into().unwrap());
        let size = u64::from_le_bytes(header[5..13].try_into().unwrap());
        let length = u32::from_le_bytes(header[13..17].try_into().unwrap()) as usize;
        if length == 0 || length > RESPONSE_LIMIT / 2 || hits.len() == max_paths {
            return Err(invalid_request());
        }
        let (raw, rest) = rest
            .split_at_checked(length * 2)
            .ok_or_else(invalid_request)?;
        name.clear();
        name.extend(
            raw.as_chunks::<2>()
                .0
                .iter()
                .map(|&unit| u16::from_le_bytes(unit)),
        );
        if name.contains(&0) {
            return Err(invalid_request());
        }
        hits.push(CliHit {
            path: PathBuf::from(OsString::from_wide(&name)),
            folder: flags & HIT_FLAG_DIR != 0,
            size: (flags & HIT_FLAG_SIZE != 0).then_some(size),
            modified: (modified != 0).then_some(modified),
        });
        response = rest;
    }
    Ok(hits)
}

fn valid_request(query: &str) -> bool {
    if query.len() > REQUEST_LIMIT {
        return false;
    }
    if let Some(rest) = query.strip_prefix(CLI_V2_PREFIX) {
        return decode_cli_v2_request(rest).is_some();
    }
    if let Some(rest) = query.strip_prefix(CLI_PREFIX) {
        return decode_cli_request(rest).is_some();
    }
    if let Some(rest) = query.strip_prefix(CONTENT_PREFIX) {
        return decode_content_request(rest).is_some();
    }
    valid_query(query)
}

fn valid_query(query: &str) -> bool {
    query.len() <= REQUEST_LIMIT && !query.contains('\0') && !query.trim().is_empty()
}

fn invalid_request() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Thông điệp tìm kiếm không hợp lệ",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_truncated_path_instead_of_returning_a_partial_response() {
        let mut reply = Vec::new();
        reply.extend_from_slice(&4u32.to_le_bytes());
        reply.extend_from_slice(&65u16.to_le_bytes());
        assert_eq!(
            decode_paths(&reply).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn content_scope_applies_before_the_candidate_limit() {
        let mut catalog = Catalog::new(1, 0);
        let mut add = |id, parent, directory, name: &str, modified| {
            catalog.insert(crate::catalog::Record {
                id,
                parent,
                reason: 0,
                directory,
                name: name.encode_utf16().collect(),
                size: 100,
                modified,
            });
        };
        add(20, 5, true, "Docs", 1);
        add(21, 5, true, "Other", 1);
        add(22, 20, true, "2025", 1);
        add(30, 22, false, "budget.txt", 1_000);
        for i in 0..40u64 {
            add(100 + i, 21, false, &format!("note_{i}.txt"), 5_000);
        }
        let index = catalog.search_index();
        let find = |scope: Option<&[&str]>| {
            let mut paths = Vec::new();
            content_paths(&catalog, &index, &[], scope, "D:\\", 8, &mut paths);
            paths
        };
        let budget = PathBuf::from(r"D:\Docs\2025\budget.txt");
        assert!(!find(None).contains(&budget));
        assert_eq!(find(Some(&["docs"])), [budget]);
        assert!(find(Some(&["Missing"])).is_empty());
        assert!(!find(Some(&[])).is_empty());
    }

    #[test]
    fn content_requests_carry_an_optional_scope() {
        let extensions = ["TXT".to_owned(), "docx".to_owned()];
        let scoped = encode_content_request(&extensions, Some(Path::new(r"d:\My Docs"))).unwrap();
        let (kinds, scope) =
            decode_content_request(scoped.strip_prefix(CONTENT_PREFIX).unwrap()).unwrap();
        assert_eq!(kinds, ["txt", "docx"]);
        assert_eq!(scope, Some((b'D', vec!["My Docs"])));
        let plain = encode_content_request(&extensions, None).unwrap();
        assert_eq!(plain, "\x01content\tTXT,docx");
        let (_, scope) =
            decode_content_request(plain.strip_prefix(CONTENT_PREFIX).unwrap()).unwrap();
        assert_eq!(scope, None);
        assert!(encode_content_request(&[], Some(Path::new(r"docs\2025"))).is_err());
    }

    #[test]
    fn decodes_empty_reply_as_no_visible_paths() {
        assert!(decode_paths(&[]).unwrap().is_empty());
    }

    #[test]
    fn encodes_and_decodes_cli_requests_with_scope_kind_and_limit() {
        let scope = PathBuf::from(r"D:\Projects\gonavo");
        let base = |query, limit, kind, scope| CliQuery {
            query,
            limit,
            kind,
            scope,
            exclude: &[],
            exact: false,
            no_nested: false,
            max_depth: None,
            min_size: None,
            max_size: None,
            modified_after: None,
            modified_before: None,
            sort: SortBy::Name,
            reverse: false,
            want_meta: false,
        };
        let encoded =
            encode_cli_request(&base("main.rs", 500, EntryKind::Files, Some(&scope))).unwrap();
        assert!(valid_request(&encoded));
        let rest = encoded.strip_prefix(CLI_PREFIX).unwrap();
        let decoded = decode_cli_request(rest).unwrap();
        assert_eq!(decoded.limit, 500);
        assert_eq!(decoded.kind, EntryKind::Files);
        assert_eq!(decoded.scope, Some((b'D', vec!["Projects", "gonavo"])));
        assert_eq!(decoded.query, "main.rs");

        let root_scope = PathBuf::from(r"c:\");
        let encoded_root = encode_cli_request(&base(
            "foo\tbar",
            5000,
            EntryKind::Folders,
            Some(&root_scope),
        ))
        .unwrap();
        let decoded_root =
            decode_cli_request(encoded_root.strip_prefix(CLI_PREFIX).unwrap()).unwrap();
        assert_eq!(decoded_root.limit, CLI_MAX_LIMIT);
        assert_eq!(decoded_root.kind, EntryKind::Folders);
        assert_eq!(decoded_root.scope, Some((b'C', Vec::new())));
        assert_eq!(decoded_root.query, "foo\tbar");

        let encoded_all = encode_cli_request(&base(".mp4", 1000, EntryKind::Any, None)).unwrap();
        let decoded_all =
            decode_cli_request(encoded_all.strip_prefix(CLI_PREFIX).unwrap()).unwrap();
        assert_eq!(decoded_all.scope, None);
        assert_eq!(decoded_all.query, ".mp4");
    }

    #[test]
    fn encodes_and_decodes_cli_v2_requests_and_hits() {
        let scope = PathBuf::from(r"D:\");
        let excludes = vec![
            PathBuf::from(r"D:\Games\Genshin Impact"),
            PathBuf::from(r"D:\Backup"),
        ];
        let req = CliQuery {
            query: "",
            limit: 50,
            kind: EntryKind::Files,
            scope: Some(&scope),
            exclude: &excludes,
            exact: false,
            no_nested: true,
            max_depth: Some(2),
            min_size: Some(100 * 1024 * 1024),
            max_size: Some(10 * 1024 * 1024 * 1024),
            modified_after: Some(1_700_000_000),
            modified_before: Some(1_800_000_000),
            sort: SortBy::Size,
            reverse: true,
            want_meta: true,
        };
        assert!(!req.is_v1_compatible());
        let encoded = encode_cli_v2_request(&req).unwrap();
        assert!(valid_request(&encoded));
        let decoded = decode_cli_v2_request(encoded.strip_prefix(CLI_V2_PREFIX).unwrap()).unwrap();
        assert_eq!(decoded.limit, 50);
        assert_eq!(decoded.filter.kind, EntryKind::Files);
        assert!(!decoded.filter.exact);
        assert!(decoded.filter.no_nested);
        assert!(decoded.filter.reverse);
        assert_eq!(decoded.filter.max_depth, Some(2));
        assert_eq!(decoded.filter.min_size, Some(100 * 1024 * 1024));
        assert_eq!(decoded.filter.max_size, Some(10 * 1024 * 1024 * 1024));
        assert_eq!(decoded.filter.modified_after, Some(1_700_000_000));
        assert_eq!(decoded.filter.modified_before, Some(1_800_000_000));
        assert_eq!(decoded.filter.sort, SortBy::Size);
        assert!(decoded.want_meta);
        assert_eq!(decoded.scope, Some((b'D', Vec::new())));
        assert_eq!(
            decoded.excludes,
            vec![
                (b'D', vec!["Games", "Genshin Impact"]),
                (b'D', vec!["Backup"]),
            ]
        );
        assert_eq!(decoded.query, "");

        assert!(!valid_request("\0query2\t20\ta\t\tn\t\t\t\t\t\t\t\t"));
        assert!(!valid_request("\0query2\t20\ta\te\tn\t\t\t\t\t\tD:\\\t\t"));
        assert!(!valid_request(
            "\0query2\t20\ta\t\tn\t200\t100\t\t\t\tD:\\\t\t"
        ));
        assert!(!valid_request(
            "\0query2\t20\ta\t\tn\t\t\t\t\t0\tD:\\\t\tfoo"
        ));

        let mut frame = Vec::new();
        let p1: Vec<u16> = r"D:\Games\big.iso".encode_utf16().collect();
        frame.push(HIT_FLAG_SIZE);
        frame.extend_from_slice(&1_796_688_000u32.to_le_bytes());
        frame.extend_from_slice(&8_589_934_592u64.to_le_bytes());
        frame.extend_from_slice(&(p1.len() as u32).to_le_bytes());
        for u in p1 {
            frame.extend_from_slice(&u.to_le_bytes());
        }
        let p2: Vec<u16> = r"D:\Projects\gonavo\target".encode_utf16().collect();
        frame.push(HIT_FLAG_DIR | HIT_FLAG_SIZE);
        frame.extend_from_slice(&0u32.to_le_bytes());
        frame.extend_from_slice(&19_756_849_561u64.to_le_bytes());
        frame.extend_from_slice(&(p2.len() as u32).to_le_bytes());
        for u in p2 {
            frame.extend_from_slice(&u.to_le_bytes());
        }
        let hits = decode_cli_hits(&frame, 100).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].path, PathBuf::from(r"D:\Games\big.iso"));
        assert!(!hits[0].folder);
        assert_eq!(hits[0].size, Some(8_589_934_592));
        assert_eq!(hits[0].modified, Some(1_796_688_000));
        assert_eq!(hits[1].path, PathBuf::from(r"D:\Projects\gonavo\target"));
        assert!(hits[1].folder);
        assert_eq!(hits[1].size, Some(19_756_849_561));
        assert_eq!(hits[1].modified, None);
    }

    #[test]
    fn rejects_invalid_cli_requests_and_allows_more_than_520_decoded_paths() {
        assert!(!valid_request("\0query\t0\ta\t\tfoo"));
        assert!(!valid_request("\0query\t10\tx\t\tfoo"));
        assert!(!valid_request("\0query\t10\ta\trelative\\dir\tfoo"));
        assert!(!valid_request("\0query\t10\ta\t\t   "));
        assert!(!valid_request("\0query\t10\ta\t\tfoo\0bar"));

        let mut reply = Vec::new();
        for index in 0..700usize {
            let path: Vec<u16> = format!("D:\\v\\f{index:04}.mp4").encode_utf16().collect();
            reply.extend_from_slice(&(path.len() as u32).to_le_bytes());
            for unit in path {
                reply.extend_from_slice(&unit.to_le_bytes());
            }
        }
        let decoded = decode_paths_limit(&reply, CLI_MAX_LIMIT * DRIVE_LIMIT).unwrap();
        assert_eq!(decoded.len(), 700);
        assert_eq!(decoded[699], PathBuf::from(r"D:\v\f0699.mp4"));
    }

    #[test]
    fn cli_slots_applies_scope_kind_high_limit_and_fuzzy_fallback() {
        let mut catalog = Catalog::new(1, 0);
        let rec = |id, parent, directory, name: &str| crate::catalog::Record {
            id,
            parent,
            reason: 0,
            directory,
            name: name.encode_utf16().collect(),
            size: 0,
            modified: 0,
        };
        catalog.insert(rec(20, 5, true, "Projects"));
        catalog.insert(rec(21, 20, true, "gonavo"));
        catalog.insert(rec(22, 21, true, "src"));
        catalog.insert(rec(23, 22, false, "launcher_window.rs"));
        catalog.insert(rec(24, 20, true, "other"));
        for i in 0..35u64 {
            catalog.insert(rec(100 + i, 24, false, &format!("clip_{i:02}.mp4")));
        }
        let index = catalog.search_index();

        let all_mp4 = decode_cli_request("100\tf\t\t.mp4").unwrap();
        assert_eq!(cli_slots(&index, &catalog, &all_mp4, false).len(), 35);

        let scoped_fuzzy = decode_cli_request("10\tf\tD:\\Projects\\gonavo\tlwin").unwrap();
        assert!(cli_slots(&index, &catalog, &scoped_fuzzy, false).is_empty());
        let fuzzy_paths: Vec<PathBuf> = cli_slots(&index, &catalog, &scoped_fuzzy, true)
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(
            fuzzy_paths,
            [PathBuf::from(r"D:\Projects\gonavo\src\launcher_window.rs")]
        );

        let missing_scope = decode_cli_request("10\ta\tD:\\Nope\tlwin").unwrap();
        assert!(cli_slots(&index, &catalog, &missing_scope, true).is_empty());
    }
}

use crate::catalog::{Query, fold, name_stem, path_noise};
use crate::fuzzy;
use crate::usage::{Learned, Usage};
use std::collections::HashSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::Arc;
use std::time::SystemTime;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CLSIDFromString, COINIT_APARTMENTTHREADED, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_Recent, IEnumShellItems, IShellItem, IShellLinkW,
    KF_FLAG_DEFAULT, SHGetKnownFolderItem, SHGetKnownFolderPath, SIGDN, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, ShellLink,
};
use windows::core::{Interface, PCWSTR};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, VK_SPACE};
use windows_sys::Win32::UI::Shell::{ILGetSize, SHGetIDListFromObject};

pub const MAX_RESULTS: usize = 30;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Application,
    File,
    Directory,
    Action,
    Web,
    Bookmark,
    Calc,
    Dict,
}

impl Kind {
    pub fn is_link(self) -> bool {
        matches!(self, Self::Web | Self::Bookmark)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub detail: String,
    pub kind: Kind,
    pub target: OsString,
    pub shell_item: Option<Arc<[u8]>>,
    pub keywords: &'static str,
}

pub struct Hotkey {
    pub modifiers: u32,
    pub key: u32,
    pub label: String,
}

impl Hotkey {
    pub fn parse(text: &str) -> Option<Self> {
        let segments: Vec<_> = text.split('+').map(str::trim).collect();
        let (key, modifiers) = segments.split_last()?;
        let key = match key.to_ascii_uppercase().as_str() {
            "SPACE" => u32::from(VK_SPACE),
            ascii if ascii.len() == 1 && ascii.as_bytes()[0].is_ascii_alphanumeric() => {
                u32::from(ascii.as_bytes()[0])
            }
            _ => return None,
        };
        let mut flags = 0;
        for modifier in modifiers {
            let flag = match modifier.to_ascii_lowercase().as_str() {
                "ctrl" => MOD_CONTROL,
                "alt" => MOD_ALT,
                "shift" => MOD_SHIFT,
                _ => return None,
            };
            if flags & flag != 0 {
                return None;
            }
            flags |= flag;
        }
        if flags & (MOD_CONTROL | MOD_ALT) == 0 {
            return None;
        }
        let mut names = Vec::new();
        for (flag, name) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
        ] {
            if flags & flag != 0 {
                names.push(name.to_owned());
            }
        }
        if key == u32::from(VK_SPACE) {
            names.push("Space".to_owned());
        } else {
            names.push(char::from_u32(key)?.to_string());
        }
        Some(Self {
            modifiers: flags,
            key,
            label: names.join("+"),
        })
    }
}

pub fn applications() -> Vec<Candidate> {
    let mut items = shell_applications().unwrap_or_default();
    let mut seen: HashSet<_> = items.iter().map(|item| fold(&item.name)).collect();
    for environment in ["APPDATA", "ProgramData"] {
        if let Some(root) = env::var_os(environment) {
            collect_shortcuts(
                &PathBuf::from(root).join("Microsoft/Windows/Start Menu/Programs"),
                &mut items,
                &mut seen,
            );
        }
    }
    items
}

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn shell_applications() -> windows::core::Result<Vec<Candidate>> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let _apartment = Apartment;
    let folder: IShellItem =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)? };
    let enumerator: IEnumShellItems =
        unsafe { folder.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)? };
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    loop {
        let mut next = [None];
        unsafe { enumerator.Next(&mut next, None)? };
        let Some(item) = next[0].take() else { break };
        if let (Some(name), Some(target), Some(pidl)) = (
            display_name(&item, SIGDN_NORMALDISPLAY),
            display_name(&item, SIGDN_PARENTRELATIVEPARSING),
            item_id(&item),
        ) && !name.trim().is_empty()
            && seen.insert(fold(&name))
        {
            items.push(Candidate {
                name,
                detail: String::new(),
                kind: Kind::Application,
                target: OsString::from(target),
                shell_item: Some(pidl),
                keywords: "",
            });
        }
    }
    Ok(items)
}

fn display_name(item: &IShellItem, format: SIGDN) -> Option<String> {
    let name = unsafe { item.GetDisplayName(format).ok()? };
    if name.is_null() {
        return None;
    }
    let string = unsafe { name.to_string().ok() };
    unsafe { CoTaskMemFree(Some(name.0.cast())) };
    string
}

fn item_id(item: &IShellItem) -> Option<Arc<[u8]>> {
    let mut pidl = null_mut();
    if unsafe { SHGetIDListFromObject(item.as_raw(), &mut pidl) } < 0 || pidl.is_null() {
        return None;
    }
    let size = unsafe { ILGetSize(pidl) } as usize;
    let result =
        (size > 2).then(|| unsafe { Arc::from(std::slice::from_raw_parts(pidl.cast(), size)) });
    unsafe { CoTaskMemFree(Some(pidl.cast())) };
    result
}

fn collect_shortcuts(root: &Path, items: &mut Vec<Candidate>, seen: &mut HashSet<String>) {
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file()
                && path
                    .extension()
                    .and_then(|part| part.to_str())
                    .is_some_and(|part| {
                        part.eq_ignore_ascii_case("lnk") || part.eq_ignore_ascii_case("appref-ms")
                    })
                && let Some(name) = path.file_stem().and_then(|stem| stem.to_str())
                && seen.insert(fold(name))
            {
                items.push(Candidate {
                    name: name.to_owned(),
                    detail: String::new(),
                    kind: Kind::Application,
                    target: path.into_os_string(),
                    shell_item: None,
                    keywords: "",
                });
            }
        }
    }
}

pub fn recent(limit: usize) -> Vec<Candidate> {
    if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() {
        return Vec::new();
    }
    let _apartment = Apartment;
    let Ok(folder) = (unsafe { SHGetKnownFolderPath(&FOLDERID_Recent, KF_FLAG_DEFAULT, None) })
    else {
        return Vec::new();
    };
    let root = unsafe { folder.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(folder.0.cast())) };
    let Some(root) = root else {
        return Vec::new();
    };
    let mut links: Vec<(SystemTime, PathBuf)> = fs::read_dir(&root)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    Path::new(&entry.file_name())
                        .extension()
                        .is_some_and(|part| part.eq_ignore_ascii_case("lnk"))
                })
                .map(|entry| {
                    let modified = entry
                        .metadata()
                        .and_then(|metadata| metadata.modified())
                        .unwrap_or(SystemTime::UNIX_EPOCH);
                    (modified, entry.path())
                })
                .collect()
        })
        .unwrap_or_default();
    links.sort_by_key(|link| std::cmp::Reverse(link.0));
    let Ok(link) =
        (unsafe { CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) })
    else {
        return Vec::new();
    };
    let Ok(file) = link.cast::<IPersistFile>() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for (_, path) in links {
        if items.len() >= limit {
            break;
        }
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        if unsafe { file.Load(PCWSTR(name.as_ptr()), STGM_READ) }.is_err() {
            continue;
        }
        let mut target = [0u16; 1024];
        if unsafe { link.GetPath(&mut target, null_mut(), 0) }.is_err() || target[0] == 0 {
            continue;
        }
        let end = target
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(target.len());
        let target = PathBuf::from(String::from_utf16_lossy(&target[..end]));
        if target.as_os_str().to_string_lossy().starts_with(r"\\")
            || !seen.insert(fold(&target.to_string_lossy()))
            || fs::symlink_metadata(&target).is_err()
        {
            continue;
        }
        if let Some(item) = from_path(target) {
            items.push(item);
        }
    }
    items
}

pub fn from_path(path: PathBuf) -> Option<Candidate> {
    path.file_name()?;
    let directory = path.is_dir();
    from_path_kind(path, directory)
}

pub fn from_path_kind(path: PathBuf, directory: bool) -> Option<Candidate> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let kind = if directory {
        Kind::Directory
    } else {
        Kind::File
    };
    let detail = path.parent()?.display().to_string();
    Some(Candidate {
        name,
        detail,
        kind,
        target: path.into_os_string(),
        shell_item: None,
        keywords: "",
    })
}

fn resolve_shortcut_target(path: &Path) -> Option<PathBuf> {
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let _apartment = initialized.then_some(Apartment);
    let link: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()? };
    let file: IPersistFile = link.cast().ok()?;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe { file.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()? };
    let mut target = [0u16; 1024];
    unsafe { link.GetPath(&mut target, null_mut(), 0).ok()? };
    if target[0] == 0 {
        return None;
    }
    let end = target
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(target.len());
    let resolved = PathBuf::from(String::from_utf16_lossy(&target[..end]));
    (resolved.is_absolute() && fs::symlink_metadata(&resolved).is_ok()).then_some(resolved)
}

fn resolve_known_folder_path(raw: &str) -> Option<PathBuf> {
    if !raw.starts_with('{') {
        return None;
    }
    let close = raw.find('}')?;
    let guid_text: Vec<u16> = raw[..=close].encode_utf16().chain([0]).collect();
    let guid = unsafe { CLSIDFromString(PCWSTR(guid_text.as_ptr())).ok()? };
    let base_raw = unsafe { SHGetKnownFolderPath(&guid, KF_FLAG_DEFAULT, None).ok()? };
    let base = unsafe { base_raw.to_string().ok() };
    unsafe { CoTaskMemFree(Some(base_raw.0.cast())) };
    let mut resolved = PathBuf::from(base?);
    let rest = raw[close + 1..].trim_start_matches(['\\', '/']);
    if !rest.is_empty() {
        resolved.push(rest);
    }
    fs::symlink_metadata(&resolved).is_ok().then_some(resolved)
}

fn find_start_menu_shortcut(name: &str) -> Option<PathBuf> {
    let wanted = fold(name);
    if wanted.is_empty() {
        return None;
    }
    for environment in ["APPDATA", "ProgramData"] {
        let Some(root) = env::var_os(environment) else {
            continue;
        };
        let mut pending = vec![PathBuf::from(root).join("Microsoft/Windows/Start Menu/Programs")];
        while let Some(directory) = pending.pop() {
            let Ok(entries) = fs::read_dir(directory) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if file_type.is_dir() {
                    pending.push(path);
                } else if file_type.is_file()
                    && path
                        .extension()
                        .and_then(|part| part.to_str())
                        .is_some_and(|part| part.eq_ignore_ascii_case("lnk"))
                    && path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .is_some_and(|stem| fold(stem) == wanted)
                {
                    return Some(path);
                }
            }
        }
    }
    None
}

pub fn file_location(item: &Candidate) -> Option<PathBuf> {
    match item.kind {
        Kind::File | Kind::Directory => {
            let path = PathBuf::from(&item.target);
            fs::symlink_metadata(&path).is_ok().then_some(path)
        }
        Kind::Application => {
            let direct = PathBuf::from(&item.target);
            if direct.is_absolute() && fs::symlink_metadata(&direct).is_ok() {
                if direct
                    .extension()
                    .and_then(|part| part.to_str())
                    .is_some_and(|part| part.eq_ignore_ascii_case("lnk"))
                {
                    return resolve_shortcut_target(&direct).or(Some(direct));
                }
                return Some(direct);
            }
            let raw = item.target.to_string_lossy();
            if let Some(known) = resolve_known_folder_path(&raw) {
                return Some(known);
            }
            if let Some(shortcut) = find_start_menu_shortcut(&item.name) {
                return resolve_shortcut_target(&shortcut).or(Some(shortcut));
            }
            None
        }
        Kind::Action | Kind::Web | Kind::Bookmark | Kind::Calc | Kind::Dict => None,
    }
}

fn initials(folded: &str) -> String {
    let mut out = String::new();
    let mut prev_alnum = false;
    for ch in folded.chars() {
        let alnum = ch.is_alphanumeric();
        if alnum && !prev_alnum {
            out.push(ch);
        }
        prev_alnum = alnum;
    }
    out
}

fn word_starts_with(folded: &str, needle: &str) -> bool {
    let mut prev_alnum = false;
    for (offset, ch) in folded.char_indices() {
        let alnum = ch.is_alphanumeric();
        if alnum && !prev_alnum && folded[offset..].starts_with(needle) {
            return true;
        }
        prev_alnum = alnum;
    }
    false
}

fn compact_alnum(folded: &str) -> String {
    folded.chars().filter(|ch| ch.is_alphanumeric()).collect()
}

fn compact_alnum_eq(folded: &str, target: &str) -> bool {
    if folded.bytes().all(|b| b.is_ascii_alphanumeric()) {
        folded == target
    } else {
        folded
            .chars()
            .filter(|ch| ch.is_alphanumeric())
            .eq(target.chars())
    }
}

fn folded_keyword_exact_or_prefix(folded_keywords: &str, needle: &str) -> bool {
    if folded_keywords.is_empty() || needle.len() < 2 {
        return false;
    }
    folded_keywords
        .split_whitespace()
        .any(|word| word == needle || (needle.len() >= 3 && word.starts_with(needle)))
}

fn is_user_home_folder(name: &str) -> bool {
    name.eq_ignore_ascii_case("desktop")
        || name.eq_ignore_ascii_case("documents")
        || name.eq_ignore_ascii_case("downloads")
        || name.eq_ignore_ascii_case("pictures")
        || name.eq_ignore_ascii_case("videos")
        || name.eq_ignore_ascii_case("music")
        || name.eq_ignore_ascii_case("onedrive")
}

fn effective_path_depth(path: &Path) -> u16 {
    let mut depth = 0u16;
    let mut normal_index = 0usize;
    let mut in_users = false;
    let mut user_home_discount = false;
    for component in path.components() {
        if let std::path::Component::Normal(part) = component {
            depth = depth.saturating_add(1);
            match normal_index {
                0 => in_users = part.eq_ignore_ascii_case("users"),
                2 if in_users => {
                    if let Some(text) = part.to_str() {
                        user_home_discount = is_user_home_folder(text);
                    }
                }
                _ => {}
            }
            normal_index += 1;
        }
    }
    if user_home_discount {
        depth.saturating_sub(2)
    } else {
        depth
    }
}

struct RankedItem<'a> {
    learned_tier: u8,
    boost: u32,
    primary_bucket: u8,
    noise: u8,
    quality: u8,
    app_usage: u32,
    fuzzy_rank: i32,
    not_app: bool,
    name: String,
    depth: u16,
    order: usize,
    exact_full: bool,
    item: &'a Candidate,
}

pub fn ranked<'a>(query: &str, items: impl IntoIterator<Item = &'a Candidate>) -> Vec<Candidate> {
    ranked_with(query, items, &Learned::default(), &Usage::default())
}

pub fn ranked_with<'a>(
    query: &str,
    items: impl IntoIterator<Item = &'a Candidate>,
    learned: &Learned,
    usage: &Usage,
) -> Vec<Candidate> {
    let parsed = Query::parse(query.trim());
    let normalized = parsed.text.trim().to_owned();
    if normalized.is_empty() && parsed.extensions.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = normalized.split_whitespace().collect();
    let tokens: Vec<&[u8]> = words.iter().map(|word| word.as_bytes()).collect();
    let is_single_word = !normalized.is_empty() && !normalized.contains(char::is_whitespace);
    let allow_fuzzy = is_single_word && tokens.len() == 1 && tokens[0].len() >= 2;
    let normalized_alnum = compact_alnum(&normalized);
    let learned_query = learned.prepare(query);
    let mut matches: Vec<RankedItem<'a>> = items
        .into_iter()
        .enumerate()
        .filter_map(|(order, item)| {
            let name = fold(&item.name);
            if !parsed.extensions.is_empty()
                && (item.kind == Kind::Application || !parsed.accepts(name.as_bytes()))
            {
                return None;
            }
            let can_initials = matches!(item.kind, Kind::Application | Kind::Action)
                && is_single_word
                && normalized.len() >= 2;
            let mut initials_cache: Option<String> = None;
            let mut keywords_cache: Option<String> = None;
            let mut cached_boost: Option<u32> = None;
            let (quality, fuzzy_rank) = if normalized.is_empty() {
                (1u8, 0i32)
            } else if name == normalized
                || (item.kind == Kind::Action
                    && !normalized_alnum.is_empty()
                    && compact_alnum_eq(&name, &normalized_alnum))
                || (item.kind == Kind::File && name_stem(&name) == normalized)
            {
                (0, 0)
            } else if name.starts_with(&normalized)
                || (can_initials
                    && initials_cache
                        .get_or_insert_with(|| initials(&name))
                        .as_str()
                        == normalized)
                || (item.kind == Kind::Action
                    && !item.keywords.is_empty()
                    && normalized.len() >= 2
                    && folded_keyword_exact_or_prefix(
                        keywords_cache.get_or_insert_with(|| fold(item.keywords)),
                        &normalized,
                    ))
            {
                (1, 0)
            } else if (can_initials
                && initials_cache
                    .get_or_insert_with(|| initials(&name))
                    .starts_with(&normalized))
                || (matches!(item.kind, Kind::Application | Kind::Action)
                    && word_starts_with(&name, &normalized))
                || (can_initials
                    && initials_cache
                        .get_or_insert_with(|| initials(&name))
                        .contains(&normalized))
            {
                (2, 0)
            } else if name.contains(&normalized) {
                (3, 0)
            } else if words.len() > 1 && words.iter().all(|word| name.contains(word)) {
                (4, 0)
            } else if (item.kind == Kind::Bookmark && {
                let extra = fold(&item.detail);
                words
                    .iter()
                    .all(|word| extra.contains(word) || name.contains(word))
            }) || (!item.keywords.is_empty() && {
                let extra = keywords_cache.get_or_insert_with(|| fold(item.keywords));
                words
                    .iter()
                    .all(|word| extra.contains(word) || name.contains(word))
            }) {
                (5, 0)
            } else if allow_fuzzy && let Some(score) = fuzzy::score_tokens(&tokens, name.as_bytes())
            {
                (6, -score)
            } else if allow_fuzzy
                && !item.keywords.is_empty()
                && let Some(score) = fuzzy::score_tokens(
                    &tokens,
                    keywords_cache
                        .get_or_insert_with(|| fold(item.keywords))
                        .as_bytes(),
                )
            {
                (7, -score)
            } else {
                let boost = learned_query.boost(&item.target);
                if boost >= 100 {
                    cached_boost = Some(boost);
                    (8, 0)
                } else {
                    return None;
                }
            };
            let boost = cached_boost.unwrap_or_else(|| learned_query.boost(&item.target));
            let app_usage = if item.kind == Kind::Application {
                usage.score(item)
            } else {
                0
            };
            let (noise, depth) = match item.kind {
                Kind::Application
                | Kind::Action
                | Kind::Web
                | Kind::Bookmark
                | Kind::Calc
                | Kind::Dict => (0, 0),
                Kind::File | Kind::Directory => {
                    let path = Path::new(&item.target);
                    (path_noise(path), effective_path_depth(path))
                }
            };
            let learned_tier = if boost >= 100 {
                0u8
            } else if boost > 0 {
                1
            } else {
                2
            };
            let primary_bucket = if item.kind == Kind::Application && quality <= 2 {
                0u8
            } else if item.kind == Kind::Action && quality <= 1 {
                1
            } else {
                2
            };
            let exact_full = !normalized.is_empty() && name == normalized;
            Some(RankedItem {
                learned_tier,
                boost,
                primary_bucket,
                noise,
                quality,
                app_usage,
                fuzzy_rank,
                not_app: item.kind != Kind::Application,
                name,
                depth,
                order,
                exact_full,
                item,
            })
        })
        .collect();
    matches.sort_by(|a, b| {
        (
            a.learned_tier,
            std::cmp::Reverse(a.boost),
            a.primary_bucket,
            a.noise,
            a.quality,
            std::cmp::Reverse(a.app_usage),
            a.fuzzy_rank,
            a.not_app,
            a.name.len(),
            a.name.as_str(),
            a.depth,
            a.order,
        )
            .cmp(&(
                b.learned_tier,
                std::cmp::Reverse(b.boost),
                b.primary_bucket,
                b.noise,
                b.quality,
                std::cmp::Reverse(b.app_usage),
                b.fuzzy_rank,
                b.not_app,
                b.name.len(),
                b.name.as_str(),
                b.depth,
                b.order,
            ))
    });
    let has_clean = matches
        .iter()
        .any(|entry| entry.learned_tier < 2 || entry.noise < 2);
    let strong_non_fuzzy = matches
        .iter()
        .filter(|entry| entry.learned_tier < 2 || (entry.noise < 2 && entry.quality <= 4))
        .count();
    let drop_weak_fuzzy = strong_non_fuzzy >= 2;
    let mut seen = HashSet::new();
    let mut name_counts: std::collections::HashMap<(Kind, String), usize> =
        std::collections::HashMap::new();
    let mut primary = Vec::with_capacity(MAX_RESULTS);
    let mut overflow = Vec::new();
    for entry in matches {
        if has_clean && entry.learned_tier == 2 && entry.noise >= 2 {
            continue;
        }
        if drop_weak_fuzzy && entry.learned_tier == 2 && entry.quality >= 6 {
            continue;
        }
        if !seen.insert(&entry.item.target) {
            continue;
        }
        if matches!(entry.item.kind, Kind::File | Kind::Directory) {
            let cap = if entry.learned_tier < 2 {
                MAX_RESULTS
            } else if entry.exact_full {
                10
            } else if entry.quality <= 1 {
                5
            } else {
                2
            };
            let count = name_counts
                .entry((entry.item.kind, entry.name))
                .or_insert(0);
            *count += 1;
            if *count > cap {
                overflow.push(entry.item);
                continue;
            }
        }
        primary.push(entry.item);
        if primary.len() == MAX_RESULTS {
            break;
        }
    }
    if primary.len() < MAX_RESULTS {
        let remaining = MAX_RESULTS - primary.len();
        primary.extend(overflow.into_iter().take(remaining));
    }
    primary.into_iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, kind: Kind, target: &str) -> Candidate {
        Candidate {
            name: name.to_owned(),
            detail: String::new(),
            kind,
            target: OsString::from(target),
            shell_item: None,
            keywords: "",
        }
    }

    #[test]
    fn bookmarks_match_their_title_or_their_address() {
        let mut messenger = item(
            "(3) Tin nhắn",
            Kind::Bookmark,
            "https://www.facebook.com/messages",
        );
        messenger.detail = "facebook.com/messages".to_owned();
        let mut portal = item(
            "Cổng sinh viên",
            Kind::Bookmark,
            "https://portal.example.edu.vn",
        );
        portal.detail = "portal.example.edu.vn".to_owned();
        let note = item(
            "facebook ideas.txt",
            Kind::File,
            r"C:\notes\facebook ideas.txt",
        );
        let names = |query: &str| -> Vec<String> {
            ranked(query, [&messenger, &portal, &note])
                .into_iter()
                .map(|item| item.name)
                .collect()
        };
        assert_eq!(names("cong sinh"), ["Cổng sinh viên"]);
        assert_eq!(names("portal"), ["Cổng sinh viên"]);
        assert_eq!(names("facebook"), ["facebook ideas.txt", "(3) Tin nhắn"]);
        assert!(Kind::Bookmark.is_link() && Kind::Web.is_link() && !Kind::File.is_link());
    }

    #[test]
    fn extension_queries_keep_matching_files_and_drop_applications() {
        let app = item("Báo cáo", Kind::Application, "app");
        let pdf = item("Báo cáo tuần.pdf", Kind::File, "pdf");
        let docx = item("Báo cáo tuần.docx", Kind::File, "docx");
        let targets = |query: &str| -> Vec<OsString> {
            ranked(query, [&app, &pdf, &docx])
                .into_iter()
                .map(|item| item.target)
                .collect()
        };
        assert_eq!(targets("báo cáo .pdf"), [OsString::from("pdf")]);
        assert_eq!(targets(".pdf"), [OsString::from("pdf")]);
        assert_eq!(targets("tuần .pdf .docx").len(), 2);
    }

    #[test]
    fn exact_name_wins_and_application_wins_equal_match() {
        let shortcut = item("Đồ án", Kind::Application, "shortcut");
        let folder = item("Đồ án", Kind::Directory, "folder");
        let prefix = item("Đồ án tốt nghiệp", Kind::Directory, "prefix");
        let matches = ranked("DO AN", [&prefix, &folder, &shortcut]);
        let targets: Vec<_> = matches
            .iter()
            .map(|item| item.target.to_string_lossy())
            .collect();
        assert_eq!(targets, ["shortcut", "folder", "prefix"]);
    }

    #[test]
    fn parses_hotkey_and_rejects_ambiguous_or_unmodified_keys() {
        assert_eq!(
            Hotkey::parse("alt+ ctrl +space").unwrap().label,
            "Ctrl+Alt+Space"
        );
        assert!(Hotkey::parse("Ctrl+Ctrl+X").is_none());
        assert!(Hotkey::parse("Shift+X").is_none());
        assert!(Hotkey::parse("Win+F12").is_none());
    }

    #[test]
    fn fuzzy_matches_abbreviations_and_prioritizes_learned_choices() {
        let vscode = item("Visual Studio Code", Kind::Application, "vscode");
        let random = item("Archive System Cache", Kind::File, "cache");
        let matches = ranked("vsc", [&random, &vscode]);
        assert_eq!(matches[0].target, OsString::from("vscode"));

        let report_a = item("Báo cáo A.pdf", Kind::File, r"D:\a.pdf");
        let report_b = item("Báo cáo cuối kỳ.pdf", Kind::File, r"D:\b.pdf");
        let mut learned = Learned::default();
        learned.add("bc", std::ffi::OsStr::new(r"D:\b.pdf"));
        let boosted = ranked_with("bc", [&report_a, &report_b], &learned, &Usage::default());
        assert_eq!(boosted[0].target, OsString::from(r"D:\b.pdf"));
    }

    #[test]
    fn prioritizes_prefix_and_initials_applications_over_program_files_and_duplicates() {
        let app = item("Starlight", Kind::Application, "starlight");
        let internal = item(
            "star.dat",
            Kind::File,
            r"C:\Program Files\Vendor\share\star.dat",
        );
        let results = ranked("star", [&internal, &app]);
        assert_eq!(results[0].target, app.target);

        let editor = item("Code Editor Studio", Kind::Application, "ces-app");
        let suite = item("Code Editor", Kind::Application, "ce-app");
        let internal_dir = item("CE", Kind::Directory, r"C:\Program Files\Vendor\Tool\CE");
        let doc = item("ces_notes.md", Kind::File, r"C:\Users\me\docs\ces_notes.md");
        let ces_results = ranked("ces", [&doc, &editor]);
        assert_eq!(ces_results[0].target, editor.target);

        let ce_results = ranked("ce", [&internal_dir, &editor, &suite]);
        assert_eq!(ce_results[0].target, suite.target);
        assert_eq!(ce_results[1].target, editor.target);

        let vendor_app = item("Vendor Motion Studio 2027", Kind::Application, "vms-app");
        let motion_txt = item("MOTION.txt", Kind::File, r"D:\Docs\MOTION.txt");
        let ms_dir = item("ms", Kind::Directory, r"D:\Docs\ms");
        assert_eq!(
            ranked("motion", [&motion_txt, &vendor_app])[0].target,
            vendor_app.target
        );
        assert_eq!(
            ranked("ms", [&ms_dir, &vendor_app])[0].target,
            vendor_app.target
        );
    }

    #[test]
    fn suppresses_build_and_crash_noise_when_clean_results_exist() {
        let exe = item(
            "my-tool.exe",
            Kind::File,
            r"D:\Projects\target\release\my-tool.exe",
        );
        let crash = item(
            "AppCrash_my-tool.e_1234",
            Kind::Directory,
            r"C:\ProgramData\Microsoft\Windows\WER\ReportArchive\AppCrash_my-tool.e_1234",
        );
        let fp = item(
            "my-tool-350c12714ec5bbd7",
            Kind::Directory,
            r"D:\Projects\target\debug\.fingerprint\my-tool-350c12714ec5bbd7",
        );
        let results = ranked("my-tool", [&crash, &fp, &exe]);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].target, exe.target);

        let explicit = ranked("appcrash", [&crash, &exe]);
        assert_eq!(explicit.len(), 1);
        assert_eq!(explicit[0].target, crash.target);
    }

    #[test]
    fn prioritizes_hyphenated_actions_and_suppresses_weak_fuzzy_noise() {
        let wifi = Candidate {
            name: "Wi-Fi".to_owned(),
            detail: "Hành động".to_owned(),
            kind: Kind::Action,
            target: OsString::from("action:wifi"),
            shell_item: None,
            keywords: "wifi mang internet wireless",
        };
        let wifi_svg = item("wifi.svg", Kind::File, r"D:\Assets\wifi.svg");
        let firewall = item("System Firewall Control", Kind::Application, "fw-app");
        let results = ranked("wifi", [&wifi_svg, &firewall, &wifi]);
        assert_eq!(results[0].target, wifi.target);
        assert!(!results.iter().any(|item| item.target == firewall.target));

        let report_a = item("Báo cáo tuần 1.docx", Kind::File, r"D:\Docs\bc1.docx");
        let report_b = item("Báo cáo tuần 2.docx", Kind::File, r"D:\Docs\bc2.docx");
        let unrelated_app = item("Browser Studio Alpha", Kind::Application, "bsa-app");
        let multi = ranked("bao cao", [&unrelated_app, &report_a, &report_b]);
        assert!(!multi.iter().any(|item| item.target == unrelated_app.target));
    }

    #[test]
    fn resolves_file_locations_for_files_and_known_folder_apps() {
        let dir = std::env::temp_dir();
        let folder = item("temp", Kind::Directory, &dir.to_string_lossy());
        assert_eq!(file_location(&folder), Some(dir));

        let system_app = item(
            "Notepad",
            Kind::Application,
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe",
        );
        let resolved = file_location(&system_app).unwrap();
        assert!(
            resolved
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("notepad.exe"))
        );

        let web = item("Search", Kind::Web, "https://example.com");
        assert!(file_location(&web).is_none());
    }

    #[test]
    fn from_path_kind_sets_kind_without_touching_disk() {
        let dir = from_path_kind(PathBuf::from(r"Z:\__no_such_root__\folder_a"), true).unwrap();
        assert_eq!(dir.name, "folder_a");
        assert_eq!(dir.detail, r"Z:\__no_such_root__");
        assert!(dir.kind == Kind::Directory);

        let file = from_path_kind(PathBuf::from(r"Z:\__no_such_root__\doc.pdf"), false).unwrap();
        assert_eq!(file.name, "doc.pdf");
        assert!(file.kind == Kind::File);
    }

    #[test]
    fn ranks_shallow_and_user_folder_duplicates_first_without_dropping_matches() {
        let setup_log = item(
            "log.txt",
            Kind::File,
            r"D:\Setup\tportable-x64.6.1.4\Telegram\log.txt",
        );
        let downloads_log = item(
            "log.txt",
            Kind::File,
            r"C:\Users\User\Downloads\Telegram Desktop\log.txt",
        );
        let root_log = item("log.txt", Kind::File, r"D:\log.txt");
        let pf_log = item(
            "Log.txt",
            Kind::File,
            r"C:\Program Files (x86)\Intel\MEWMIProv\Internal\Log.txt",
        );
        let crash_log = item(
            "CrashLog.txt",
            Kind::File,
            r"D:\Mu\Client\Logs\CrashLog.txt",
        );
        let net_log = item(
            "2026-12-16T19-32-04_netlog.txt",
            Kind::File,
            r"E:\Riot Games\GameLogs\2026-12-16T19-32-04_netlog.txt",
        );
        let r3d_log = item(
            "2026-12-16T19-32-04_r3dlog.txt",
            Kind::File,
            r"E:\Riot Games\GameLogs\2026-12-16T19-32-04_r3dlog.txt",
        );
        let pool = [
            &setup_log,
            &downloads_log,
            &root_log,
            &pf_log,
            &crash_log,
            &net_log,
            &r3d_log,
        ];
        for query in ["log.txt", "log.tx"] {
            let results = ranked(query, pool);
            let targets: Vec<_> = results
                .iter()
                .map(|c| c.target.to_string_lossy().into_owned())
                .collect();
            assert_eq!(targets[0], r"D:\log.txt");
            assert_eq!(
                targets[1],
                r"C:\Users\User\Downloads\Telegram Desktop\log.txt"
            );
            assert_eq!(targets[2], r"D:\Setup\tportable-x64.6.1.4\Telegram\log.txt");
            assert_eq!(targets.len(), pool.len());
            assert!(
                targets
                    .iter()
                    .any(|p| p == r"C:\Program Files (x86)\Intel\MEWMIProv\Internal\Log.txt")
            );
            assert!(
                targets
                    .iter()
                    .any(|p| p == r"E:\Riot Games\GameLogs\2026-12-16T19-32-04_r3dlog.txt")
            );
        }
    }

    #[test]
    fn soft_dedup_keeps_diversity_then_backfills_overflow() {
        let mut pool = Vec::new();
        for i in 0..15 {
            pool.push(item(
                "index.js",
                Kind::File,
                &format!(r"D:\Projects\p{i:02}\index.js"),
            ));
        }
        pool.push(item(
            "index.html",
            Kind::File,
            r"D:\Projects\web\index.html",
        ));
        pool.push(item("index.css", Kind::File, r"D:\Projects\web\index.css"));
        let results = ranked("index", pool.iter());
        assert_eq!(results.len(), 17);
        let html_pos = results.iter().position(|c| c.name == "index.html").unwrap();
        let css_pos = results.iter().position(|c| c.name == "index.css").unwrap();
        assert!(html_pos < 8 && css_pos < 8);
    }
}

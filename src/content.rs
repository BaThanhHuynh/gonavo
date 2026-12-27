use crate::catalog::fold;
use crate::launcher::{Candidate, Kind};
use flate2::read::DeflateDecoder;
use std::collections::HashSet;
use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub const MAX_TEXT_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_OFFICE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_XML_ENTRY_BYTES: usize = 6 * 1024 * 1024;
const MAX_OFFICE_DECOMPRESSED: usize = 12 * 1024 * 1024;
const MAX_RESULTS: usize = 20;
const MAX_FALLBACK_FILES: usize = 400;
const MAX_SCOPED_FILES: usize = 4096;
const MAX_FALLBACK_DEPTH: usize = 5;
const MAX_SCOPED_DEPTH: usize = 8;
const SCAN_BUDGET: Duration = Duration::from_millis(2500);
const SCAN_WORKERS: usize = 4;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "docx", "xlsx", "pptx", "txt", "md", "markdown", "csv", "tsv", "json", "jsonl", "xml", "html",
    "htm", "css", "scss", "js", "jsx", "ts", "tsx", "py", "rs", "c", "h", "cpp", "hpp", "cc",
    "java", "kt", "cs", "go", "rb", "php", "sql", "sh", "ps1", "bat", "cmd", "yaml", "yml", "toml",
    "ini", "cfg", "conf", "log", "tex", "rtf", "org", "rst", "vue", "svelte", "dart", "swift",
    "lua", "r",
];

const IGNORED_SEGMENTS: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "appdata",
    "$recycle.bin",
    "system volume information",
    "node_modules",
    ".git",
    "target",
    ".cargo",
    ".rustup",
    ".venv",
    "venv",
    "__pycache__",
    ".npm",
    ".gradle",
    ".nuget",
    "packages",
    "site-packages",
    "winsxs",
    "recovery",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentQuery {
    pub needle: String,
    pub folded: String,
    pub extensions: Vec<String>,
    pub scope: Option<String>,
}

pub fn is_content_query(raw: &str) -> bool {
    strip_prefix(raw.trim()).is_some()
}

fn strip_prefix(trimmed: &str) -> Option<&str> {
    let lower = trimmed.to_ascii_lowercase();
    for prefix in ["content:", "in:", "nd:", "text:"] {
        if lower.starts_with(prefix) {
            let rest = &trimmed[prefix.len()..];
            if prefix == "in:" && crate::filters::is_path_like(rest) {
                return None;
            }
            return Some(rest.trim());
        }
    }
    None
}

impl ContentQuery {
    pub fn parse(raw: &str) -> Option<Self> {
        let body = strip_prefix(raw.trim())?;
        let mut extensions = Vec::new();
        let mut terms = Vec::new();
        let mut scope = None;
        let tokens = crate::filters::split_tokens(body);
        for token in &tokens {
            let token = token.as_str();
            if let Some(path) = crate::filters::scope_token(token) {
                scope = Some(path);
            } else if let Some(ext) = token.strip_prefix('.')
                && !ext.is_empty()
                && ext.len() <= 10
                && ext.bytes().all(|b| b.is_ascii_alphanumeric())
            {
                let lower = ext.to_ascii_lowercase();
                if !extensions.contains(&lower) {
                    extensions.push(lower);
                }
            } else {
                terms.push(token);
            }
        }
        let needle = terms.join(" ");
        let folded = fold(&needle);
        Some(Self {
            needle,
            folded,
            extensions,
            scope,
        })
    }

    pub fn ready(&self) -> bool {
        self.folded.chars().count() >= 2
    }
}

pub fn is_supported_extension(ext: &str) -> bool {
    SUPPORTED_EXTENSIONS
        .iter()
        .any(|supported| supported.eq_ignore_ascii_case(ext))
}

pub fn is_personal_document_extension(ext: &str) -> bool {
    matches!(ext, "txt" | "docx" | "xlsx" | "pptx" | "rtf")
}

pub fn is_markup_or_data_extension(ext: &str) -> bool {
    matches!(ext, "md" | "markdown" | "csv" | "tsv" | "org" | "rst")
}

pub fn is_office_path(path_lower: &str) -> bool {
    path_lower.ends_with(".docx") || path_lower.ends_with(".xlsx") || path_lower.ends_with(".pptx")
}

pub fn is_ignored_path(path_lower: &str) -> bool {
    for part in path_lower.split(['\\', '/']) {
        if IGNORED_SEGMENTS.contains(&part) {
            return true;
        }
    }
    false
}

pub fn path_priority(path_lower: &str) -> u8 {
    if path_lower.contains("\\desktop\\")
        || path_lower.contains("\\documents\\")
        || path_lower.contains("\\downloads\\")
        || path_lower.contains("\\onedrive")
    {
        return 0;
    }
    if !path_lower.starts_with("c:\\") {
        return 1;
    }
    if path_lower.contains("\\users\\") {
        return 2;
    }
    3
}

pub fn fallback_user_files(extensions: &[String]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(profile) = env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        let base = PathBuf::from(profile);
        for sub in ["Desktop", "Documents", "Downloads", "OneDrive"] {
            let dir = base.join(sub);
            if dir.is_dir() {
                roots.push(dir);
            }
        }
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for root in roots {
        collect_dir(&root, 0, extensions, &mut seen, &mut out);
        if out.len() >= MAX_FALLBACK_FILES {
            break;
        }
    }
    out
}

pub fn files_in(root: &Path, extensions: &[String]) -> Vec<PathBuf> {
    files_in_excluding(root, extensions, &[])
}

pub fn files_in_excluding(root: &Path, extensions: &[String], exclude: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let excluded: Vec<String> = exclude.iter().map(|p| normalize_exclude_path(p)).collect();
    collect_dir_scoped(
        root,
        0,
        extensions,
        &excluded,
        &|| true,
        &mut seen,
        &mut out,
    );
    out
}

pub fn files_in_while(
    root: &Path,
    extensions: &[String],
    active: impl Fn() -> bool,
) -> Vec<PathBuf> {
    let deadline = Instant::now() + SCAN_BUDGET;
    let mut out = Vec::new();
    let active = || active() && Instant::now() < deadline;
    collect_dir_scoped(
        root,
        0,
        extensions,
        &[],
        &active,
        &mut HashSet::new(),
        &mut out,
    );
    out
}

fn normalize_exclude_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    let stripped = text.strip_prefix(r"\\?\").unwrap_or(&text);
    stripped.trim_end_matches(['\\', '/']).to_ascii_lowercase()
}

fn collect_dir_scoped(
    dir: &Path,
    depth: usize,
    extensions: &[String],
    excluded: &[String],
    active: &dyn Fn() -> bool,
    seen: &mut HashSet<String>,
    out: &mut Vec<PathBuf>,
) {
    if depth > MAX_SCOPED_DEPTH || out.len() >= MAX_SCOPED_FILES || !active() {
        return;
    }
    if !excluded.is_empty() {
        let current = normalize_exclude_path(dir);
        if excluded.iter().any(|ex| ex == &current) {
            return;
        }
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_SCOPED_FILES {
            break;
        }
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if IGNORED_SEGMENTS.contains(&name.as_str()) {
                continue;
            }
            collect_dir_scoped(&path, depth + 1, extensions, excluded, active, seen, out);
        } else if file_type.is_file() && matches_extension(&path, extensions) {
            let lower = path.to_string_lossy().to_ascii_lowercase();
            if seen.insert(lower) {
                out.push(path);
            }
        }
    }
}

fn collect_dir(
    dir: &Path,
    depth: usize,
    extensions: &[String],
    seen: &mut HashSet<String>,
    out: &mut Vec<PathBuf>,
) {
    if depth > MAX_FALLBACK_DEPTH || out.len() >= MAX_FALLBACK_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_FALLBACK_FILES {
            break;
        }
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let lower = path.to_string_lossy().to_ascii_lowercase();
        if is_ignored_path(&lower) {
            continue;
        }
        if file_type.is_dir() {
            collect_dir(&path, depth + 1, extensions, seen, out);
        } else if file_type.is_file() && matches_extension(&path, extensions) && seen.insert(lower)
        {
            out.push(path);
        }
    }
}

fn matches_extension(path: &Path, filter: &[String]) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    if !filter.is_empty() {
        filter.iter().any(|wanted| wanted.eq_ignore_ascii_case(ext))
    } else {
        is_supported_extension(ext)
    }
}

pub fn search_paths(
    paths: &[PathBuf],
    query: &ContentQuery,
    cancel: &AtomicU64,
    generation: u64,
) -> Vec<Candidate> {
    matching_files(paths, query, || {
        cancel.load(Ordering::Relaxed) == generation
    })
    .into_iter()
    .filter_map(|(path, snippet)| {
        let mut candidate = crate::launcher::from_path(path)?;
        candidate.kind = Kind::File;
        let parent = candidate.detail;
        candidate.detail = if parent.is_empty() {
            snippet
        } else {
            format!("{snippet} · {parent}")
        };
        Some(candidate)
    })
    .collect()
}

pub fn matching_files(
    paths: &[PathBuf],
    query: &ContentQuery,
    active: impl Fn() -> bool + Sync,
) -> Vec<(PathBuf, String)> {
    if !query.ready() {
        return Vec::new();
    }
    let deadline = Instant::now() + SCAN_BUDGET;
    let mut unique = Vec::with_capacity(paths.len());
    let mut seen = HashSet::with_capacity(paths.len());
    for path in paths {
        if path.file_name().is_none() || path.parent().is_none() {
            continue;
        }
        let key = path.to_string_lossy().to_ascii_lowercase();
        if seen.insert(key) {
            unique.push(path);
        }
    }
    if unique.is_empty() {
        return Vec::new();
    }
    let finder = memchr::memmem::Finder::new(query.folded.as_bytes());
    let workers = if unique.len() < 16 {
        1
    } else {
        std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, SCAN_WORKERS))
            .unwrap_or(2)
    };
    if workers == 1 {
        let mut buffer = Vec::new();
        let mut lower_buf = Vec::new();
        let mut results = Vec::new();
        for path in unique {
            if !active() || Instant::now() >= deadline {
                break;
            }
            if let Some(snippet) =
                match_file_with(path, &query.folded, &finder, &mut buffer, &mut lower_buf)
            {
                results.push((path.clone(), snippet));
                if results.len() >= MAX_RESULTS {
                    break;
                }
            }
        }
        return results;
    }
    let next_idx = AtomicUsize::new(0);
    let found_count = AtomicUsize::new(0);
    let collected: Mutex<Vec<(usize, PathBuf, String)>> = Mutex::new(Vec::new());
    let active_ref = &active;
    let unique_ref = &unique;
    let finder_ref = &finder;
    let folded_ref = &query.folded;
    let collected_ref = &collected;
    let next_ref = &next_idx;
    let found_ref = &found_count;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(move || {
                let mut buffer = Vec::new();
                let mut lower_buf = Vec::new();
                loop {
                    if found_ref.load(Ordering::Relaxed) >= MAX_RESULTS
                        || !active_ref()
                        || Instant::now() >= deadline
                    {
                        break;
                    }
                    let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                    let Some(&path) = unique_ref.get(idx) else {
                        break;
                    };
                    if let Some(snippet) =
                        match_file_with(path, folded_ref, finder_ref, &mut buffer, &mut lower_buf)
                    {
                        found_ref.fetch_add(1, Ordering::Relaxed);
                        if let Ok(mut guard) = collected_ref.lock() {
                            guard.push((idx, path.clone(), snippet));
                        }
                    }
                }
            });
        }
    });
    let mut matched = collected.into_inner().unwrap_or_default();
    matched.sort_unstable_by_key(|(idx, _, _)| *idx);
    matched.truncate(MAX_RESULTS);
    matched
        .into_iter()
        .map(|(_, path, snippet)| (path, snippet))
        .collect()
}

pub fn match_file(path: &Path, folded_needle: &str, buffer: &mut Vec<u8>) -> Option<String> {
    let finder = memchr::memmem::Finder::new(folded_needle.as_bytes());
    let mut lower_buf = Vec::new();
    match_file_with(path, folded_needle, &finder, buffer, &mut lower_buf)
}

fn match_file_with(
    path: &Path,
    folded_needle: &str,
    finder: &memchr::memmem::Finder<'_>,
    buffer: &mut Vec<u8>,
    lower_buf: &mut Vec<u8>,
) -> Option<String> {
    if folded_needle.is_empty() {
        return None;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    if size == 0 {
        return None;
    }
    let is_office = matches!(ext.as_str(), "docx" | "xlsx" | "pptx");
    if is_office {
        if size > MAX_OFFICE_BYTES {
            return None;
        }
        buffer.clear();
        file.read_to_end(buffer).ok()?;
        let text = extract_office_text(buffer, &ext)?;
        return find_snippet_with(&text, finder, folded_needle.len());
    }
    if size > MAX_TEXT_BYTES {
        return None;
    }
    buffer.clear();
    file.read_to_end(buffer).ok()?;
    if looks_binary(buffer) {
        return None;
    }
    if buffer.is_ascii() {
        lower_buf.clear();
        lower_buf.extend(buffer.iter().map(u8::to_ascii_lowercase));
        finder.find(lower_buf)?;
        if let Ok(text) = std::str::from_utf8(buffer) {
            return find_snippet_with(text, finder, folded_needle.len());
        }
    }
    let text = decode_text(buffer);
    find_snippet_with(&text, finder, folded_needle.len())
}

pub fn preview_text(path: &Path, max_bytes: usize) -> Option<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let text = if matches!(ext.as_str(), "docx" | "xlsx" | "pptx") {
        if size > MAX_OFFICE_BYTES {
            return None;
        }
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer).ok()?;
        extract_office_text(&buffer, &ext)?
    } else {
        let mut buffer = Vec::new();
        file.take(max_bytes as u64).read_to_end(&mut buffer).ok()?;
        if looks_binary(&buffer) {
            return None;
        }
        decode_text(&buffer)
    };
    let text = text.replace("\r\n", "\n");
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn looks_binary(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return false;
    }
    let sample = &bytes[..bytes.len().min(4096)];
    sample.contains(&0)
}

fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    let stripped = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(stripped).into_owned()
}

fn is_office_xml_entry(ext: &str, name: &str) -> bool {
    match ext {
        "docx" => {
            name == "word/document.xml"
                || (name.starts_with("word/header") && name.ends_with(".xml"))
                || (name.starts_with("word/footer") && name.ends_with(".xml"))
        }
        "xlsx" => {
            name == "xl/sharedStrings.xml"
                || (name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml"))
        }
        "pptx" => {
            (name.starts_with("ppt/slides/slide") && name.ends_with(".xml"))
                || (name.starts_with("ppt/notesSlides/notesSlide") && name.ends_with(".xml"))
        }
        _ => false,
    }
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

struct ZipItem<'a> {
    name: &'a str,
    method: u16,
    comp_size: usize,
    uncomp_size: usize,
    local_offset: usize,
}

fn zip_directory(zip: &[u8]) -> Option<Vec<ZipItem<'_>>> {
    let eocd_start = zip.len().saturating_sub(65_557);
    let mut eocd = None;
    for pos in (eocd_start..=zip.len().saturating_sub(22)).rev() {
        if zip.get(pos..pos + 4) == Some(&[0x50, 0x4B, 0x05, 0x06]) {
            eocd = Some(pos);
            break;
        }
    }
    let eocd = eocd?;
    let total_entries = read_u16(zip, eocd + 10)? as usize;
    let cd_size = read_u32(zip, eocd + 12)? as usize;
    let cd_offset = read_u32(zip, eocd + 16)? as usize;
    if cd_offset.checked_add(cd_size)? > zip.len() {
        return None;
    }
    let mut pos = cd_offset;
    let cd_end = cd_offset + cd_size;
    let mut items = Vec::with_capacity(total_entries.min(4096));
    for _ in 0..total_entries {
        if pos + 46 > cd_end || zip.get(pos..pos + 4) != Some(&[0x50, 0x4B, 0x01, 0x02]) {
            break;
        }
        let method = read_u16(zip, pos + 10)?;
        let comp_size = read_u32(zip, pos + 20)? as usize;
        let uncomp_size = read_u32(zip, pos + 24)? as usize;
        let name_len = read_u16(zip, pos + 28)? as usize;
        let extra_len = read_u16(zip, pos + 30)? as usize;
        let comment_len = read_u16(zip, pos + 32)? as usize;
        let local_offset = read_u32(zip, pos + 42)? as usize;
        let name_end = pos + 46 + name_len;
        let next = name_end + extra_len + comment_len;
        if next > cd_end {
            break;
        }
        let name = std::str::from_utf8(zip.get(pos + 46..name_end)?).unwrap_or("");
        pos = next;
        items.push(ZipItem {
            name,
            method,
            comp_size,
            uncomp_size,
            local_offset,
        });
    }
    Some(items)
}

fn zip_data(zip: &[u8], item: &ZipItem<'_>, limit: usize) -> Option<Vec<u8>> {
    if item.uncomp_size > limit {
        return None;
    }
    let local_offset = item.local_offset;
    if zip.get(local_offset..local_offset + 4) != Some(&[0x50, 0x4B, 0x03, 0x04]) {
        return None;
    }
    let local_name_len = read_u16(zip, local_offset + 26)? as usize;
    let local_extra_len = read_u16(zip, local_offset + 28)? as usize;
    let data_start = local_offset + 30 + local_name_len + local_extra_len;
    let data_end = data_start.checked_add(item.comp_size)?;
    let raw = zip.get(data_start..data_end)?;
    match item.method {
        0 => Some(raw.to_vec()),
        8 => {
            let mut decoder = DeflateDecoder::new(raw).take(limit as u64 + 1);
            let mut out = Vec::with_capacity(item.uncomp_size.min(limit));
            if decoder.read_to_end(&mut out).is_err() || out.len() > limit {
                return None;
            }
            Some(out)
        }
        _ => None,
    }
}

pub fn zip_entry(zip: &[u8], name: &str, limit: usize) -> Option<Vec<u8>> {
    let items = zip_directory(zip)?;
    let item = items.iter().find(|item| item.name == name).or_else(|| {
        items
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(name))
    })?;
    zip_data(zip, item, limit)
}

pub fn zip_names(zip: &[u8]) -> Vec<String> {
    zip_directory(zip)
        .unwrap_or_default()
        .iter()
        .map(|item| item.name.to_owned())
        .collect()
}

fn extract_office_text(zip: &[u8], ext: &str) -> Option<String> {
    let mut combined = String::new();
    let mut total_xml = 0usize;
    for item in zip_directory(zip)? {
        if !is_office_xml_entry(ext, item.name)
            || item.uncomp_size > MAX_XML_ENTRY_BYTES
            || total_xml.saturating_add(item.uncomp_size) > MAX_OFFICE_DECOMPRESSED
        {
            continue;
        }
        let Some(xml_bytes) = zip_data(zip, &item, MAX_XML_ENTRY_BYTES) else {
            continue;
        };
        total_xml += xml_bytes.len();
        let xml = String::from_utf8_lossy(&xml_bytes);
        strip_xml_into(&xml, &mut combined);
        combined.push('\n');
    }
    (!combined.is_empty()).then_some(combined)
}

fn strip_xml_into(xml: &str, out: &mut String) {
    let mut in_tag = false;
    let mut tag_name = String::new();
    let mut capturing_name = false;
    let mut chars = xml.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            in_tag = true;
            capturing_name = true;
            tag_name.clear();
            continue;
        }
        if in_tag {
            if ch == '>' {
                in_tag = false;
                if matches!(
                    tag_name.as_str(),
                    "/w:p" | "/a:p" | "/si" | "/row" | "/w:tr" | "w:br" | "a:br"
                ) && !out.ends_with('\n')
                {
                    out.push('\n');
                } else if matches!(tag_name.as_str(), "w:tab" | "/w:tc" | "/c")
                    && !out.ends_with([' ', '\n'])
                {
                    out.push(' ');
                }
            } else if capturing_name {
                if ch.is_whitespace() {
                    capturing_name = false;
                } else if tag_name.len() < 16 {
                    tag_name.push(ch);
                }
            }
            continue;
        }
        if ch == '&' {
            let mut entity = String::new();
            let mut closed = false;
            while let Some(&next) = chars.peek() {
                if next == ';' {
                    chars.next();
                    closed = true;
                    break;
                }
                if next == '<' || next.is_whitespace() || entity.len() >= 10 {
                    break;
                }
                entity.push(next);
                chars.next();
            }
            if closed {
                match entity.as_str() {
                    "amp" => out.push('&'),
                    "lt" => out.push('<'),
                    "gt" => out.push('>'),
                    "quot" => out.push('"'),
                    "apos" => out.push('\''),
                    "nbsp" => out.push(' '),
                    num if num.starts_with("#x") || num.starts_with("#X") => {
                        if let Some(decoded) = u32::from_str_radix(&num[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                        {
                            out.push(decoded);
                        }
                    }
                    num if num.starts_with('#') => {
                        if let Some(decoded) = num[1..].parse::<u32>().ok().and_then(char::from_u32)
                        {
                            out.push(decoded);
                        }
                    }
                    _ => {
                        out.push('&');
                        out.push_str(&entity);
                        out.push(';');
                    }
                }
            } else {
                out.push('&');
                out.push_str(&entity);
            }
        } else {
            out.push(ch);
        }
    }
}

pub fn find_snippet(text: &str, folded_needle: &str) -> Option<String> {
    if folded_needle.is_empty() {
        return None;
    }
    let finder = memchr::memmem::Finder::new(folded_needle.as_bytes());
    find_snippet_with(text, &finder, folded_needle.len())
}

fn find_snippet_with(
    text: &str,
    finder: &memchr::memmem::Finder<'_>,
    needle_len: usize,
) -> Option<String> {
    if needle_len == 0 {
        return None;
    }
    let mut folded_line = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        folded_line.clear();
        if trimmed.is_ascii() {
            folded_line.reserve(trimmed.len());
            for b in trimmed.bytes() {
                folded_line.push(b.to_ascii_lowercase() as char);
            }
        } else {
            folded_line.push_str(&fold(trimmed));
        }
        if let Some(pos) = finder.find(folded_line.as_bytes()) {
            return Some(format_snippet(trimmed, pos, folded_line.len(), needle_len));
        }
    }
    let collapsed = collapse_whitespace(text);
    let folded_all = fold(&collapsed);
    let pos = finder.find(folded_all.as_bytes())?;
    Some(format_snippet(
        &collapsed,
        pos,
        folded_all.len(),
        needle_len,
    ))
}

fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(4096));
    let mut space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !space && !out.is_empty() {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(ch);
            space = false;
        }
    }
    out
}

fn format_snippet(line: &str, folded_pos: usize, folded_len: usize, needle_len: usize) -> String {
    let clean = collapse_whitespace(line);
    let chars: Vec<char> = clean.chars().collect();
    if chars.len() <= 72 {
        return format!("“{clean}”");
    }
    let ratio = if folded_len > 0 {
        folded_pos as f64 / folded_len as f64
    } else {
        0.0
    };
    let approx = ((ratio * chars.len() as f64).round() as usize).min(chars.len());
    let half = 34usize;
    let start = approx.saturating_sub(half);
    let end = (start + 68.max(needle_len + 20)).min(chars.len());
    let start = end.saturating_sub(68);
    let slice: String = chars[start..end].iter().collect();
    let prefix = if start > 0 { "…" } else { "" };
    let suffix = if end < chars.len() { "…" } else { "" };
    format!("“{prefix}{}{suffix}”", slice.trim())
}

pub fn content_action_target(query: &str) -> String {
    format!("gonavo:content:{}", query.trim())
}

pub fn parse_content_action(target: &str) -> Option<&str> {
    target.strip_prefix("gonavo:content:")
}

pub fn query_error() -> io::Error {
    io::Error::other("content query failed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    #[test]
    fn in_with_a_path_is_a_scope_not_a_content_search() {
        assert!(!is_content_query(r"in:D:\Projects report"));
        assert!(!is_content_query(r"in:~\Documents"));
        assert!(is_content_query("in: budget"));
        assert!(is_content_query("in:budget"));
        let scoped = ContentQuery::parse(r#"in: budget .docx in:"D:\My Docs""#).unwrap();
        assert_eq!(scoped.needle, "budget");
        assert_eq!(scoped.extensions, ["docx"]);
        assert_eq!(scoped.scope.as_deref(), Some(r"D:\My Docs"));
    }

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for &(name, data) in entries {
            let local_offset = out.len() as u32;
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(data).unwrap();
            let compressed = encoder.finish().unwrap();
            out.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04]);
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&8u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&compressed);

            central.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02]);
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&8u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&local_offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_offset = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06]);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn parses_content_prefixes_and_extension_filters() {
        let q = ContentQuery::parse("in: .docx hợp đồng 2026").unwrap();
        assert_eq!(q.extensions, vec!["docx"]);
        assert_eq!(q.needle, "hợp đồng 2026");
        assert_eq!(q.folded, "hop dong 2026");
        assert!(q.ready());

        let q2 = ContentQuery::parse("nd: báo cáo .txt .md").unwrap();
        assert_eq!(q2.extensions, vec!["txt", "md"]);
        assert_eq!(q2.folded, "bao cao");

        let q3 = ContentQuery::parse("content: a").unwrap();
        assert!(!q3.ready());

        assert!(ContentQuery::parse("normal search").is_none());
    }

    #[test]
    fn extracts_and_matches_vietnamese_text_inside_docx() {
        let xml = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
            <w:document><w:body>\
            <w:p><w:r><w:t>Th\xc3\xb4ng b\xc3\xa1o n\xe1\xbb\x99p h\xe1\xbb\x8dc ph\xc3\xad &amp; l\xe1\xbb\x8bch thi cu\xe1\xbb\x91i k\xe1\xbb\xb3</w:t></w:r></w:p>\
            </w:body></w:document>";
        let docx = make_zip(&[("word/document.xml", xml)]);
        let text = extract_office_text(&docx, "docx").unwrap();
        assert!(text.contains("học phí & lịch thi"));
        let snippet = find_snippet(&text, "hoc phi").unwrap();
        assert!(snippet.contains("học phí"));
    }

    #[test]
    fn matches_utf16_and_skips_binary_files() {
        let mut utf16 = vec![0xFF, 0xFE];
        for u in "Xin chào Gonavo".encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        assert!(!looks_binary(&utf16));
        let decoded = decode_text(&utf16);
        assert!(find_snippet(&decoded, "xin chao").is_some());
        assert!(looks_binary(&[0x89, 0x50, 0x4E, 0x47, 0x00, 0x01]));
    }

    #[test]
    fn files_in_collects_matching_files_under_scope_and_skips_ignored_children() {
        let root = std::env::temp_dir().join(format!("gonavo-content-in-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        let wanted = root.join("src").join("keep.rs");
        let ignored = root.join(".git").join("skip.rs");
        let other = root.join("src").join("readme.md");
        fs::write(&wanted, "fn keep() {}").unwrap();
        fs::write(&ignored, "fn skip() {}").unwrap();
        fs::write(&other, "hello").unwrap();

        let found = files_in(&root, &["rs".to_owned()]);
        assert_eq!(found, vec![wanted.clone()]);

        assert_eq!(files_in_while(&root, &["rs".to_owned()], || true), found);
        assert!(files_in_while(&root, &["rs".to_owned()], || false).is_empty());

        let excluded = files_in_excluding(&root, &["rs".to_owned()], &[root.join("src")]);
        let _ = fs::remove_dir_all(&root);
        assert!(excluded.is_empty());
    }

    #[test]
    fn matching_files_parallel_preserves_input_priority_order() {
        let root = std::env::temp_dir().join(format!("gonavo-content-par-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let mut paths = Vec::new();
        for i in 0..24 {
            let p = root.join(format!("file_{i:02}.txt"));
            let body = if i % 4 == 0 {
                format!("Liquid Glass sample {i}")
            } else {
                format!("unrelated content {i}")
            };
            fs::write(&p, body).unwrap();
            paths.push(p);
        }
        let query = ContentQuery::parse("in: liquid glass").unwrap();
        let got: Vec<PathBuf> = matching_files(&paths, &query, || true)
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        let _ = fs::remove_dir_all(&root);
        let expected: Vec<PathBuf> = (0..24)
            .step_by(4)
            .map(|i| root.join(format!("file_{i:02}.txt")))
            .collect();
        assert_eq!(got, expected);
    }
}

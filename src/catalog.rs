use memchr::memmem::Finder;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::ffi::OsString;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU64, AtomicUsize, Ordering};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Default)]
struct U32Hasher(u64);

impl Hasher for U32Hasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(b);
        }
    }

    fn write_u32(&mut self, value: u32) {
        self.0 = u64::from(value).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

type FastU32Map = HashMap<u32, u8, BuildHasherDefault<U32Hasher>>;
type FastDepthMap = HashMap<u32, u32, BuildHasherDefault<U32Hasher>>;
type FastLargeMap = HashMap<u32, u64, BuildHasherDefault<U32Hasher>>;

const LARGE_SIZE: u32 = u32::MAX;

struct RecTriCache {
    words: Vec<u64>,
}

impl RecTriCache {
    fn new(slots_len: usize) -> Self {
        Self {
            words: vec![0u64; slots_len.div_ceil(32)],
        }
    }

    #[inline]
    fn get(&self, rec: usize) -> u8 {
        let word = rec >> 5;
        if word >= self.words.len() {
            return 0;
        }
        ((self.words[word] >> ((rec & 31) * 2)) & 3) as u8
    }

    #[inline]
    fn set(&mut self, rec: usize, val: u8) {
        let word = rec >> 5;
        if word < self.words.len() {
            let shift = (rec & 31) * 2;
            self.words[word] =
                (self.words[word] & !(3u64 << shift)) | (u64::from(val & 3) << shift);
        }
    }
}

struct RecDepthCache {
    depths: Vec<u8>,
    overflow: FastDepthMap,
}

impl RecDepthCache {
    fn new(slots_len: usize) -> Self {
        Self {
            depths: vec![0u8; slots_len],
            overflow: FastDepthMap::default(),
        }
    }

    #[inline]
    fn get(&self, rec: usize) -> u8 {
        self.depths.get(rec).copied().unwrap_or(0)
    }

    #[inline]
    fn set_not_under(&mut self, rec: usize) {
        if let Some(slot) = self.depths.get_mut(rec) {
            *slot = 255;
        }
    }

    #[inline]
    fn set_depth(&mut self, rec: usize, depth: u32) {
        if let Some(slot) = self.depths.get_mut(rec) {
            if depth >= 254 {
                *slot = 254;
                self.overflow.insert(rec as u32, depth);
            } else {
                *slot = depth as u8;
            }
        }
    }
}

enum BoolCache {
    Sparse(FastU32Map),
    Dense(RecTriCache),
}

enum DepthCache {
    Sparse(FastDepthMap),
    Dense(RecDepthCache),
}

fn set_size_at(sizes: &mut [u32], large: &mut FastLargeMap, pos: usize, size: u64) {
    if size >= u64::from(LARGE_SIZE) {
        sizes[pos] = LARGE_SIZE;
        large.insert(pos as u32, size);
    } else {
        if sizes[pos] == LARGE_SIZE {
            large.remove(&(pos as u32));
        }
        sizes[pos] = size as u32;
    }
}

const MAGIC: &[u8; 8] = b"GONAVO04";
const SNAPSHOT_HEADER: usize = 48;
const SNAPSHOT_BUFFER: usize = 256 * 1024;
const SORTED: u8 = 1;
const MFT_META: u8 = 2;
const DIRECTORY: u8 = 1;
const STALE_META: u8 = 2;
const ASCII_NAME: u8 = 4;
const MFT_RECORD_MASK: u64 = (1 << 48) - 1;
const MAX_RECORDS: usize = 1 << 32;
pub const DATA_OVERWRITE: u32 = 0x1;
pub const DATA_EXTEND: u32 = 0x2;
pub const DATA_TRUNCATION: u32 = 0x4;
pub const FILE_CREATE: u32 = 0x100;
pub const FILE_DELETE: u32 = 0x200;
pub const RENAME_OLD_NAME: u32 = 0x1000;
pub const RENAME_NEW_NAME: u32 = 0x2000;
pub const BASIC_INFO_CHANGE: u32 = 0x8000;
pub const HARD_LINK_CHANGE: u32 = 0x10000;
pub const META_CHANGE_REASONS: u32 =
    DATA_OVERWRITE | DATA_EXTEND | DATA_TRUNCATION | BASIC_INFO_CHANGE;
pub const CHANGE_REASONS: u32 =
    FILE_CREATE | FILE_DELETE | RENAME_OLD_NAME | RENAME_NEW_NAME | HARD_LINK_CHANGE;

pub struct Record {
    pub id: u64,
    pub parent: u64,
    pub reason: u32,
    pub directory: bool,
    pub name: Vec<u16>,
    pub size: u64,
    pub modified: u32,
}

struct Entry {
    id: u64,
    parent: u64,
    start: u32,
    length: u16,
    directory: bool,
    noise: u8,
}

const FREE: u64 = 0;
const DELTA_LIMIT: usize = 32_768;
const MARK: usize = 64;
const JUMP_BYTES: usize = 2048;
const FUZZY_PARALLEL_BYTES: usize = 2 << 20;
const MAX_WORKERS: usize = 4;
const GRAM_BITS: usize = 1024;
const GRAM_WORDS: usize = GRAM_BITS / 64;

pub struct Catalog {
    pub journal_id: u64,
    pub cursor: i64,
    entries: Vec<Entry>,
    sizes: Vec<u32>,
    large_sizes: FastLargeMap,
    modified: Vec<u32>,
    slots: Vec<u32>,
    extra: HashMap<u32, Vec<u32>>,
    names: Vec<u8>,
    free: Vec<u32>,
    dirty: Vec<u64>,
    changed: Vec<u32>,
    pending: Vec<u32>,
    stale_meta: Vec<u64>,
    stale_meta_count: usize,
    has_mft_meta: bool,
    rows: usize,
    text: usize,
    marks: Vec<u32>,
    grams: Vec<u64>,
    lengths: Vec<u8>,
    chars: Vec<u64>,
    settled: bool,
    stale: bool,
}

fn reserve_room<T>(items: &mut Vec<T>, additional: usize, steady: bool) {
    if items.capacity() - items.len() >= additional {
        return;
    }
    if steady {
        items.reserve_exact(additional.max(items.len() / 16));
    } else {
        items.reserve(additional);
    }
}

fn prefix_key(folded: &[u8]) -> u64 {
    let mut bytes = [0u8; 8];
    let take = folded.len().min(8);
    bytes[..take].copy_from_slice(&folded[..take]);
    u64::from_be_bytes(bytes)
}

fn gram_bit(first: u8, second: u8) -> usize {
    ((u32::from(first) << 8 | u32::from(second)).wrapping_mul(0x9E37_79B1)
        >> (32 - GRAM_BITS.trailing_zeros())) as usize
}

#[inline]
fn char_bit(b: u8) -> u64 {
    let idx = match b {
        b'a'..=b'z' => (b - b'a') as u32,
        b'0'..=b'9' => 26 + (b - b'0') as u32,
        b'.' => 36,
        b'_' => 37,
        b'-' => 38,
        b' ' => 39,
        b'/' => 40,
        b'(' => 41,
        b')' => 42,
        b'[' => 43,
        b']' => 44,
        b'+' => 45,
        b'~' => 46,
        b'@' => 47,
        b'$' => 48,
        b'#' => 49,
        b'&' => 50,
        b',' => 51,
        b'\'' => 52,
        b'=' => 53,
        _ => 54 + u32::from(b % 10),
    };
    1u64 << idx
}

fn char_mask(parts: &[&[u8]]) -> u64 {
    let mut mask = 0u64;
    for part in parts {
        for &b in *part {
            mask |= char_bit(b);
        }
    }
    mask
}

fn block_summaries(text: &[u8], marks: &[u32]) -> (Vec<u64>, Vec<u8>, Vec<u64>) {
    let blocks = marks.len();
    if blocks == 0 {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let summarize_range = |lo: usize, hi: usize| -> (Vec<[u64; GRAM_WORDS]>, Vec<u8>, Vec<u64>) {
        let count = hi - lo;
        let mut local_grams = Vec::with_capacity(count);
        let mut local_lengths = Vec::with_capacity(count);
        let mut local_chars = Vec::with_capacity(count);
        for block in lo..hi {
            let start = marks[block] as usize;
            let end = marks
                .get(block + 1)
                .map_or(text.len(), |&next| next as usize);
            let slice = &text[start..end];
            let mut words = [0u64; GRAM_WORDS];
            let mut cmask = 0u64;
            let mut least = usize::from(u8::MAX);
            let mut row_len = 0usize;
            let mut prev = 0u8;
            for &b in slice {
                if b == 0 {
                    least = least.min(row_len);
                    row_len = 0;
                    prev = 0;
                } else {
                    cmask |= char_bit(b);
                    if prev != 0 {
                        let bit = gram_bit(prev, b);
                        words[bit / 64] |= 1u64 << (bit % 64);
                    }
                    prev = b;
                    row_len += 1;
                }
            }
            if row_len > 0 {
                least = least.min(row_len);
            }
            local_grams.push(words);
            local_lengths.push(least as u8);
            local_chars.push(cmask);
        }
        (local_grams, local_lengths, local_chars)
    };

    let mut grams = vec![0u64; blocks * GRAM_WORDS];
    let mut lengths = vec![0u8; blocks];
    let mut chars = vec![0u64; blocks];

    let workers = if blocks >= 512 {
        std::thread::available_parallelism()
            .map_or(1, |count| count.get())
            .clamp(1, MAX_WORKERS)
    } else {
        1
    };

    if workers <= 1 {
        let (local_grams, local_lengths, local_chars) = summarize_range(0, blocks);
        lengths.copy_from_slice(&local_lengths);
        chars.copy_from_slice(&local_chars);
        for (block, words) in local_grams.into_iter().enumerate() {
            for (word, bits) in words.into_iter().enumerate() {
                grams[word * blocks + block] = bits;
            }
        }
    } else {
        type SummaryChunk = (usize, Vec<[u64; GRAM_WORDS]>, Vec<u8>, Vec<u64>);
        let chunk = blocks.div_ceil(workers);
        let slots: Vec<Mutex<Option<SummaryChunk>>> =
            (0..workers).map(|_| Mutex::new(None)).collect();
        crate::pool::run_scan(workers, |w| {
            let lo = w * chunk;
            let hi = (lo + chunk).min(blocks);
            if lo < hi {
                let (g, l, c) = summarize_range(lo, hi);
                *slots[w].lock().unwrap() = Some((lo, g, l, c));
            }
        });
        for slot in slots {
            if let Some((lo, local_grams, local_lengths, local_chars)) = slot.into_inner().unwrap()
            {
                let hi = lo + local_lengths.len();
                lengths[lo..hi].copy_from_slice(&local_lengths);
                chars[lo..hi].copy_from_slice(&local_chars);
                for (offset, words) in local_grams.into_iter().enumerate() {
                    let block = lo + offset;
                    for (word, bits) in words.into_iter().enumerate() {
                        grams[word * blocks + block] = bits;
                    }
                }
            }
        }
    }
    (grams, lengths, chars)
}

fn by_length(pieces: Vec<(u8, Segment)>) -> Vec<(u8, Segment)> {
    let mut counts = [0usize; 257];
    for &(length, _) in &pieces {
        counts[usize::from(length) + 1] += 1;
    }
    for index in 1..counts.len() {
        counts[index] += counts[index - 1];
    }
    let mut ordered = vec![(0, (0, 0, 0)); pieces.len()];
    for piece in pieces {
        let slot = &mut counts[usize::from(piece.0)];
        ordered[*slot] = piece;
        *slot += 1;
    }
    ordered
}

fn gram_mask(parts: &[&[u8]]) -> Vec<(usize, u64)> {
    let mut words = [0u64; GRAM_WORDS];
    for part in parts {
        for pair in part.windows(2) {
            let bit = gram_bit(pair[0], pair[1]);
            words[bit / 64] |= 1 << (bit % 64);
        }
    }
    words
        .into_iter()
        .enumerate()
        .filter(|&(_, bits)| bits != 0)
        .collect()
}

fn successor(pattern: &[u8]) -> Option<Vec<u8>> {
    let mut next = pattern.to_vec();
    while let Some(last) = next.pop() {
        if last < u8::MAX {
            next.push(last + 1);
            return Some(next);
        }
    }
    None
}

fn tier_of(folded: &[u8], needle: &[u8], directory: bool) -> u8 {
    if needle.is_empty() {
        return if directory { 2 } else { 1 };
    }
    if folded == needle {
        return 0;
    }
    if !directory
        && let Some(dot) = folded.iter().rposition(|&byte| byte == b'.')
        && dot > 0
        && folded.len() - dot - 1 <= 10
        && &folded[..dot] == needle
    {
        return 0;
    }
    if let Some(rest) = folded.strip_prefix(needle) {
        if matches!(rest.first(), Some(b'.' | b' ' | b'-' | b'_')) {
            return 1;
        }
        return 2;
    }
    3
}

pub struct Matches {
    pub total: usize,
    pub paths: Vec<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EntryKind {
    #[default]
    Any,
    Files,
    Folders,
}

impl EntryKind {
    pub fn accepts(self, directory: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Files => !directory,
            Self::Folders => directory,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SortBy {
    #[default]
    Name,
    Size,
    Modified,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Filter {
    pub kind: EntryKind,
    pub under: Option<u64>,
}

impl Filter {
    fn accepts_kind(self, directory: bool) -> bool {
        self.kind.accepts(directory)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueryFilter {
    pub kind: EntryKind,
    pub under: Option<u64>,
    pub exclude: Vec<u64>,
    pub exact: bool,
    pub no_nested: bool,
    pub max_depth: Option<u32>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub modified_after: Option<u32>,
    pub modified_before: Option<u32>,
    pub sort: SortBy,
    pub reverse: bool,
}

impl QueryFilter {
    pub fn is_plain_name(&self) -> bool {
        self.exclude.is_empty()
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

    pub fn needs_size(&self) -> bool {
        self.sort == SortBy::Size || self.min_size.is_some() || self.max_size.is_some()
    }

    pub fn needs_meta(&self) -> bool {
        self.needs_size()
            || self.sort == SortBy::Modified
            || self.modified_after.is_some()
            || self.modified_before.is_some()
    }
}

pub struct FolderSizes {
    dir_pos: Vec<u32>,
    dir_bytes: Vec<u64>,
}

impl FolderSizes {
    pub fn get(&self, slot: Slot) -> u64 {
        self.dir_pos
            .binary_search(&slot.0)
            .map_or(0, |idx| self.dir_bytes[idx])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    All,
    Under(u64),
    Missing,
}

#[derive(Default)]
pub struct SearchIndex {
    delta_names: Vec<u8>,
    delta: Vec<(u32, u32, u32)>,
    delta_slot: FastDepthMap,
    delta_live_bytes: usize,
}

pub struct Component {
    pub id: u64,
    pub name: Vec<u16>,
    pub directory: bool,
}

pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    text.nfd()
        .filter(|ch| !is_combining_mark(*ch))
        .flat_map(char::to_lowercase)
        .map(|ch| if ch == 'đ' { 'd' } else { ch })
        .collect()
}

pub fn name_stem(folded: &str) -> &str {
    match folded.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.len() <= 10 => stem,
        _ => folded,
    }
}

pub fn has_hash_suffix(folded: &str) -> bool {
    let stem = name_stem(folded);
    let Some((_, tail)) = stem.rsplit_once('-') else {
        return false;
    };
    tail.len() >= 12
        && tail.len() <= 32
        && tail.bytes().all(|b| b.is_ascii_hexdigit())
        && tail.bytes().any(|b| b.is_ascii_digit())
        && tail.bytes().any(|b| matches!(b, b'a'..=b'f'))
}

pub fn segment_noise(folded: &str) -> u8 {
    match folded {
        "winsxs"
        | "reportarchive"
        | "reportqueue"
        | "crashdumps"
        | "prefetch"
        | "softwaredistribution"
        | "servicing"
        | "catroot"
        | "catroot2"
        | "driverstore"
        | "cryptneturlcache"
        | "inetcache"
        | "webcache"
        | "package cache"
        | "$recycle.bin"
        | "system volume information"
        | "temp"
        | "tmp"
        | ".fingerprint"
        | "incremental"
        | "windows-resources"
        | "node_modules"
        | ".git"
        | ".cargo"
        | ".rustup"
        | ".npm"
        | ".pnpm-store"
        | ".gradle"
        | ".m2"
        | ".nuget"
        | ".venv"
        | "site-packages"
        | "__pycache__"
        | ".mypy_cache"
        | ".pytest_cache"
        | ".ruff_cache"
        | ".next"
        | ".nuxt"
        | ".cache"
        | "code cache"
        | "gpucache"
        | "dawngpucache"
        | "dawngraphitecache"
        | "shadercache"
        | "obj" => 2,
        "deps"
        | "debug"
        | "build"
        | "programdata"
        | "appdata"
        | "wer"
        | "program files"
        | "program files (x86)"
        | "windows" => 1,
        other if other.starts_with('.') && other.len() > 1 => 1,
        _ => 0,
    }
}

pub fn file_noise(folded: &str) -> u8 {
    if folded.starts_with("appcrash_") || has_hash_suffix(folded) {
        return 2;
    }
    if let Some((
        _,
        "dmp" | "tmp" | "rlib" | "rmeta" | "o" | "obj" | "pdb" | "ilk" | "exp" | "d" | "rcgu"
        | "pf" | "etl" | "mui" | "cat",
    )) = folded.rsplit_once('.')
    {
        return 1;
    }
    0
}

pub fn path_noise(path: &Path) -> u8 {
    let mut level = 0u8;
    let mut parts = path.components().peekable();
    while let Some(part) = parts.next() {
        let Some(text) = part.as_os_str().to_str() else {
            continue;
        };
        let folded = fold(text);
        if parts.peek().is_none() {
            level = level.max(file_noise(&folded)).max(segment_noise(&folded));
        } else {
            level = level.max(segment_noise(&folded));
        }
        if level == 2 {
            break;
        }
    }
    level
}

pub fn components_noise(components: &[Component]) -> u8 {
    let mut level = 0u8;
    for (index, component) in components.iter().enumerate() {
        let folded = fold(&String::from_utf16_lossy(&component.name));
        if index + 1 == components.len() {
            level = level.max(file_noise(&folded)).max(segment_noise(&folded));
        } else {
            level = level.max(segment_noise(&folded));
        }
        if level == 2 {
            break;
        }
    }
    level
}

#[derive(Debug, PartialEq)]
pub struct Query {
    pub text: String,
    pub extensions: Vec<String>,
}

impl Query {
    pub fn parse(query: &str) -> Self {
        let mut extensions = Vec::new();
        let mut words = Vec::new();
        for word in query.split_whitespace() {
            let folded = fold(word);
            let rest = folded
                .strip_prefix("*.")
                .or_else(|| folded.strip_prefix('.'))
                .filter(|rest| {
                    !rest.is_empty()
                        && rest.len() <= 16
                        && rest.chars().all(|letter| letter.is_alphanumeric())
                });
            match rest {
                Some(rest) => {
                    let extension = format!(".{rest}");
                    if !extensions.contains(&extension) {
                        extensions.push(extension);
                    }
                }
                None => words.push(folded),
            }
        }
        let text = if extensions.is_empty() {
            fold(query)
        } else {
            words.join(" ")
        };
        Self { text, extensions }
    }

    pub fn accepts(&self, folded_name: &[u8]) -> bool {
        self.extensions.is_empty()
            || self
                .extensions
                .iter()
                .any(|extension| folded_name.ends_with(extension.as_bytes()))
    }

    fn pattern(&self) -> &str {
        match self.extensions.as_slice() {
            _ if !self.text.is_empty() => &self.text,
            [only] => only,
            _ => ".",
        }
    }
}

fn compare_rows(left: (&[u8], &[u8], &Entry), right: (&[u8], &[u8], &Entry)) -> std::cmp::Ordering {
    left.0.cmp(right.0).then_with(|| {
        let names = if left.1.is_ascii() && right.1.is_ascii() {
            left.1.cmp(right.1)
        } else {
            decode(left.1).cmp(&decode(right.1))
        };
        names
            .then(left.2.id.cmp(&right.2.id))
            .then(left.2.parent.cmp(&right.2.parent))
    })
}

fn fold_into(name: &[u8], output: &mut Vec<u8>) {
    if name.is_ascii() {
        output.extend(name.iter().map(u8::to_ascii_lowercase));
    } else if let Ok(text) = std::str::from_utf8(name) {
        output.extend_from_slice(fold(text).as_bytes());
    } else {
        output.extend_from_slice(fold(&String::from_utf16_lossy(&decode(name))).as_bytes());
    }
}

fn encode(units: &[u16], output: &mut Vec<u8>) {
    for unit in char::decode_utf16(units.iter().copied()) {
        let point = match unit {
            Ok(ch) => u32::from(ch),
            Err(error) => u32::from(error.unpaired_surrogate()),
        };
        if point < 0x80 {
            output.push(point as u8);
        } else if point < 0x800 {
            output.extend_from_slice(&[0xC0 | (point >> 6) as u8, 0x80 | (point & 0x3F) as u8]);
        } else if point < 0x10000 {
            output.extend_from_slice(&[
                0xE0 | (point >> 12) as u8,
                0x80 | ((point >> 6) & 0x3F) as u8,
                0x80 | (point & 0x3F) as u8,
            ]);
        } else {
            output.extend_from_slice(&[
                0xF0 | (point >> 18) as u8,
                0x80 | ((point >> 12) & 0x3F) as u8,
                0x80 | ((point >> 6) & 0x3F) as u8,
                0x80 | (point & 0x3F) as u8,
            ]);
        }
    }
}

fn encode_into_slice(units: &[u16], out: &mut [u8; 768]) -> usize {
    let mut len = 0usize;
    for unit in char::decode_utf16(units.iter().copied()) {
        let point = match unit {
            Ok(ch) => u32::from(ch),
            Err(error) => u32::from(error.unpaired_surrogate()),
        };
        if point < 0x80 {
            out[len] = point as u8;
            len += 1;
        } else if point < 0x800 {
            out[len] = 0xC0 | (point >> 6) as u8;
            out[len + 1] = 0x80 | (point & 0x3F) as u8;
            len += 2;
        } else if point < 0x10000 {
            out[len] = 0xE0 | (point >> 12) as u8;
            out[len + 1] = 0x80 | ((point >> 6) & 0x3F) as u8;
            out[len + 2] = 0x80 | (point & 0x3F) as u8;
            len += 3;
        } else {
            out[len] = 0xF0 | (point >> 18) as u8;
            out[len + 1] = 0x80 | ((point >> 12) & 0x3F) as u8;
            out[len + 2] = 0x80 | ((point >> 6) & 0x3F) as u8;
            out[len + 3] = 0x80 | (point & 0x3F) as u8;
            len += 4;
        }
    }
    len
}

fn encode_temp<'a>(units: &[u16], buf: &'a mut [u8; 768], heap: &'a mut Vec<u8>) -> &'a [u8] {
    if units.len() <= 255 {
        let len = encode_into_slice(units, buf);
        &buf[..len]
    } else {
        heap.clear();
        heap.reserve(units.len());
        encode(units, heap);
        heap.as_slice()
    }
}

fn decode(bytes: &[u8]) -> Vec<u16> {
    let mut units = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let lead = bytes[index];
        let (length, initial) = match lead {
            0x00..=0x7F => (1, u32::from(lead)),
            0xC0..=0xDF => (2, u32::from(lead & 0x1F)),
            0xE0..=0xEF => (3, u32::from(lead & 0x0F)),
            _ => (4, u32::from(lead & 0x07)),
        };
        let point = bytes[index + 1..index + length]
            .iter()
            .fold(initial, |point, byte| point << 6 | u32::from(byte & 0x3F));
        if point >= 0x10000 {
            let offset = point - 0x10000;
            units.push(0xD800 | (offset >> 10) as u16);
            units.push(0xDC00 | (offset & 0x3FF) as u16);
        } else {
            units.push(point as u16);
        }
        index += length;
    }
    units
}

fn is_root(id: u64) -> bool {
    id & MFT_RECORD_MASK == 5
}

pub fn is_indexable(id: u64) -> bool {
    id & MFT_RECORD_MASK >= 16
}

fn record_number(id: u64) -> Option<usize> {
    usize::try_from(id & MFT_RECORD_MASK)
        .ok()
        .filter(|&record| record < MAX_RECORDS)
}

impl Catalog {
    pub fn new(journal_id: u64, cursor: i64) -> Self {
        Self {
            journal_id,
            cursor,
            entries: Vec::new(),
            sizes: Vec::new(),
            large_sizes: FastLargeMap::default(),
            modified: Vec::new(),
            slots: Vec::new(),
            extra: HashMap::new(),
            names: Vec::new(),
            free: Vec::new(),
            dirty: Vec::new(),
            changed: Vec::new(),
            pending: Vec::new(),
            stale_meta: Vec::new(),
            stale_meta_count: 0,
            has_mft_meta: true,
            rows: 0,
            text: 0,
            marks: Vec::new(),
            grams: Vec::new(),
            lengths: Vec::new(),
            chars: Vec::new(),
            settled: false,
            stale: true,
        }
    }

    pub fn has_mft_meta(&self) -> bool {
        self.has_mft_meta
    }

    pub fn set_has_mft_meta(&mut self, value: bool) {
        self.has_mft_meta = value;
    }

    pub(crate) fn reserve_build(&mut self, estimated_records: usize) {
        let slots_hint = estimated_records.min(16_000_000);
        let live_hint = (slots_hint * 3) / 4;
        let _ = self.entries.try_reserve(live_hint);
        let _ = self.sizes.try_reserve(live_hint);
        let _ = self.modified.try_reserve(live_hint);
        let _ = self.slots.try_reserve(slots_hint);
        let _ = self.names.try_reserve(live_hint.saturating_mul(16));
    }

    #[inline]
    fn file_size(&self, pos: usize) -> u64 {
        let raw = self.sizes[pos];
        if raw == LARGE_SIZE {
            self.large_sizes
                .get(&(pos as u32))
                .copied()
                .unwrap_or(u64::from(LARGE_SIZE))
        } else {
            u64::from(raw)
        }
    }

    #[inline]
    fn set_slot_size(&mut self, pos: usize, size: u64) {
        set_size_at(&mut self.sizes, &mut self.large_sizes, pos, size);
    }

    pub fn entry_meta(&self, slot: Slot) -> Option<(bool, u64, u32)> {
        let pos = slot.0 as usize;
        let entry = self.entries.get(pos).filter(|entry| entry.id != FREE)?;
        Some((entry.directory, self.file_size(pos), self.modified[pos]))
    }

    pub fn set_size(&mut self, id: u64, size: u64) {
        self.set_meta(id, Some(size), None);
    }

    pub fn set_meta(&mut self, id: u64, size: Option<u64>, modified: Option<u32>) {
        let Some(number) = record_number(id) else {
            return;
        };
        let Some(head) = self.position(id) else {
            return;
        };
        let is_dir = self.entries[head].directory;
        if let Some(size) = size.filter(|_| !is_dir) {
            set_size_at(&mut self.sizes, &mut self.large_sizes, head, size);
        }
        if let Some(modified) = modified {
            self.modified[head] = modified;
        }
        if let Some(extra) = self.extra.get(&(number as u32)) {
            for &pos in extra {
                let pos = pos as usize;
                if self.entries[pos].id == id {
                    if let Some(size) = size.filter(|_| !is_dir) {
                        set_size_at(&mut self.sizes, &mut self.large_sizes, pos, size);
                    }
                    if let Some(modified) = modified {
                        self.modified[pos] = modified;
                    }
                }
            }
        }
    }

    pub fn mark_meta_stale(&mut self, id: u64) {
        let Some(number) = record_number(id) else {
            return;
        };
        if self.position(id).is_none() {
            return;
        }
        let word_idx = number / 64;
        if self.stale_meta.len() <= word_idx {
            self.stale_meta.resize(word_idx + 1, 0);
        }
        let mask = 1u64 << (number % 64);
        if self.stale_meta[word_idx] & mask == 0 {
            self.stale_meta[word_idx] |= mask;
            self.stale_meta_count += 1;
        }
    }

    pub fn clear_meta_stale(&mut self, id: u64) {
        let Some(number) = record_number(id) else {
            return;
        };
        let word_idx = number / 64;
        if let Some(word) = self.stale_meta.get_mut(word_idx) {
            let mask = 1u64 << (number % 64);
            if *word & mask != 0 {
                *word &= !mask;
                self.stale_meta_count = self.stale_meta_count.saturating_sub(1);
            }
        }
    }

    pub fn is_meta_stale(&self, id: u64) -> bool {
        let Some(number) = record_number(id) else {
            return false;
        };
        let word_idx = number / 64;
        self.stale_meta
            .get(word_idx)
            .is_some_and(|word| (word & (1u64 << (number % 64))) != 0)
    }

    pub fn stale_meta_count(&self) -> usize {
        self.stale_meta_count
    }

    pub fn clear_all_stale_meta(&mut self) {
        self.stale_meta = Vec::new();
        self.stale_meta_count = 0;
    }

    pub fn take_stale_meta_ids(&mut self) -> Vec<u64> {
        if self.stale_meta_count == 0 {
            return Vec::new();
        }
        let mut ids = Vec::with_capacity(self.stale_meta_count);
        for (word_idx, &word) in self.stale_meta.iter().enumerate() {
            let mut bits = word;
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let number = word_idx * 64 + tz;
                if let Some(slot) = self.slots.get(number).and_then(|s| s.checked_sub(1)) {
                    let entry = &self.entries[slot as usize];
                    if entry.id != FREE {
                        ids.push(entry.id);
                    }
                }
            }
        }
        self.clear_all_stale_meta();
        ids
    }

    pub fn slot_of_id(&self, id: u64) -> Option<Slot> {
        self.position(id).map(|pos| Slot(pos as u32))
    }

    fn steady(&self) -> bool {
        self.settled
    }

    fn push_name(&mut self, encoded: &[u8]) -> u32 {
        let steady = self.steady();
        reserve_room(&mut self.names, encoded.len(), steady);
        let start = self.names.len();
        self.names.extend_from_slice(encoded);
        start as u32
    }

    fn len(&self) -> usize {
        self.entries.len() - self.free.len()
    }

    fn position(&self, id: u64) -> Option<usize> {
        let slot = *self.slots.get(record_number(id)?)?;
        let position = slot.checked_sub(1)? as usize;
        (self.entries[position].id == id).then_some(position)
    }

    pub fn is_directory(&self, id: u64) -> Option<bool> {
        self.position(id)
            .map(|position| self.entries[position].directory)
    }

    pub fn is_multi_link(&self, id: u64) -> bool {
        let Some(number) = record_number(id) else {
            return false;
        };
        self.position(id).is_some() && self.extra.contains_key(&(number as u32))
    }

    fn name(&self, entry: &Entry) -> &[u8] {
        &self.names[entry.start as usize..entry.start as usize + usize::from(entry.length)]
    }

    pub fn content_slots(
        &self,
        extensions: &[String],
        under: Option<u64>,
        limit: usize,
    ) -> Vec<Slot> {
        if limit == 0 {
            return Vec::new();
        }
        let split_tiers = extensions.is_empty() && limit >= 4;
        let personal_limit = if split_tiers { limit / 2 } else { limit };
        let markup_limit = if split_tiers { limit / 4 } else { 0 };
        let code_limit = if split_tiers {
            limit - personal_limit - markup_limit
        } else {
            0
        };
        let mut personal_heap: BinaryHeap<Reverse<(u32, Reverse<u32>)>> =
            BinaryHeap::with_capacity(personal_limit.min(4096) + 1);
        let mut markup_heap: BinaryHeap<Reverse<(u32, Reverse<u32>)>> =
            BinaryHeap::with_capacity(markup_limit.min(2048) + 1);
        let mut code_heap: BinaryHeap<Reverse<(u32, Reverse<u32>)>> =
            BinaryHeap::with_capacity(code_limit.min(2048) + 1);
        let mut noise_cache = FastU32Map::default();
        let mut scope_cache = FastU32Map::default();
        let mut ext_buf = [0u8; 10];
        for (position, entry) in self.entries.iter().enumerate() {
            if entry.id == FREE || entry.directory {
                continue;
            }
            let raw = self.name(entry);
            let Some(dot) = raw.iter().rposition(|&b| b == b'.') else {
                continue;
            };
            let ext_raw = &raw[dot + 1..];
            if ext_raw.is_empty()
                || ext_raw.len() > ext_buf.len()
                || !ext_raw.iter().all(u8::is_ascii_alphanumeric)
            {
                continue;
            }
            for (dst, &src) in ext_buf.iter_mut().zip(ext_raw.iter()) {
                *dst = src.to_ascii_lowercase();
            }
            let Ok(ext) = std::str::from_utf8(&ext_buf[..ext_raw.len()]) else {
                continue;
            };
            let matched = if extensions.is_empty() {
                crate::content::is_supported_extension(ext)
            } else {
                extensions.iter().any(|wanted| wanted == ext)
            };
            if !matched {
                continue;
            }
            let stale = self.is_meta_stale(entry.id);
            let modified = self.modified[position];
            if !stale {
                let size = self.file_size(position);
                let max_bytes = if matches!(ext, "docx" | "xlsx" | "pptx") {
                    crate::content::MAX_OFFICE_BYTES
                } else {
                    crate::content::MAX_TEXT_BYTES
                };
                if size > max_bytes || (size == 0 && modified > 0) {
                    continue;
                }
            }
            let sort_key = if stale { u32::MAX } else { modified };
            let candidate = (sort_key, Reverse(position as u32));
            let (heap, cap) = if !split_tiers || crate::content::is_personal_document_extension(ext)
            {
                (&mut personal_heap, personal_limit)
            } else if crate::content::is_markup_or_data_extension(ext) {
                (&mut markup_heap, markup_limit)
            } else {
                (&mut code_heap, code_limit)
            };
            if heap.len() == cap && candidate <= heap.peek().unwrap().0 {
                continue;
            }
            if under.is_some_and(|scope| !self.is_under(entry.parent, scope, &mut scope_cache))
                || self.dir_noise(entry.parent, &mut noise_cache) != 0
            {
                continue;
            }
            heap.push(Reverse(candidate));
            if heap.len() > cap {
                heap.pop();
            }
        }
        let mut selected: Vec<(u32, u32)> = personal_heap
            .into_iter()
            .chain(markup_heap)
            .chain(code_heap)
            .map(|Reverse((key, Reverse(pos)))| (key, pos))
            .collect();
        selected.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        selected.into_iter().map(|(_, pos)| Slot(pos)).collect()
    }

    #[inline]
    fn effective_modified(&self, pos: usize) -> u32 {
        if self.stale_meta_count > 0 && self.is_meta_stale(self.entries[pos].id) {
            u32::MAX
        } else {
            self.modified[pos]
        }
    }

    fn dir_depth(&self, mut parent: u64, cache: &mut FastU32Map) -> u8 {
        if is_root(parent) {
            return 0;
        }
        let mut chain = [0u32; 64];
        let mut count = 0usize;
        let mut base = 0u8;
        let mut reached = false;
        for _ in 0..4096 {
            if is_root(parent) {
                reached = true;
                break;
            }
            let Some(next) = self.position(parent) else {
                break;
            };
            let key = next as u32;
            if let Some(&cached) = cache.get(&key) {
                base = cached;
                reached = true;
                break;
            }
            let dir = &self.entries[next];
            if !dir.directory {
                break;
            }
            if count < chain.len() {
                chain[count] = key;
                count += 1;
            } else {
                base = base.saturating_add(1).min(254);
            }
            parent = dir.parent;
        }
        if !reached {
            for &key in &chain[..count] {
                cache.insert(key, u8::MAX);
            }
            return u8::MAX;
        }
        let mut acc = base;
        for &key in chain[..count].iter().rev() {
            if acc == u8::MAX {
                cache.insert(key, u8::MAX);
            } else {
                acc = acc.saturating_add(1).min(254);
                cache.insert(key, acc);
            }
        }
        acc
    }

    fn dir_noise(&self, mut parent: u64, cache: &mut FastU32Map) -> u8 {
        let mut chain = [(0u32, 0u8); 64];
        let mut depth = 0usize;
        let mut inherited = 0u8;
        for _ in 0..4096 {
            if is_root(parent) {
                break;
            }
            let Some(next) = self.position(parent) else {
                break;
            };
            let key = next as u32;
            if let Some(&cached) = cache.get(&key) {
                inherited = inherited.max(cached);
                break;
            }
            let dir = &self.entries[next];
            if !dir.directory {
                break;
            }
            let own = self.own_noise(dir);
            if depth < chain.len() {
                chain[depth] = (key, own);
                depth += 1;
            } else {
                inherited = inherited.max(own);
            }
            if own == 2 {
                inherited = 2;
                break;
            }
            parent = dir.parent;
        }
        let mut acc = inherited;
        for &(key, own) in chain[..depth].iter().rev() {
            acc = acc.max(own);
            cache.insert(key, acc);
        }
        acc
    }

    fn matches_directory(&self, position: usize, parts: &[&str]) -> bool {
        let mut current = position;
        for (step, part) in parts.iter().rev().enumerate() {
            let Some(entry) = self
                .entries
                .get(current)
                .filter(|entry| entry.id != FREE && entry.directory)
            else {
                return false;
            };
            let actual = String::from_utf16_lossy(&decode(self.name(entry)));
            if actual.to_lowercase() != part.to_lowercase() {
                return false;
            }
            let at_top = step + 1 == parts.len();
            if is_root(entry.parent) {
                return at_top;
            }
            if at_top {
                return false;
            }
            let Some(parent) = self.position(entry.parent) else {
                return false;
            };
            current = parent;
        }
        false
    }

    fn is_under(&self, mut parent: u64, ancestor: u64, cache: &mut FastU32Map) -> bool {
        let mut chain = [0u32; 64];
        let mut depth = 0usize;
        let mut found = false;
        for _ in 0..4096 {
            if parent == ancestor {
                found = true;
                break;
            }
            if parent == FREE || is_root(parent) {
                break;
            }
            let Some(next) = self.position(parent) else {
                break;
            };
            let key = next as u32;
            if let Some(&cached) = cache.get(&key) {
                found = cached != 0;
                break;
            }
            let dir = &self.entries[next];
            if !dir.directory {
                break;
            }
            if depth < chain.len() {
                chain[depth] = key;
                depth += 1;
            }
            parent = dir.parent;
        }
        let flag = u8::from(found);
        for &key in &chain[..depth] {
            cache.insert(key, flag);
        }
        found
    }

    fn depth_under(
        &self,
        mut parent: u64,
        ancestor: Option<u64>,
        cache: &mut FastDepthMap,
    ) -> Option<u32> {
        match ancestor {
            Some(target) => {
                if parent == target {
                    return Some(1);
                }
                if parent == FREE || is_root(parent) {
                    return None;
                }
            }
            None => {
                if is_root(parent) {
                    return Some(1);
                }
                if parent == FREE {
                    return None;
                }
            }
        }
        let mut chain = [0u32; 64];
        let mut depth = 0usize;
        let mut extra_depth = 0u32;
        let mut base = u32::MAX;
        for _ in 0..4096 {
            let Some(next) = self.position(parent) else {
                break;
            };
            let key = next as u32;
            if let Some(&cached) = cache.get(&key) {
                base = cached;
                break;
            }
            let dir = &self.entries[next];
            if !dir.directory {
                break;
            }
            if depth < chain.len() {
                chain[depth] = key;
                depth += 1;
            } else {
                extra_depth += 1;
            }
            parent = dir.parent;
            match ancestor {
                Some(target) => {
                    if parent == target {
                        base = 0;
                        break;
                    }
                    if parent == FREE || is_root(parent) {
                        break;
                    }
                }
                None => {
                    if is_root(parent) {
                        base = 0;
                        break;
                    }
                    if parent == FREE {
                        break;
                    }
                }
            }
        }
        if base == u32::MAX {
            for &key in &chain[..depth] {
                cache.insert(key, u32::MAX);
            }
            return None;
        }
        let mut acc = base.saturating_add(extra_depth);
        for &key in chain[..depth].iter().rev() {
            acc = acc.saturating_add(1);
            cache.insert(key, acc);
        }
        Some(acc.saturating_add(1))
    }

    fn is_excluded_id(
        &self,
        id: u64,
        mut parent: u64,
        excluded: &[u64],
        cache: &mut FastU32Map,
    ) -> bool {
        if excluded.contains(&id) {
            return true;
        }
        let mut chain = [0u32; 64];
        let mut depth = 0usize;
        let mut found = false;
        for _ in 0..4096 {
            if excluded.contains(&parent) {
                found = true;
                break;
            }
            if parent == FREE || is_root(parent) {
                break;
            }
            let Some(next) = self.position(parent) else {
                break;
            };
            let key = next as u32;
            if let Some(&cached) = cache.get(&key) {
                found = cached != 0;
                break;
            }
            let dir = &self.entries[next];
            if !dir.directory {
                break;
            }
            if depth < chain.len() {
                chain[depth] = key;
                depth += 1;
            }
            parent = dir.parent;
        }
        let flag = u8::from(found);
        for &key in &chain[..depth] {
            cache.insert(key, flag);
        }
        found
    }

    #[inline(always)]
    fn is_under_rec(&self, parent: u64, ancestor: u64, cache: &mut RecTriCache) -> bool {
        if parent == ancestor {
            return true;
        }
        if parent == FREE || is_root(parent) {
            return false;
        }
        let Some(first_num) = record_number(parent) else {
            return false;
        };
        match cache.get(first_num) {
            1 => false,
            2 => self.position(parent).is_some(),
            _ => self.is_under_rec_slow(parent, ancestor, cache),
        }
    }

    #[inline(never)]
    fn is_under_rec_slow(&self, mut parent: u64, ancestor: u64, cache: &mut RecTriCache) -> bool {
        let mut chain = [0u32; 64];
        let mut depth = 0usize;
        let mut found = false;
        for step in 0..4096 {
            if parent == ancestor {
                found = true;
                break;
            }
            if parent == FREE || is_root(parent) {
                break;
            }
            let Some(num) = record_number(parent) else {
                break;
            };
            if step > 0 {
                match cache.get(num) {
                    1 => break,
                    2 => {
                        found = self.position(parent).is_some();
                        break;
                    }
                    _ => {}
                }
            }
            let Some(next) = self.position(parent) else {
                if num < self.slots.len() && self.slots[num] == 0 {
                    cache.set(num, 1);
                }
                break;
            };
            let dir = &self.entries[next];
            if !dir.directory {
                cache.set(num, 1);
                break;
            }
            if depth < chain.len() {
                chain[depth] = num as u32;
                depth += 1;
            }
            parent = dir.parent;
        }
        let flag = if found { 2 } else { 1 };
        for &num in &chain[..depth] {
            cache.set(num as usize, flag);
        }
        found
    }

    #[inline(always)]
    fn depth_under_rec(
        &self,
        parent: u64,
        ancestor: Option<u64>,
        max_depth: u32,
        cache: &mut RecDepthCache,
    ) -> bool {
        if max_depth == 0 {
            return false;
        }
        match ancestor {
            Some(target) => {
                if parent == target {
                    return true;
                }
                if parent == FREE || is_root(parent) {
                    return false;
                }
            }
            None => {
                if is_root(parent) {
                    return true;
                }
                if parent == FREE {
                    return false;
                }
            }
        }
        if max_depth <= 1 {
            return false;
        }
        let Some(first_num) = record_number(parent) else {
            return false;
        };
        match cache.get(first_num) {
            255 => false,
            0 => self.depth_under_rec_slow(parent, ancestor, max_depth, cache),
            d @ 1..=253 => u32::from(d) < max_depth && self.position(parent).is_some(),
            254 => {
                max_depth > 254
                    && cache
                        .overflow
                        .get(&(first_num as u32))
                        .is_some_and(|&exact| exact < max_depth)
                    && self.position(parent).is_some()
            }
        }
    }

    #[inline(never)]
    fn depth_under_rec_slow(
        &self,
        mut parent: u64,
        ancestor: Option<u64>,
        max_depth: u32,
        cache: &mut RecDepthCache,
    ) -> bool {
        let mut chain = [0u32; 64];
        let mut depth = 0usize;
        let mut extra_depth = 0u32;
        let mut base = u32::MAX;
        for step in 0..4096 {
            let Some(num) = record_number(parent) else {
                break;
            };
            if step > 0 {
                match cache.get(num) {
                    255 => break,
                    0 => {}
                    d @ 1..=253 => {
                        if self.position(parent).is_some() {
                            base = u32::from(d);
                        }
                        break;
                    }
                    254 => {
                        if self.position(parent).is_some()
                            && let Some(&exact) = cache.overflow.get(&(num as u32))
                        {
                            base = exact;
                        }
                        break;
                    }
                }
            }
            let Some(next) = self.position(parent) else {
                if num < self.slots.len() && self.slots[num] == 0 {
                    cache.set_not_under(num);
                }
                break;
            };
            let dir = &self.entries[next];
            if !dir.directory {
                cache.set_not_under(num);
                break;
            }
            if depth < chain.len() {
                chain[depth] = num as u32;
                depth += 1;
            } else {
                extra_depth += 1;
            }
            parent = dir.parent;
            match ancestor {
                Some(target) => {
                    if parent == target {
                        base = 0;
                        break;
                    }
                    if parent == FREE || is_root(parent) {
                        break;
                    }
                }
                None => {
                    if is_root(parent) {
                        base = 0;
                        break;
                    }
                    if parent == FREE {
                        break;
                    }
                }
            }
        }
        if base == u32::MAX {
            for &num in &chain[..depth] {
                cache.set_not_under(num as usize);
            }
            return false;
        }
        let mut acc = base.saturating_add(extra_depth);
        for &num in chain[..depth].iter().rev() {
            acc = acc.saturating_add(1);
            cache.set_depth(num as usize, acc);
        }
        acc.saturating_add(1) <= max_depth
    }

    #[inline(always)]
    fn is_excluded_rec(
        &self,
        id: u64,
        parent: u64,
        excluded: &[u64],
        cache: &mut RecTriCache,
    ) -> bool {
        if excluded.contains(&id) || excluded.contains(&parent) {
            return true;
        }
        if parent == FREE || is_root(parent) {
            return false;
        }
        let Some(first_num) = record_number(parent) else {
            return false;
        };
        match cache.get(first_num) {
            1 => false,
            2 => self.position(parent).is_some(),
            _ => self.is_excluded_rec_slow(parent, excluded, cache),
        }
    }

    #[inline(never)]
    fn is_excluded_rec_slow(
        &self,
        mut parent: u64,
        excluded: &[u64],
        cache: &mut RecTriCache,
    ) -> bool {
        let mut chain = [0u32; 64];
        let mut depth = 0usize;
        let mut found = false;
        for step in 0..4096 {
            if excluded.contains(&parent) {
                found = true;
                break;
            }
            if parent == FREE || is_root(parent) {
                break;
            }
            let Some(num) = record_number(parent) else {
                break;
            };
            if step > 0 {
                match cache.get(num) {
                    1 => break,
                    2 => {
                        found = self.position(parent).is_some();
                        break;
                    }
                    _ => {}
                }
            }
            let Some(next) = self.position(parent) else {
                if num < self.slots.len() && self.slots[num] == 0 {
                    cache.set(num, 1);
                }
                break;
            };
            let dir = &self.entries[next];
            if !dir.directory {
                cache.set(num, 1);
                break;
            }
            if depth < chain.len() {
                chain[depth] = num as u32;
                depth += 1;
            }
            parent = dir.parent;
        }
        let flag = if found { 2 } else { 1 };
        for &num in &chain[..depth] {
            cache.set(num as usize, flag);
        }
        found
    }

    pub fn folder_sizes(&self, under: Option<u64>, excluded: &[u64]) -> FolderSizes {
        let mut dir_pos: Vec<u32> = Vec::new();
        let mut dir_id: Vec<u64> = Vec::new();
        let mut dir_by_rec = vec![u32::MAX; self.slots.len()];
        for (pos, &raw_size) in self.sizes.iter().enumerate() {
            if raw_size != 0 {
                continue;
            }
            let entry = &self.entries[pos];
            if entry.id != FREE && entry.directory {
                let d = dir_pos.len() as u32;
                dir_pos.push(pos as u32);
                dir_id.push(entry.id);
                if let Some(num) = record_number(entry.id)
                    && num < dir_by_rec.len()
                {
                    dir_by_rec[num] = d;
                }
            }
        }
        if dir_pos.is_empty() {
            return FolderSizes {
                dir_pos,
                dir_bytes: Vec::new(),
            };
        }
        if !excluded.is_empty() || under.is_some() {
            let mut ex_cache = (!excluded.is_empty()).then(|| RecTriCache::new(self.slots.len()));
            let mut scope_cache = under.map(|_| RecTriCache::new(self.slots.len()));
            let mut write = 0usize;
            for read in 0..dir_pos.len() {
                let pos = dir_pos[read];
                let id = dir_id[read];
                let entry = &self.entries[pos as usize];
                let blocked = ex_cache
                    .as_mut()
                    .is_some_and(|c| self.is_excluded_rec(id, entry.parent, excluded, c))
                    || match (under, scope_cache.as_mut()) {
                        (Some(scope_id), Some(c)) => {
                            id != scope_id && !self.is_under_rec(entry.parent, scope_id, c)
                        }
                        _ => false,
                    };
                if blocked {
                    if let Some(num) = record_number(id)
                        && num < dir_by_rec.len()
                    {
                        dir_by_rec[num] = u32::MAX;
                    }
                } else {
                    dir_pos[write] = pos;
                    dir_id[write] = id;
                    if let Some(num) = record_number(id)
                        && num < dir_by_rec.len()
                    {
                        dir_by_rec[num] = write as u32;
                    }
                    write += 1;
                }
            }
            dir_pos.truncate(write);
            dir_id.truncate(write);
            if dir_pos.is_empty() {
                return FolderSizes {
                    dir_pos,
                    dir_bytes: Vec::new(),
                };
            }
        }
        let num_dirs = dir_pos.len();
        let mut dir_parent = vec![u32::MAX; num_dirs];
        let mut dir_in_deg = vec![0u32; num_dirs];
        for (d, &pos) in dir_pos.iter().enumerate() {
            let entry = &self.entries[pos as usize];
            if is_root(entry.parent) {
                continue;
            }
            let p_num = (entry.parent & MFT_RECORD_MASK) as usize;
            if let Some(&p_d) = dir_by_rec.get(p_num)
                && p_d != u32::MAX
                && dir_id[p_d as usize] == entry.parent
            {
                dir_parent[d] = p_d;
                dir_in_deg[p_d as usize] += 1;
            }
        }
        let has_extra = !self.extra.is_empty();
        let multi_rec = if has_extra {
            let mut bits = vec![0u64; self.slots.len().div_ceil(64)];
            for &num in self.extra.keys() {
                let n = num as usize;
                if (n >> 6) < bits.len() {
                    bits[n >> 6] |= 1u64 << (n & 63);
                }
            }
            bits
        } else {
            Vec::new()
        };
        let solo = Solo::enter();
        let workers = if solo.0 && self.entries.len() >= 250_000 && num_dirs <= 131_072 {
            std::thread::available_parallelism()
                .map_or(1, |count| count.get())
                .clamp(1, MAX_WORKERS)
        } else {
            1
        };
        let mut dir_bytes = if workers <= 1 {
            let mut dir_acc: Vec<(u64, u64)> = dir_id.into_iter().map(|id| (id, 0u64)).collect();
            let mut seen_multi = if has_extra {
                vec![0u64; multi_rec.len()]
            } else {
                Vec::new()
            };
            let entries = &self.entries;
            let large_sizes = &self.large_sizes;
            for (pos, &raw_size) in self.sizes.iter().enumerate() {
                if raw_size == 0 {
                    continue;
                }
                let entry = &entries[pos];
                if entry.id == FREE || entry.directory || is_root(entry.parent) {
                    continue;
                }
                let p_num = (entry.parent & MFT_RECORD_MASK) as usize;
                let Some(&p_d) = dir_by_rec.get(p_num) else {
                    continue;
                };
                if p_d == u32::MAX {
                    continue;
                }
                let acc = &mut dir_acc[p_d as usize];
                if acc.0 != entry.parent {
                    continue;
                }
                if has_extra {
                    let number = (entry.id & MFT_RECORD_MASK) as usize;
                    let word = number >> 6;
                    if word < multi_rec.len() {
                        let mask = 1u64 << (number & 63);
                        if multi_rec[word] & mask != 0 {
                            if seen_multi[word] & mask != 0 {
                                continue;
                            }
                            seen_multi[word] |= mask;
                        }
                    }
                }
                let size = if raw_size == LARGE_SIZE {
                    large_sizes
                        .get(&(pos as u32))
                        .copied()
                        .unwrap_or(u64::from(LARGE_SIZE))
                } else {
                    u64::from(raw_size)
                };
                acc.1 = acc.1.saturating_add(size);
            }
            dir_acc.into_iter().map(|(_, bytes)| bytes).collect()
        } else {
            let seen_multi: Vec<AtomicU64> = if has_extra {
                (0..multi_rec.len()).map(|_| AtomicU64::new(0)).collect()
            } else {
                Vec::new()
            };
            let sizes = &self.sizes;
            let entries = &self.entries;
            let large_sizes = &self.large_sizes;
            let dir_by_rec_ref = &dir_by_rec;
            let dir_id_ref = &dir_id;
            let multi_rec_ref = &multi_rec;
            let seen_ref = &seen_multi;
            let total_len = sizes.len();
            let chunk = total_len.div_ceil(workers);
            let accumulate = |range: std::ops::Range<usize>, out: &mut [u64]| {
                for pos in range {
                    let raw_size = sizes[pos];
                    if raw_size == 0 {
                        continue;
                    }
                    let entry = &entries[pos];
                    if entry.id == FREE || entry.directory || is_root(entry.parent) {
                        continue;
                    }
                    let p_num = (entry.parent & MFT_RECORD_MASK) as usize;
                    let Some(&p_d) = dir_by_rec_ref.get(p_num) else {
                        continue;
                    };
                    if p_d == u32::MAX || dir_id_ref[p_d as usize] != entry.parent {
                        continue;
                    }
                    if has_extra {
                        let number = (entry.id & MFT_RECORD_MASK) as usize;
                        let word = number >> 6;
                        if word < multi_rec_ref.len() {
                            let mask = 1u64 << (number & 63);
                            if multi_rec_ref[word] & mask != 0
                                && seen_ref[word].fetch_or(mask, Ordering::Relaxed) & mask != 0
                            {
                                continue;
                            }
                        }
                    }
                    let size = if raw_size == LARGE_SIZE {
                        large_sizes
                            .get(&(pos as u32))
                            .copied()
                            .unwrap_or(u64::from(LARGE_SIZE))
                    } else {
                        u64::from(raw_size)
                    };
                    out[p_d as usize] = out[p_d as usize].saturating_add(size);
                }
            };
            let slots_count = (0..workers).filter(|&w| w * chunk < total_len).count();
            let partials: Vec<Mutex<Option<Vec<u64>>>> =
                (0..slots_count).map(|_| Mutex::new(None)).collect();
            crate::pool::run_scan(slots_count, |w| {
                let start = w * chunk;
                let end = (start + chunk).min(total_len);
                if start >= end {
                    return;
                }
                let mut local = vec![0u64; num_dirs];
                accumulate(start..end, &mut local);
                *partials[w].lock().unwrap() = Some(local);
            });
            let mut merged = Vec::new();
            for slot in partials {
                if let Some(local) = slot.into_inner().unwrap() {
                    if merged.is_empty() {
                        merged = local;
                    } else {
                        for (dst, &src) in merged.iter_mut().zip(&local) {
                            *dst = dst.saturating_add(src);
                        }
                    }
                }
            }
            if merged.is_empty() {
                merged = vec![0u64; num_dirs];
            }
            merged
        };
        drop(dir_by_rec);
        drop(multi_rec);
        let mut queue: Vec<u32> = Vec::with_capacity(num_dirs);
        for (d, &deg) in dir_in_deg.iter().enumerate() {
            if deg == 0 {
                queue.push(d as u32);
            }
        }
        let mut head = 0;
        while head < queue.len() {
            let d = queue[head] as usize;
            head += 1;
            let parent = dir_parent[d];
            if parent != u32::MAX {
                dir_bytes[parent as usize] =
                    dir_bytes[parent as usize].saturating_add(dir_bytes[d]);
                dir_in_deg[parent as usize] -= 1;
                if dir_in_deg[parent as usize] == 0 {
                    queue.push(parent);
                }
            }
        }
        FolderSizes { dir_pos, dir_bytes }
    }

    fn quick_noise(&self, position: usize, folded_leaf: &str, cache: &mut FastU32Map) -> u8 {
        let leaf = file_noise(folded_leaf).max(segment_noise(folded_leaf));
        if leaf == 2 {
            return 2;
        }
        let Some(entry) = self.entries.get(position).filter(|entry| entry.id != FREE) else {
            return leaf;
        };
        if !self.stale {
            return leaf.max(entry.noise);
        }
        leaf.max(self.dir_noise(entry.parent, cache))
    }

    fn own_noise(&self, entry: &Entry) -> u8 {
        let raw = self.name(entry);
        let mut buf = [0u8; 32];
        if raw.len() > buf.len() || !raw.is_ascii() {
            return 0;
        }
        for (dst, &src) in buf.iter_mut().zip(raw) {
            *dst = src.to_ascii_lowercase();
        }
        std::str::from_utf8(&buf[..raw.len()]).map_or(0, segment_noise)
    }

    fn inherited(&self, parent: u64) -> u8 {
        if self.stale || is_root(parent) {
            return 0;
        }
        match self.position(parent) {
            Some(position) if self.entries[position].directory => {
                let entry = &self.entries[position];
                entry.noise.max(self.own_noise(entry))
            }
            _ => 0,
        }
    }

    fn full_noise(&self, id: u64) -> Option<u8> {
        if self.stale {
            return None;
        }
        let position = self.position(id)?;
        let entry = &self.entries[position];
        entry
            .directory
            .then(|| entry.noise.max(self.own_noise(entry)))
    }

    fn assign_noise(&mut self) {
        const UNKNOWN: u8 = u8::MAX;
        const PENDING: u8 = u8::MAX - 1;
        for entry in &mut self.entries {
            entry.noise = UNKNOWN;
        }
        let mut full = vec![UNKNOWN; self.entries.len()];
        let mut chain = Vec::new();
        for position in 0..self.entries.len() {
            if self.entries[position].id == FREE || self.entries[position].noise != UNKNOWN {
                continue;
            }
            let mut current = position;
            let mut noise = loop {
                self.entries[current].noise = PENDING;
                chain.push(current);
                let parent = self.entries[current].parent;
                if is_root(parent) {
                    break 0;
                }
                match self.position(parent) {
                    Some(next) if self.entries[next].directory => match self.entries[next].noise {
                        UNKNOWN => current = next,
                        PENDING => break 0,
                        noise => {
                            if full[next] == UNKNOWN {
                                full[next] = noise.max(self.own_noise(&self.entries[next]));
                            }
                            break full[next];
                        }
                    },
                    _ => break 0,
                }
            };
            while let Some(at) = chain.pop() {
                self.entries[at].noise = noise;
                if !chain.is_empty() {
                    noise = noise.max(self.own_noise(&self.entries[at]));
                    full[at] = noise;
                }
            }
        }
        self.stale = false;
    }

    fn is_dirty(&self, position: usize) -> bool {
        self.dirty
            .get(position / 64)
            .is_some_and(|word| word >> (position % 64) & 1 != 0)
    }

    fn mark(&mut self, position: usize) {
        if self.dirty.len() <= position / 64 {
            self.dirty.resize(position / 64 + 1, 0);
        }
        let word = &mut self.dirty[position / 64];
        if *word >> (position % 64) & 1 == 0 {
            *word |= 1 << (position % 64);
            self.changed.push(position as u32);
        }
        if self.settled {
            self.pending.push(position as u32);
        }
    }

    fn existing_meta(&self, id: u64) -> Option<(u64, u32)> {
        self.position(id)
            .map(|pos| (self.file_size(pos), self.modified[pos]))
    }

    fn allocate(&mut self, entry: Entry, size: u64, modified: u32) -> usize {
        let position = match self.free.pop() {
            Some(position) => {
                let pos = position as usize;
                self.entries[pos] = entry;
                self.set_slot_size(pos, size);
                self.modified[pos] = modified;
                pos
            }
            None => {
                let steady = self.steady();
                reserve_room(&mut self.entries, 1, steady);
                reserve_room(&mut self.sizes, 1, steady);
                reserve_room(&mut self.modified, 1, steady);
                let pos = self.entries.len();
                self.entries.push(entry);
                if size >= u64::from(LARGE_SIZE) {
                    self.sizes.push(LARGE_SIZE);
                    self.large_sizes.insert(pos as u32, size);
                } else {
                    self.sizes.push(size as u32);
                }
                self.modified.push(modified);
                pos
            }
        };
        self.mark(position);
        position
    }

    fn free_position(&mut self, position: usize) {
        let entry = &mut self.entries[position];
        entry.id = FREE;
        entry.length = 0;
        if self.sizes[position] == LARGE_SIZE {
            self.large_sizes.remove(&(position as u32));
        }
        self.sizes[position] = 0;
        self.modified[position] = 0;
        self.free.push(position as u32);
        self.mark(position);
    }

    fn clear_number(&mut self, number: usize) {
        if let Some(slot) = self.slots.get_mut(number) {
            let head = *slot;
            *slot = 0;
            if let Some(position) = head.checked_sub(1) {
                self.free_position(position as usize);
            }
        }
        if let Some(positions) = self.extra.remove(&(number as u32)) {
            for position in positions {
                self.free_position(position as usize);
            }
        }
    }

    fn has_link(&self, number: usize, id: u64, parent: u64, encoded: &[u8]) -> bool {
        let Some(head) = self
            .slots
            .get(number)
            .and_then(|slot| slot.checked_sub(1))
            .map(|position| position as usize)
        else {
            return false;
        };
        let matches = |position: usize| {
            let entry = &self.entries[position];
            entry.id == id && entry.parent == parent && self.name(entry) == encoded
        };
        if matches(head) {
            return true;
        }
        self.extra
            .get(&(number as u32))
            .is_some_and(|positions| positions.iter().any(|&position| matches(position as usize)))
    }

    pub fn insert_link(&mut self, record: Record) {
        self.insert_link_utf16(
            record.id,
            record.parent,
            record.directory,
            &record.name,
            record.size,
            record.modified,
        );
    }

    pub(crate) fn insert_link_utf16(
        &mut self,
        id: u64,
        parent: u64,
        directory: bool,
        name: &[u16],
        record_size: u64,
        record_modified: u32,
    ) {
        if !is_indexable(id) {
            return;
        }
        let Some(number) = record_number(id) else {
            return;
        };
        if number >= self.slots.len() {
            let missing = number + 1 - self.slots.len();
            let steady = self.steady();
            reserve_room(&mut self.slots, missing, steady);
            self.slots.resize(number + 1, 0);
        }
        let mut name_buf = [0u8; 768];
        let mut name_heap = Vec::new();
        let encoded = encode_temp(name, &mut name_buf, &mut name_heap);
        if let Some(head) = self.slots[number].checked_sub(1) {
            let head = head as usize;
            if self.entries[head].id != id {
                self.clear_number(number);
            } else if directory || self.entries[head].directory {
                let before = self.full_noise(id);
                let noise = self.inherited(parent);
                let start = self.push_name(encoded);
                let (size, modified) = if record_size == 0 && record_modified == 0 {
                    (self.file_size(head), self.modified[head])
                } else {
                    (if directory { 0 } else { record_size }, record_modified)
                };
                self.entries[head] = Entry {
                    id,
                    parent,
                    start,
                    length: encoded.len() as u16,
                    directory,
                    noise,
                };
                self.set_slot_size(head, size);
                self.modified[head] = modified;
                self.mark(head);
                if before.is_some() && before != self.full_noise(id) {
                    self.stale = true;
                }
                return;
            } else if self.has_link(number, id, parent, encoded) {
                if record_size != 0 || record_modified != 0 {
                    self.set_meta(
                        id,
                        Some(record_size),
                        (record_modified != 0).then_some(record_modified),
                    );
                }
                return;
            } else {
                let noise = self.inherited(parent);
                let start = self.push_name(encoded);
                let (size, modified) = if record_size == 0 && record_modified == 0 {
                    (self.file_size(head), self.modified[head])
                } else {
                    (record_size, record_modified)
                };
                let position = self.allocate(
                    Entry {
                        id,
                        parent,
                        start,
                        length: encoded.len() as u16,
                        directory: false,
                        noise,
                    },
                    size,
                    modified,
                );
                self.extra
                    .entry(number as u32)
                    .or_default()
                    .push(position as u32);
                return;
            }
        }
        let noise = self.inherited(parent);
        let start = self.push_name(encoded);
        let size = if directory { 0 } else { record_size };
        let position = self.allocate(
            Entry {
                id,
                parent,
                start,
                length: encoded.len() as u16,
                directory,
                noise,
            },
            size,
            record_modified,
        );
        self.slots[number] = position as u32 + 1;
    }

    pub fn insert(&mut self, mut record: Record) {
        if !is_indexable(record.id) {
            return;
        }
        let Some(number) = record_number(record.id) else {
            return;
        };
        let id = record.id;
        let before = self.full_noise(id);
        if record.size == 0
            && record.modified == 0
            && let Some((old_size, old_modified)) = self.existing_meta(id)
        {
            record.size = old_size;
            record.modified = old_modified;
        }
        if number < self.slots.len() && self.slots[number] != 0 {
            self.clear_number(number);
        }
        self.insert_link(record);
        if before.is_some() && before != self.full_noise(id) {
            self.stale = true;
        }
    }

    pub fn replace_links(&mut self, id: u64, records: Vec<Record>) -> bool {
        if !is_indexable(id) {
            return false;
        }
        let Some(number) = record_number(id) else {
            return false;
        };
        if records.is_empty() {
            return self.remove(id);
        }
        let mut desired: Vec<(u64, bool, Vec<u8>)> = Vec::with_capacity(records.len());
        for record in &records {
            let mut encoded = Vec::with_capacity(record.name.len());
            encode(&record.name, &mut encoded);
            let key = (record.parent, record.directory, encoded);
            if !desired.contains(&key) {
                desired.push(key);
            }
        }
        let mut current = Vec::new();
        if let Some(head) = self.position(id) {
            let entry = &self.entries[head];
            current.push((entry.parent, entry.directory, self.name(entry).to_vec()));
            if let Some(extra) = self.extra.get(&(number as u32)) {
                for &position in extra {
                    let entry = &self.entries[position as usize];
                    if entry.id == id {
                        current.push((entry.parent, entry.directory, self.name(entry).to_vec()));
                    }
                }
            }
        }
        if current.len() == desired.len() && current.iter().all(|item| desired.contains(item)) {
            if let Some(first) = records.first() {
                self.set_meta(
                    id,
                    Some(first.size),
                    (first.modified != 0).then_some(first.modified),
                );
            }
            return false;
        }
        let before = self.full_noise(id);
        if number < self.slots.len() && self.slots[number] != 0 {
            self.clear_number(number);
        }
        for record in records {
            self.insert_link(record);
        }
        if before.is_some() && before != self.full_noise(id) {
            self.stale = true;
        }
        true
    }

    pub fn remove(&mut self, id: u64) -> bool {
        if self.position(id).is_none() {
            return false;
        }
        self.clear_number(record_number(id).unwrap());
        true
    }

    pub fn apply(&mut self, record: Record) -> bool {
        if record.reason & FILE_DELETE != 0 {
            self.remove(record.id)
        } else if record.reason & RENAME_NEW_NAME != 0
            || record.reason & (FILE_CREATE | RENAME_OLD_NAME) == FILE_CREATE
        {
            if self.position(record.id).is_some_and(|position| {
                let entry = &self.entries[position];
                let mut name_buf = [0u8; 768];
                let mut name_heap = Vec::new();
                let encoded = encode_temp(&record.name, &mut name_buf, &mut name_heap);
                entry.parent == record.parent
                    && entry.directory == record.directory
                    && self.name(entry) == encoded
            }) {
                return false;
            }
            self.insert(record);
            true
        } else {
            false
        }
    }

    pub fn remove_unreachable(&mut self) {
        const UNKNOWN: u8 = 0;
        const REACHABLE: u8 = 1;
        const UNREACHABLE: u8 = 2;
        const VISITING: u8 = 3;
        let mut state = vec![UNKNOWN; self.entries.len()];
        let mut chain = Vec::new();
        for position in 0..self.entries.len() {
            if !self.entries[position].directory
                || self.entries[position].id == FREE
                || state[position] != UNKNOWN
            {
                continue;
            }
            let mut current = position;
            let valid = loop {
                match state[current] {
                    REACHABLE => break true,
                    UNREACHABLE | VISITING => break false,
                    _ => {}
                }
                state[current] = VISITING;
                chain.push(current);
                let parent = self.entries[current].parent;
                if is_root(parent) {
                    break true;
                }
                match self.position(parent) {
                    Some(next) if self.entries[next].directory => current = next,
                    _ => break false,
                }
            };
            let mark = if valid { REACHABLE } else { UNREACHABLE };
            for visited in chain.drain(..) {
                state[visited] = mark;
            }
        }
        let keep: Vec<bool> = self
            .entries
            .iter()
            .map(|entry| {
                entry.id != FREE
                    && (is_root(entry.parent)
                        || self
                            .position(entry.parent)
                            .is_some_and(|parent| state[parent] == REACHABLE))
            })
            .collect();
        drop(state);
        self.relayout(Some(keep));
    }

    fn relayout(&mut self, keep: Option<Vec<bool>>) {
        #[derive(Clone, Copy)]
        struct Row {
            prefix: u64,
            start: u32,
            position: u32,
        }
        const DIFFERS: u32 = 1 << 31;
        fn split(folded: &[u8], start: u32, differs: bool, length: u16) -> (&[u8], &[u8]) {
            let start = start as usize;
            let end = start + memchr::memchr(0, &folded[start..]).unwrap();
            let key = &folded[start..end];
            if differs {
                (key, &folded[end + 1..end + 1 + usize::from(length)])
            } else {
                (key, key)
            }
        }
        fn partition_at<T>(slice: &mut [T], mut less: impl FnMut(&T) -> bool) -> usize {
            let mut i = 0usize;
            let mut j = slice.len();
            while i < j {
                while i < j && less(&slice[i]) {
                    i += 1;
                }
                while i < j && !less(&slice[j - 1]) {
                    j -= 1;
                }
                if i < j {
                    slice.swap(i, j - 1);
                    i += 1;
                    j -= 1;
                }
            }
            i
        }
        self.free = Vec::new();
        self.dirty = Vec::new();
        self.changed = Vec::new();
        self.pending = Vec::new();
        self.slots = Vec::new();
        self.extra = HashMap::new();
        self.marks = Vec::new();
        self.grams = Vec::new();
        self.lengths = Vec::new();
        self.chars = Vec::new();
        let kept = |position: usize| keep.as_deref().is_none_or(|keep| keep[position]);
        let mut count = 0usize;
        let mut size = 0usize;
        let mut scratch = Vec::new();
        for (position, entry) in self.entries.iter().enumerate() {
            if entry.id == FREE || !kept(position) {
                continue;
            }
            count += 1;
            let original = self.name(entry);
            size += 1 + if original.is_ascii() {
                if original.iter().any(u8::is_ascii_uppercase) {
                    2 * original.len()
                } else {
                    original.len()
                }
            } else {
                scratch.clear();
                fold_into(original, &mut scratch);
                scratch.len()
                    + if scratch.as_slice() == original {
                        0
                    } else {
                        original.len()
                    }
            };
        }
        drop(scratch);
        let mut folded = Vec::with_capacity(size);
        let mut rows = Vec::with_capacity(count);
        let mut text = 0usize;
        for (position, entry) in self.entries.iter().enumerate() {
            if entry.id == FREE || !kept(position) {
                continue;
            }
            let start = folded.len();
            let original = self.name(entry);
            fold_into(original, &mut folded);
            let differs = &folded[start..] != original;
            let prefix = prefix_key(&folded[start..]);
            folded.push(0);
            text += folded.len() - start;
            if differs {
                folded.extend_from_slice(original);
            }
            rows.push(Row {
                prefix,
                start: start as u32,
                position: position as u32 | if differs { DIFFERS } else { 0 },
            });
        }
        drop(keep);
        debug_assert_eq!(folded.len(), size);
        self.names = Vec::new();
        let entries = &self.entries;
        let cmp_row = |left: &Row, right: &Row| {
            left.prefix.cmp(&right.prefix).then_with(|| {
                let left_entry = &entries[(left.position & !DIFFERS) as usize];
                let right_entry = &entries[(right.position & !DIFFERS) as usize];
                let (left_key, left_raw) = split(
                    &folded,
                    left.start,
                    left.position & DIFFERS != 0,
                    left_entry.length,
                );
                let (right_key, right_raw) = split(
                    &folded,
                    right.start,
                    right.position & DIFFERS != 0,
                    right_entry.length,
                );
                compare_rows(
                    (left_key, left_raw, left_entry),
                    (right_key, right_raw, right_entry),
                )
            })
        };
        let sort_workers = if rows.len() >= 65_536 {
            std::thread::available_parallelism()
                .map_or(1, |count| count.get())
                .clamp(1, MAX_WORKERS)
        } else {
            1
        };
        if sort_workers >= 4 {
            let len = rows.len();
            let mut sample = [rows[0]; 64];
            for (k, slot) in sample.iter_mut().enumerate() {
                *slot = rows[(k * len) / 64];
            }
            sample.sort_unstable_by(&cmp_row);
            let p1 = sample[16];
            let p2 = sample[32];
            let p3 = sample[48];
            let mid = partition_at(&mut rows, |r| cmp_row(r, &p2).is_lt());
            let (lo, hi) = rows.split_at_mut(mid);
            let m_lo = partition_at(lo, |r| cmp_row(r, &p1).is_lt());
            let m_hi = partition_at(hi, |r| cmp_row(r, &p3).is_lt());
            let (q0, q1) = lo.split_at_mut(m_lo);
            let (q2, q3) = hi.split_at_mut(m_hi);
            let parts = [
                Mutex::new(Some(q0)),
                Mutex::new(Some(q1)),
                Mutex::new(Some(q2)),
                Mutex::new(Some(q3)),
            ];
            crate::pool::run_scan(4, |w| {
                if let Some(slice) = parts[w].lock().unwrap().take() {
                    slice.sort_unstable_by(&cmp_row);
                }
            });
        } else if sort_workers >= 2 {
            let len = rows.len();
            let mut sample = [rows[0]; 32];
            for (k, slot) in sample.iter_mut().enumerate() {
                *slot = rows[(k * len) / 32];
            }
            sample.sort_unstable_by(&cmp_row);
            let pivot = sample[16];
            let mid = partition_at(&mut rows, |r| cmp_row(r, &pivot).is_lt());
            let (lo, hi) = rows.split_at_mut(mid);
            let parts = [Mutex::new(Some(lo)), Mutex::new(Some(hi))];
            crate::pool::run_scan(2, |w| {
                if let Some(slice) = parts[w].lock().unwrap().take() {
                    slice.sort_unstable_by(&cmp_row);
                }
            });
        } else {
            rows.sort_unstable_by(&cmp_row);
        }
        let headroom = (count / 64).max(1024);
        let mut names = Vec::with_capacity(size + headroom * 16);
        let mut marks = Vec::with_capacity(count / MARK + 1);
        for (row, item) in rows.iter_mut().enumerate() {
            let out_pos = names.len() as u32;
            if row % MARK == 0 {
                marks.push(out_pos);
            }
            let start = item.start as usize;
            let end = start + memchr::memchr(0, &folded[start..]).unwrap();
            names.extend_from_slice(&folded[start..=end]);
            if item.position & DIFFERS == 0 {
                item.start = out_pos;
            } else {
                item.start = (end + 1) as u32;
            }
        }
        debug_assert_eq!(names.len(), text);
        for item in rows.iter_mut() {
            if item.position & DIFFERS != 0 {
                let raw_start = item.start as usize;
                let len = usize::from(entries[(item.position & !DIFFERS) as usize].length);
                let offset = names.len() as u32;
                names.extend_from_slice(&folded[raw_start..raw_start + len]);
                item.start = offset;
            }
        }
        drop(folded);
        self.names = names;

        let mut sorted = Vec::with_capacity(count + headroom);
        for item in &rows {
            let old = (item.position & !DIFFERS) as usize;
            sorted.push(Entry {
                start: item.start,
                ..self.entries[old]
            });
        }
        self.entries = sorted;

        let mut sorted_sizes = Vec::with_capacity(count + headroom);
        let mut sorted_large = FastLargeMap::default();
        if self.large_sizes.is_empty() {
            for item in &rows {
                let old = (item.position & !DIFFERS) as usize;
                sorted_sizes.push(self.sizes[old]);
            }
        } else {
            sorted_large.reserve(self.large_sizes.len());
            for (new_pos, item) in rows.iter().enumerate() {
                let old = (item.position & !DIFFERS) as usize;
                let raw = self.sizes[old];
                sorted_sizes.push(raw);
                if raw == LARGE_SIZE
                    && let Some(&exact) = self.large_sizes.get(&(old as u32))
                {
                    sorted_large.insert(new_pos as u32, exact);
                }
            }
            sorted_large.shrink_to_fit();
        }
        self.sizes = sorted_sizes;
        self.large_sizes = sorted_large;

        let mut sorted_modified = Vec::with_capacity(count + headroom);
        for item in &rows {
            let old = (item.position & !DIFFERS) as usize;
            sorted_modified.push(self.modified[old]);
        }
        drop(rows);
        self.modified = sorted_modified;

        let mut highest = 0;
        for entry in &self.entries {
            highest = highest.max(record_number(entry.id).unwrap() + 1);
        }
        let mut slots = Vec::new();
        slots.reserve_exact(highest + headroom);
        slots.resize(highest, 0);
        let mut extra: HashMap<u32, Vec<u32>> = HashMap::new();
        for (position, entry) in self.entries.iter().enumerate() {
            let number = record_number(entry.id).unwrap();
            if slots[number] == 0 {
                slots[number] = position as u32 + 1;
            } else {
                extra
                    .entry(number as u32)
                    .or_default()
                    .push(position as u32);
            }
        }
        extra.shrink_to_fit();
        for list in extra.values_mut() {
            list.shrink_to_fit();
        }
        self.slots = slots;
        self.extra = extra;
        self.finish_layout(text, marks);
    }

    fn finish_layout(&mut self, text: usize, marks: Vec<u32>) {
        self.rows = self.entries.len();
        self.text = text;
        let (grams, lengths, chars) = block_summaries(&self.names[..text], &marks);
        self.grams = grams;
        self.lengths = lengths;
        self.chars = chars;
        self.marks = marks;
        self.settled = true;
        if self.stale {
            self.assign_noise();
        }
    }

    pub fn path_components(&self, slot: Slot) -> Option<Vec<Component>> {
        let mut parts = Vec::new();
        let mut position = slot.0 as usize;
        loop {
            let entry = self
                .entries
                .get(position)
                .filter(|entry| entry.id != FREE)?;
            if parts.len() > 4096 {
                return None;
            }
            parts.push(Component {
                id: entry.id,
                name: decode(self.name(entry)),
                directory: entry.directory,
            });
            if is_root(entry.parent) {
                break;
            }
            position = self
                .position(entry.parent)
                .filter(|&parent| self.entries[parent].directory)?;
        }
        parts.reverse();
        Some(parts)
    }

    fn resolves(&self, slot: Slot) -> bool {
        let mut position = slot.0 as usize;
        for _ in 0..4096 {
            let Some(entry) = self.entries.get(position).filter(|entry| entry.id != FREE) else {
                return false;
            };
            if is_root(entry.parent) {
                return true;
            }
            match self.position(entry.parent) {
                Some(parent) if self.entries[parent].directory => position = parent,
                _ => return false,
            }
        }
        false
    }

    pub fn path(&self, root: &str, slot: Slot) -> Option<PathBuf> {
        let mut path = PathBuf::from(root);
        for part in self.path_components(slot)? {
            path.push(OsString::from_wide(&part.name));
        }
        Some(path)
    }

    pub fn counts(&self) -> (usize, usize) {
        let directories = self
            .entries
            .iter()
            .filter(|entry| entry.directory && entry.id != FREE)
            .count();
        (self.len() - directories, directories)
    }

    pub fn shrink_to_fit(&mut self) {
        self.settled = true;
        self.entries.shrink_to_fit();
        self.sizes.shrink_to_fit();
        if self.large_sizes.is_empty() {
            self.large_sizes = FastLargeMap::default();
        } else {
            self.large_sizes.shrink_to_fit();
        }
        self.modified.shrink_to_fit();
        self.slots.shrink_to_fit();
        self.extra.shrink_to_fit();
        for list in self.extra.values_mut() {
            list.shrink_to_fit();
        }
        self.names.shrink_to_fit();
        self.free.shrink_to_fit();
        if self.dirty.is_empty() {
            self.dirty = Vec::new();
        } else {
            self.dirty.shrink_to_fit();
        }
        if self.changed.is_empty() {
            self.changed = Vec::new();
        } else {
            self.changed.shrink_to_fit();
        }
        if self.pending.is_empty() {
            self.pending = Vec::new();
        } else {
            self.pending.shrink_to_fit();
        }
    }

    fn order(&self, left: (&[u8], u32), right: (&[u8], u32)) -> std::cmp::Ordering {
        let (left_entry, right_entry) = (
            &self.entries[left.1 as usize],
            &self.entries[right.1 as usize],
        );
        compare_rows(
            (left.0, self.name(left_entry), left_entry),
            (right.0, self.name(right_entry), right_entry),
        )
    }

    pub fn search_index(&mut self) -> SearchIndex {
        if !self.changed.is_empty() || !self.free.is_empty() || self.rows != self.entries.len() {
            self.relayout(None);
        }
        self.pending = Vec::new();
        SearchIndex::default()
    }

    fn text(&self) -> &[u8] {
        &self.names[..self.text]
    }

    fn row_end(&self, start: usize) -> usize {
        start + memchr::memchr(0, &self.names[start..self.text]).unwrap_or(self.text - start)
    }

    fn locate(&self, at: usize, mut row: usize, mut start: usize) -> (usize, usize) {
        if at - start > JUMP_BYTES {
            let mark = self.marks.partition_point(|&offset| offset as usize <= at) - 1;
            if self.marks[mark] as usize > start {
                row = mark * MARK;
                start = self.marks[mark] as usize;
            }
        }
        let gap = &self.names[start..at];
        let count = memchr::memchr_iter(0, gap).count();
        if count > 0 {
            row += count;
            start += memchr::memrchr(0, gap).unwrap() + 1;
        }
        (row, start)
    }

    fn first_row_at_least(&self, pattern: &[u8]) -> (usize, usize) {
        let text = self.text();
        let mark = self.marks.partition_point(|&offset| {
            let start = offset as usize;
            &text[start..self.row_end(start)] < pattern
        });
        let (mut row, mut start) = match mark.checked_sub(1) {
            Some(previous) => (previous * MARK, self.marks[previous] as usize),
            None => (0, 0),
        };
        while row < self.rows {
            let end = self.row_end(start);
            if &text[start..end] >= pattern {
                break;
            }
            row += 1;
            start = end + 1;
        }
        (row, start)
    }

    fn pieces(
        &self,
        ranges: &[Segment],
        mask: &[(usize, u64)],
        need_chars: u64,
    ) -> Vec<(u8, Segment)> {
        let blocks = self.marks.len();
        let filter_chars = need_chars != 0 && self.chars.len() == blocks;
        let filtered = !mask.is_empty() && self.grams.len() == blocks * GRAM_WORDS;
        let mut out = Vec::new();
        for &(from, first, to) in ranges {
            if from >= to {
                continue;
            }
            let mut block = self
                .marks
                .partition_point(|&offset| offset as usize <= from)
                .saturating_sub(1);
            while block < blocks {
                let begin = (self.marks[block] as usize).max(from);
                if begin >= to {
                    break;
                }
                let end = self
                    .marks
                    .get(block + 1)
                    .map_or(self.text, |&next| next as usize)
                    .min(to);
                if (!filter_chars || self.chars[block] & need_chars == need_chars)
                    && (!filtered
                        || mask
                            .iter()
                            .all(|&(word, bits)| self.grams[word * blocks + block] & bits == bits))
                {
                    let row = if begin == from { first } else { block * MARK };
                    let length = self.lengths.get(block).copied().unwrap_or(0);
                    out.push((length, (begin, row, end)));
                }
                block += 1;
            }
        }
        by_length(out)
    }

    fn char_filtered_segments(&self, need_chars: u64) -> Vec<Segment> {
        if self.text == 0 {
            return Vec::new();
        }
        let blocks = self.marks.len();
        if need_chars == 0 || self.chars.len() != blocks {
            return vec![(0, 0, self.text)];
        }
        let mut segments: Vec<Segment> = Vec::new();
        for (block, &bits) in self.chars.iter().enumerate() {
            if bits & need_chars != need_chars {
                continue;
            }
            let begin = self.marks[block] as usize;
            let end = self
                .marks
                .get(block + 1)
                .map_or(self.text, |&next| next as usize);
            if let Some(last) = segments.last_mut()
                && last.2 == begin
            {
                last.2 = end;
            } else {
                segments.push((begin, block * MARK, end));
            }
        }
        segments
    }

    fn shares(&self, ranges: &[Segment], solo: bool, threshold: usize) -> Vec<Vec<Segment>> {
        let bytes: usize = ranges.iter().map(|&(from, _, to)| to - from).sum();
        let workers = if !solo || bytes < threshold {
            1
        } else {
            std::thread::available_parallelism()
                .map_or(1, |count| count.get())
                .clamp(1, MAX_WORKERS)
        };
        let share = bytes.div_ceil(workers).max(1);
        let mut groups = vec![Vec::new()];
        let mut room = share;
        for &(mut from, mut row, to) in ranges {
            while from < to {
                if groups.len() == workers || to - from <= room {
                    groups.last_mut().unwrap().push((from, row, to));
                    room = room.saturating_sub(to - from);
                    break;
                }
                let target = from + room;
                let mark = self
                    .marks
                    .partition_point(|&offset| (offset as usize) < target);
                match self.marks.get(mark) {
                    Some(&offset) if (offset as usize) > from && (offset as usize) < to => {
                        groups
                            .last_mut()
                            .unwrap()
                            .push((from, row, offset as usize));
                        from = offset as usize;
                        row = mark * MARK;
                    }
                    _ => {
                        groups.last_mut().unwrap().push((from, row, to));
                        from = to;
                    }
                }
                groups.push(Vec::new());
                room = share;
            }
            if room == 0 && groups.len() < workers {
                groups.push(Vec::new());
                room = share;
            }
        }
        groups.retain(|group| !group.is_empty());
        groups
    }

    pub fn read(file: std::fs::File) -> io::Result<Self> {
        Self::read_if_current(file, |_| true)
    }

    pub(crate) fn read_if_current(
        file: std::fs::File,
        current: impl FnOnce(&Self) -> bool,
    ) -> io::Result<Self> {
        let length = file.metadata()?.len();
        let mut reader = BufReader::with_capacity(
            SNAPSHOT_BUFFER,
            flate2::CrcReader::new((&file).take(length.saturating_sub(4))),
        );
        let header = read_array::<SNAPSHOT_HEADER>(&mut reader)?;
        let count = u64::from_le_bytes(header[24..32].try_into().unwrap());
        if &header[..8] != MAGIC
            || count > length.saturating_sub(SNAPSHOT_HEADER as u64 + 4) / 32
            || count >= 1 << 31
            || header[44] & !(SORTED | MFT_META) != 0
        {
            return Err(invalid_data());
        }
        let count = count as usize;
        let record_limit = (count * 16).max(1 << 22);
        let journal_id = u64::from_le_bytes(header[8..16].try_into().unwrap());
        let cursor = i64::from_le_bytes(header[16..24].try_into().unwrap());
        let mut catalog = Self::new(journal_id, cursor);
        if !current(&catalog) {
            return Err(invalid_data());
        }
        let text = u32::from_le_bytes(header[32..36].try_into().unwrap()) as usize;
        let names = u32::from_le_bytes(header[36..40].try_into().unwrap()) as usize;
        let slots = u32::from_le_bytes(header[40..44].try_into().unwrap()) as usize;
        let sorted = header[44] & SORTED != 0;
        catalog.has_mft_meta = header[44] & MFT_META != 0;
        if slots > record_limit
            || text > names
            || names as u64 > length.saturating_mul(4)
            || (sorted && text < count)
            || (!sorted && names != 0)
        {
            return Err(invalid_data());
        }
        let headroom = (count / 64).max(1024);
        catalog
            .entries
            .try_reserve_exact(count + headroom)
            .map_err(io::Error::other)?;
        catalog
            .sizes
            .try_reserve_exact(count + headroom)
            .map_err(io::Error::other)?;
        catalog
            .modified
            .try_reserve_exact(count + headroom)
            .map_err(io::Error::other)?;
        catalog
            .slots
            .try_reserve_exact(slots + headroom)
            .map_err(io::Error::other)?;
        catalog.slots.resize(slots, 0);
        catalog
            .names
            .try_reserve_exact(names + headroom * 16)
            .map_err(io::Error::other)?;
        let mut originals = Vec::new();
        originals
            .try_reserve_exact(names - text)
            .map_err(io::Error::other)?;
        let mut marks = Vec::with_capacity(count.div_ceil(MARK));
        let mut name_buf = [0u16; 255];
        let mut bytes = [0; 510];
        let mut encoded = [0; 768];
        let mut previous = 0;
        for pos in 0..count {
            let record = read_array::<31>(&mut reader)?;
            let name_length = u16::from_le_bytes(record[29..31].try_into().unwrap());
            let flags = record[28];
            if !(1..=255).contains(&name_length)
                || flags & !(DIRECTORY | STALE_META | ASCII_NAME) != 0
            {
                return Err(invalid_data());
            }
            let len = usize::from(name_length);
            let name = if flags & ASCII_NAME != 0 {
                reader.read_exact(&mut bytes[..len])?;
                let ascii = &bytes[..len];
                if !ascii.is_ascii()
                    || matches!(ascii, b"." | b"..")
                    || ascii.iter().any(|b| matches!(b, 0 | 47 | 58 | 92))
                {
                    return Err(invalid_data());
                }
                ascii
            } else {
                reader.read_exact(&mut bytes[..len * 2])?;
                for (dst, pair) in name_buf[..len]
                    .iter_mut()
                    .zip(bytes[..len * 2].as_chunks::<2>().0)
                {
                    *dst = u16::from_le_bytes(*pair);
                }
                validate_name(&name_buf[..len])?;
                let used = encode_into_slice(&name_buf[..len], &mut encoded);
                &encoded[..used]
            };
            let id = u64::from_le_bytes(record[..8].try_into().unwrap());
            let number = record_number(id)
                .filter(|&number| number < slots)
                .ok_or_else(invalid_data)?;
            let size = u64::from_le_bytes(record[16..24].try_into().unwrap());
            let modified = u32::from_le_bytes(record[24..28].try_into().unwrap());
            let directory = flags & DIRECTORY != 0;
            if !is_indexable(id) {
                return Err(invalid_data());
            }
            if let Some(position) = catalog.slots[number].checked_sub(1) {
                let existing = &catalog.entries[position as usize];
                if existing.id != id || directory || existing.directory {
                    return Err(invalid_data());
                }
                catalog
                    .extra
                    .entry(number as u32)
                    .or_default()
                    .push(pos as u32);
            } else {
                catalog.slots[number] = pos as u32 + 1;
            }
            let start = if sorted {
                let start = catalog.names.len();
                if pos % MARK == 0 {
                    marks.push(start as u32);
                }
                fold_into(name, &mut catalog.names);
                let folded = &catalog.names[start..];
                if catalog.names.len() >= text
                    || (pos > 0 && &catalog.names[previous..start - 1] > folded)
                {
                    return Err(invalid_data());
                }
                previous = start;
                let offset = if folded == name {
                    start
                } else {
                    let offset = text + originals.len();
                    originals.extend_from_slice(name);
                    if text + originals.len() > names {
                        return Err(invalid_data());
                    }
                    offset
                };
                catalog.names.push(0);
                offset as u32
            } else {
                catalog.push_name(name)
            };
            catalog.entries.push(Entry {
                id,
                parent: u64::from_le_bytes(record[8..16].try_into().unwrap()),
                start,
                length: name.len() as u16,
                directory,
                noise: 0,
            });
            catalog.sizes.push(0);
            catalog.set_slot_size(pos, size);
            catalog.modified.push(modified);
            if flags & STALE_META != 0 {
                catalog.mark_meta_stale(id);
            }
        }
        if reader.read(&mut [0; 1])? != 0
            || reader.get_ref().crc().sum() != u32::from_le_bytes(read_array::<4>(&mut &file)?)
        {
            return Err(invalid_data());
        }
        if sorted {
            if catalog.names.len() != text || text + originals.len() != names {
                return Err(invalid_data());
            }
            catalog.names.extend_from_slice(&originals);
            drop(originals);
            catalog.finish_layout(text, marks);
        }
        Ok(catalog)
    }

    pub fn store(&self, path: &Path) -> io::Result<()> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(io::Error::other)?;
        let temporary = path.with_extension(format!(
            "{}-{}.tmp",
            std::process::id(),
            timestamp.as_nanos()
        ));
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let result = self.write(&file);
        drop(file);
        let result = result.and_then(|()| std::fs::rename(&temporary, path));
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result
    }

    pub fn write(&self, mut file: &std::fs::File) -> io::Result<()> {
        let mut writer = BufWriter::with_capacity(SNAPSHOT_BUFFER, flate2::CrcWriter::new(file));
        writer.write_all(MAGIC)?;
        writer.write_all(&self.journal_id.to_le_bytes())?;
        writer.write_all(&self.cursor.to_le_bytes())?;
        writer.write_all(&(self.len() as u64).to_le_bytes())?;
        let sorted = self.settled
            && self.changed.is_empty()
            && self.free.is_empty()
            && self.rows == self.entries.len();
        let text = if sorted { self.text } else { 0 };
        let names = if sorted { self.names.len() } else { 0 };
        for length in [text, names, self.slots.len()] {
            writer.write_all(
                &u32::try_from(length)
                    .map_err(|_| invalid_data())?
                    .to_le_bytes(),
            )?;
        }
        let flags = (u8::from(sorted) * SORTED) | (u8::from(self.has_mft_meta) * MFT_META);
        writer.write_all(&[flags, 0, 0, 0])?;
        for (pos, entry) in self.entries.iter().enumerate() {
            if entry.id == FREE {
                continue;
            }
            let name = self.name(entry);
            writer.write_all(&entry.id.to_le_bytes())?;
            writer.write_all(&entry.parent.to_le_bytes())?;
            writer.write_all(&self.file_size(pos).to_le_bytes())?;
            writer.write_all(&self.modified[pos].to_le_bytes())?;
            let flags = (u8::from(entry.directory) * DIRECTORY)
                | (u8::from(self.is_meta_stale(entry.id)) * STALE_META);
            if name.is_ascii() {
                writer.write_all(&[flags | ASCII_NAME])?;
                writer.write_all(&entry.length.to_le_bytes())?;
                writer.write_all(name)?;
            } else {
                let units = decode(name);
                writer.write_all(&[flags])?;
                writer.write_all(&(units.len() as u16).to_le_bytes())?;
                for unit in units {
                    writer.write_all(&unit.to_le_bytes())?;
                }
            }
        }
        writer.flush()?;
        file.write_all(&writer.get_ref().crc().sum().to_le_bytes())?;
        file.sync_all()
    }
}

static ACTIVE_SCANS: AtomicUsize = AtomicUsize::new(0);

struct Solo(bool);

impl Solo {
    fn enter() -> Self {
        Self(ACTIVE_SCANS.fetch_add(1, Ordering::Relaxed) == 0)
    }
}

impl Drop for Solo {
    fn drop(&mut self) {
        ACTIVE_SCANS.fetch_sub(1, Ordering::Relaxed);
    }
}

type RankKey = (u8, u8, u16, u8, Reverse<u32>, u32);
type FuzzyKey = (Reverse<i32>, u32);
type Segment = (usize, usize, usize);

struct Ranker<'a> {
    catalog: &'a Catalog,
    query: &'a Query,
    needle: &'a [u8],
    limit: usize,
    filter: Filter,
    heap: BinaryHeap<RankKey>,
    cache: FastU32Map,
    depth_cache: FastU32Map,
    scope_cache: FastU32Map,
}

impl<'a> Ranker<'a> {
    fn new(catalog: &'a Catalog, query: &'a Query, limit: usize, filter: Filter) -> Self {
        Self {
            catalog,
            query,
            needle: query.text.as_bytes(),
            limit,
            filter,
            heap: BinaryHeap::with_capacity(limit + 1),
            cache: FastU32Map::default(),
            depth_cache: FastU32Map::default(),
            scope_cache: FastU32Map::default(),
        }
    }

    fn consider(&mut self, name: &[u8], slot: u32) {
        if !self.query.accepts(name) {
            return;
        }
        let catalog = self.catalog;
        let entry = &catalog.entries[slot as usize];
        if entry.id == FREE || !self.filter.accepts_kind(entry.directory) {
            return;
        }
        if let Some(ancestor) = self.filter.under
            && !catalog.is_under(entry.parent, ancestor, &mut self.scope_cache)
        {
            return;
        }
        let tier = tier_of(name, self.needle, entry.directory);
        let len = name.len().min(usize::from(u16::MAX)) as u16;
        let floor = if catalog.stale { 0 } else { entry.noise };
        let worst = (self.heap.len() == self.limit)
            .then(|| self.heap.peek().copied())
            .flatten();
        if worst.is_some_and(|w| (floor, tier, len) > (w.0, w.1, w.2)) {
            return;
        }
        let Ok(folded) = std::str::from_utf8(name) else {
            return;
        };
        let leaf = file_noise(folded).max(segment_noise(folded));
        let noise = if leaf == 2 || !catalog.stale {
            leaf.max(floor)
        } else {
            if worst.is_some_and(|w| (leaf, tier, len) > (w.0, w.1, w.2)) {
                return;
            }
            leaf.max(catalog.dir_noise(entry.parent, &mut self.cache))
        };
        if worst.is_some_and(|w| (noise, tier, len) > (w.0, w.1, w.2)) {
            return;
        }
        if worst.is_some_and(|w| (noise, tier, len) == (w.0, w.1, w.2) && w.3 == 0)
            && !is_root(entry.parent)
        {
            return;
        }
        let depth = catalog.dir_depth(entry.parent, &mut self.depth_cache);
        let modified = catalog.effective_modified(slot as usize);
        self.offer((noise, tier, len, depth, Reverse(modified), slot));
    }

    fn offer(&mut self, key: RankKey) {
        if self.heap.len() < self.limit {
            self.heap.push(key);
        } else if let Some(&worst) = self.heap.peek()
            && key < worst
        {
            self.heap.pop();
            self.heap.push(key);
        }
    }

    fn settled(&self) -> bool {
        self.heap.len() == self.limit
            && self
                .heap
                .peek()
                .is_some_and(|&(noise, tier, _, _, _, _)| noise == 0 && tier < 3)
    }

    fn scan(&mut self, finder: &Finder<'_>, (from, first, to): Segment) {
        let catalog = self.catalog;
        let names = &catalog.names;
        let min_tier = if self.needle.is_empty() { 1 } else { 3 };
        let (mut position, mut row, mut start) = (from, first, from);
        while position < to {
            let Some(offset) = finder.find(&names[position..to]) else {
                break;
            };
            let found = position + offset;
            let row_start = if found == position {
                position
            } else {
                position + memchr::memrchr(0, &names[position..found]).map_or(0, |zero| zero + 1)
            };
            let end = catalog.row_end(found);
            let name = &names[row_start..end];
            if self.query.accepts(name) {
                let len = name.len().min(usize::from(u16::MAX)) as u16;
                let skip = self.heap.len() == self.limit
                    && self
                        .heap
                        .peek()
                        .is_some_and(|&(noise, worst_tier, worst_len, _, _, _)| {
                            (0, min_tier, len) > (noise, worst_tier, worst_len)
                        });
                if !skip {
                    (row, _) = catalog.locate(found, row, start);
                    if !catalog.is_dirty(row) {
                        self.consider(name, row as u32);
                    }
                    row += 1;
                    start = end + 1;
                }
            }
            position = end + 1;
        }
    }

    fn walk(&mut self, (from, first, to): Segment) {
        let catalog = self.catalog;
        let names = &catalog.names;
        let (mut row, mut start) = (first, from);
        while start < to {
            let end = catalog.row_end(start);
            if !catalog.is_dirty(row) {
                self.consider(&names[start..end], row as u32);
            }
            row += 1;
            start = end + 1;
        }
    }

    fn sweep(&mut self, pieces: &[(u8, Segment)], tier: u8, finder: Option<&Finder<'_>>) {
        for &(length, segment) in pieces {
            if self.heap.len() == self.limit
                && let Some(&(noise, worst, longest, _, _, _)) = self.heap.peek()
                && (0, tier, u16::from(length)) > (noise, worst, longest)
            {
                break;
            }
            match finder {
                Some(finder) => self.scan(finder, segment),
                None => self.walk(segment),
            }
        }
    }

    fn finish(self) -> Vec<Slot> {
        let catalog = self.catalog;
        let mut ranked = self.heap.into_vec();
        ranked.sort_unstable_by(|a, b| {
            (a.0, a.1, a.2, a.3)
                .cmp(&(b.0, b.1, b.2, b.3))
                .then_with(|| {
                    let left = &catalog.entries[a.5 as usize];
                    let right = &catalog.entries[b.5 as usize];
                    catalog
                        .name(left)
                        .cmp(catalog.name(right))
                        .then_with(|| a.4.cmp(&b.4))
                        .then(left.id.cmp(&right.id))
                })
        });
        ranked
            .into_iter()
            .map(|(_, _, _, _, _, slot)| Slot(slot))
            .collect()
    }
}

fn byte_rarity(byte: u8) -> u8 {
    match byte {
        b'e' => 250,
        b'a' => 245,
        b'i' => 240,
        b't' => 235,
        b's' => 230,
        b'n' => 225,
        b'r' => 220,
        b'o' => 215,
        b'.' => 210,
        b'l' => 205,
        b'c' => 200,
        b'd' => 195,
        b'u' => 190,
        b'm' => 185,
        b'p' => 180,
        b'_' | b'-' => 175,
        b'g' => 170,
        b'h' => 165,
        b'b' => 160,
        b'f' => 155,
        b'0' | b'1' | b'2' => 150,
        b'w' | b'y' => 140,
        b'v' | b'k' => 130,
        b'3'..=b'9' => 120,
        b' ' => 110,
        b'j' | b'x' => 80,
        b'q' | b'z' => 60,
        _ => 40,
    }
}

fn rarest_byte_index(token: &[u8]) -> usize {
    token
        .iter()
        .enumerate()
        .min_by_key(|&(_, &b)| byte_rarity(b))
        .map_or(0, |(idx, _)| idx)
}

struct Fuzzer<'a> {
    catalog: &'a Catalog,
    query: &'a Query,
    token: &'a [u8],
    rare_idx: usize,
    max_raw: i32,
    limit: usize,
    filter: Filter,
    shared_floor: &'a AtomicI32,
    floor: i32,
    heap: BinaryHeap<FuzzyKey>,
    cache: FastU32Map,
    scope_cache: FastU32Map,
}

impl<'a> Fuzzer<'a> {
    fn new(
        catalog: &'a Catalog,
        query: &'a Query,
        token: &'a [u8],
        limit: usize,
        filter: Filter,
        shared_floor: &'a AtomicI32,
    ) -> Self {
        let max_raw = crate::fuzzy::max_raw_score(token);
        Self {
            catalog,
            query,
            token,
            rare_idx: rarest_byte_index(token),
            max_raw,
            limit,
            filter,
            shared_floor,
            floor: shared_floor.load(Ordering::Relaxed),
            heap: BinaryHeap::with_capacity(limit + 1),
            cache: FastU32Map::default(),
            scope_cache: FastU32Map::default(),
        }
    }

    fn push(&mut self, name: &[u8], slot: u32, first: Option<usize>) {
        if name.len() < self.token.len()
            || self.max_raw - (name.len() as i32) / 4 < self.floor
            || !self.query.accepts(name)
        {
            return;
        }
        let matched = match first {
            Some(position) => crate::fuzzy::is_subsequence(&self.token[1..], &name[position + 1..]),
            None => crate::fuzzy::is_subsequence(self.token, name),
        };
        if !matched {
            return;
        }
        self.push_matched(name, slot);
    }

    fn push_matched(&mut self, name: &[u8], slot: u32) {
        let entry = &self.catalog.entries[slot as usize];
        if entry.id == FREE || !self.filter.accepts_kind(entry.directory) {
            return;
        }
        let floor = if self.catalog.stale { 0 } else { entry.noise };
        let upper = self.max_raw - (name.len() as i32) / 4 - i32::from(floor) * 45;
        if upper < self.floor {
            return;
        }
        if self.heap.len() == self.limit
            && let Some(&(Reverse(worst_score), worst_slot)) = self.heap.peek()
            && (upper < worst_score || (upper == worst_score && slot > worst_slot))
        {
            return;
        }
        if let Some(ancestor) = self.filter.under
            && !self
                .catalog
                .is_under(entry.parent, ancestor, &mut self.scope_cache)
        {
            return;
        }
        let Some(raw) = crate::fuzzy::score_subsequence(self.token, name) else {
            return;
        };
        let ceiling = raw - i32::from(floor) * 45;
        if ceiling < self.floor {
            return;
        }
        if self.heap.len() == self.limit
            && let Some(&worst) = self.heap.peek()
            && (Reverse(ceiling), slot) > worst
        {
            return;
        }
        let noise = std::str::from_utf8(name).map_or(0, |folded| {
            self.catalog
                .quick_noise(slot as usize, folded, &mut self.cache)
        });
        self.offer((Reverse(raw - i32::from(noise) * 45), slot));
    }

    fn offer(&mut self, key: FuzzyKey) {
        if self.heap.len() < self.limit {
            self.heap.push(key);
        } else if let Some(&worst) = self.heap.peek()
            && key < worst
        {
            self.heap.pop();
            self.heap.push(key);
        }
        if self.heap.len() == self.limit
            && let Some(&(Reverse(worst_score), _)) = self.heap.peek()
            && worst_score > self.floor
        {
            self.floor = worst_score;
            if worst_score > self.shared_floor.load(Ordering::Relaxed) {
                self.shared_floor.fetch_max(worst_score, Ordering::Relaxed);
            }
        }
    }

    fn scan(&mut self, (from, first, to): Segment) {
        let catalog = self.catalog;
        let names = &catalog.names;
        let rare_idx = self.rare_idx;
        let rare = self.token[rare_idx];
        let (mut position, mut row, mut start) = (from, first, from);
        let mut checks = 0u32;
        while position < to {
            let Some(offset) = memchr::memchr(rare, &names[position..to]) else {
                break;
            };
            checks = checks.wrapping_add(1);
            if checks & 63 == 0 {
                let global = self.shared_floor.load(Ordering::Relaxed);
                if global > self.floor {
                    self.floor = global;
                }
            }
            let found = position + offset;
            let row_start = if found == position {
                position
            } else {
                position + memchr::memrchr(0, &names[position..found]).map_or(0, |zero| zero + 1)
            };
            let end = catalog.row_end(found);
            let name = &names[row_start..end];
            if name.len() >= self.token.len()
                && self.max_raw - (name.len() as i32) / 4 >= self.floor
                && self.query.accepts(name)
            {
                let local = found - row_start;
                let matched = if local + (self.token.len() - rare_idx) > name.len() {
                    false
                } else if rare_idx == 0 {
                    crate::fuzzy::is_subsequence(&self.token[1..], &name[local + 1..])
                } else {
                    crate::fuzzy::is_subsequence(self.token, name)
                };
                if matched {
                    (row, _) = catalog.locate(found, row, start);
                    if !catalog.is_dirty(row) {
                        self.push_matched(name, row as u32);
                    }
                    row += 1;
                    start = end + 1;
                }
            }
            position = end + 1;
        }
    }

    fn finish(self) -> Vec<Slot> {
        let catalog = self.catalog;
        let mut ranked = self.heap.into_vec();
        ranked.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0).then_with(|| {
                let left = &catalog.entries[a.1 as usize];
                let right = &catalog.entries[b.1 as usize];
                catalog
                    .name(left)
                    .cmp(catalog.name(right))
                    .then(left.id.cmp(&right.id))
            })
        });
        ranked.into_iter().map(|(_, slot)| Slot(slot)).collect()
    }
}

impl SearchIndex {
    pub fn update(&mut self, catalog: &mut Catalog) {
        if catalog.changed.len() > DELTA_LIMIT.max(catalog.rows / 32) {
            catalog.remove_unreachable();
            *self = catalog.search_index();
            return;
        }
        if catalog.stale {
            catalog.assign_noise();
        }
        if catalog.pending.is_empty() {
            return;
        }
        if catalog.pending.len() > 32 {
            catalog.pending.sort_unstable();
            catalog.pending.dedup();
        }
        let mut pending = std::mem::take(&mut catalog.pending);
        for slot in pending.drain(..) {
            let entry = &catalog.entries[slot as usize];
            if entry.id == FREE {
                if let Some(idx) = self.delta_slot.remove(&slot) {
                    let (_, old_start, old_end) = self.delta.swap_remove(idx as usize);
                    self.delta_live_bytes = self
                        .delta_live_bytes
                        .saturating_sub((old_end - old_start) as usize);
                    if let Some(&(moved_slot, _, _)) = self.delta.get(idx as usize) {
                        self.delta_slot.insert(moved_slot, idx);
                    }
                }
            } else {
                let start = self.delta_names.len() as u32;
                fold_into(catalog.name(entry), &mut self.delta_names);
                let end = self.delta_names.len() as u32;
                let added = (end - start) as usize;
                if let Some(&idx) = self.delta_slot.get(&slot) {
                    let (_, old_start, old_end) = self.delta[idx as usize];
                    self.delta_live_bytes = self
                        .delta_live_bytes
                        .saturating_sub((old_end - old_start) as usize)
                        + added;
                    self.delta[idx as usize] = (slot, start, end);
                } else {
                    let idx = self.delta.len() as u32;
                    self.delta.push((slot, start, end));
                    self.delta_slot.insert(slot, idx);
                    self.delta_live_bytes += added;
                }
            }
        }
        catalog.pending = pending;
        if self.delta_names.len() > 64 * 1024
            && self.delta_names.len() > self.delta_live_bytes.saturating_mul(2)
        {
            let mut compacted = Vec::with_capacity(self.delta_live_bytes);
            for item in &mut self.delta {
                let start = compacted.len() as u32;
                compacted.extend_from_slice(&self.delta_names[item.1 as usize..item.2 as usize]);
                item.1 = start;
                item.2 = compacted.len() as u32;
            }
            self.delta_names = compacted;
        }
    }

    pub fn matching_ids<'a>(
        &'a self,
        catalog: &'a Catalog,
        query: &str,
    ) -> impl Iterator<Item = Slot> + 'a {
        let query = Query::parse(query);
        let pattern = query.pattern().to_owned();
        let finder = Finder::new(pattern.as_bytes()).into_owned();
        let blocked = pattern.as_bytes().contains(&0);
        let mut delta: Vec<(&[u8], u32)> = self
            .delta
            .iter()
            .map(|&(slot, start, end)| (&self.delta_names[start as usize..end as usize], slot))
            .filter(|(name, _)| !blocked && finder.find(name).is_some() && query.accepts(name))
            .collect();
        delta.sort_unstable_by(|left, right| catalog.order(*left, *right));
        let main = Scan {
            catalog,
            finder,
            position: if blocked { catalog.text } else { 0 },
            row: 0,
            start: 0,
        }
        .filter(move |&(name, slot)| query.accepts(name) && !catalog.is_dirty(slot as usize));
        Merge {
            catalog,
            main: main.peekable(),
            delta: delta.into_iter().peekable(),
        }
    }

    pub fn search(&self, catalog: &Catalog, root: &str, query: &str, limit: usize) -> Matches {
        let mut matches = Matches {
            total: 0,
            paths: Vec::new(),
        };
        for slot in self.matching_ids(catalog, query) {
            if matches.paths.len() < limit {
                let Some(path) = catalog.path(root, slot) else {
                    continue;
                };
                matches.paths.push(path);
            } else if !catalog.resolves(slot) {
                continue;
            }
            matches.total += 1;
        }
        matches
    }

    pub fn directory_scope(&self, catalog: &Catalog, parts: &[&str]) -> Scope {
        let Some(&leaf) = parts.last() else {
            return Scope::All;
        };
        if leaf.is_empty() {
            return Scope::Missing;
        }
        let folded = fold(leaf);
        let needle = folded.as_bytes();
        for &(slot, start, end) in &self.delta {
            if &self.delta_names[start as usize..end as usize] == needle
                && catalog.matches_directory(slot as usize, parts)
            {
                return Scope::Under(catalog.entries[slot as usize].id);
            }
        }
        let (mut row, mut start) = catalog.first_row_at_least(needle);
        while row < catalog.rows {
            let end = catalog.row_end(start);
            if &catalog.names[start..end] != needle {
                break;
            }
            if !catalog.is_dirty(row) && catalog.matches_directory(row, parts) {
                return Scope::Under(catalog.entries[row].id);
            }
            row += 1;
            start = end + 1;
        }
        Scope::Missing
    }

    pub fn ranked_ids(&self, catalog: &Catalog, query: &str, limit: usize) -> Vec<Slot> {
        self.ranked_ids_filtered(catalog, query, limit, Filter::default())
    }

    pub fn ranked_ids_filtered(
        &self,
        catalog: &Catalog,
        query: &str,
        limit: usize,
        filter: Filter,
    ) -> Vec<Slot> {
        if limit == 0 {
            return Vec::new();
        }
        let parsed = Query::parse(query);
        let pattern = parsed.pattern().as_bytes().to_vec();
        if pattern.contains(&0) {
            return Vec::new();
        }
        let single = pattern.len() == 1 && parsed.extensions.is_empty();
        let mut ranker = Ranker::new(catalog, &parsed, limit, filter);
        let finder = Finder::new(&pattern);
        for &(slot, start, end) in &self.delta {
            let name = &self.delta_names[start as usize..end as usize];
            if finder.find(name).is_some() {
                ranker.consider(name, slot);
            }
        }
        let mut ranges = vec![(0, 0, catalog.text)];
        if single || !parsed.text.is_empty() {
            let (low, low_start) = catalog.first_row_at_least(&pattern);
            let (high, high_start) = match successor(&pattern) {
                Some(next) => catalog.first_row_at_least(&next),
                None => (catalog.rows, catalog.text),
            };
            if parsed.text.as_bytes() == pattern.as_slice() {
                let bound = |byte: u8| {
                    let mut probe = pattern.clone();
                    probe.push(byte);
                    catalog.first_row_at_least(&probe)
                };
                let (near, near_start) = bound(b'/');
                let (under, under_start) = bound(b'_');
                let (past, past_start) = bound(b'`');
                ranker.walk((low_start, low, near_start));
                ranker.walk((under_start, under, past_start));
                let ext_chars = match parsed.extensions.as_slice() {
                    [extension] => char_mask(&[extension.as_bytes()]),
                    _ => 0,
                };
                let rest = catalog.pieces(
                    &[
                        (near_start, near, under_start),
                        (past_start, past, high_start),
                    ],
                    &[],
                    ext_chars,
                );
                ranker.sweep(&rest, 2, None);
            } else {
                ranker.walk((low_start, low, high_start));
            }
            ranges = vec![(0, 0, low_start), (high_start, high, catalog.text)];
        }
        if single || ranker.settled() {
            return ranker.finish();
        }
        let mut parts = vec![pattern.as_slice()];
        if let [extension] = parsed.extensions.as_slice() {
            parts.push(extension.as_bytes());
        }
        let pieces = catalog.pieces(&ranges, &gram_mask(&parts), char_mask(&parts));
        let tier = if parsed.text.is_empty() { 1 } else { 3 };
        ranker.sweep(&pieces, tier, Some(&finder));
        ranker.finish()
    }

    pub fn fuzzy_ids(&self, catalog: &Catalog, query: &str, limit: usize) -> Vec<Slot> {
        self.fuzzy_ids_filtered(catalog, query, limit, Filter::default())
    }

    pub fn has_exact_match(&self, catalog: &Catalog, query: &str, kind: EntryKind) -> bool {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return false;
        }
        let needle = fold(trimmed).into_bytes();
        if needle.is_empty() || needle.contains(&0) {
            return false;
        }
        for &(slot, start, end) in &self.delta {
            if &self.delta_names[start as usize..end as usize] == needle.as_slice() {
                let entry = &catalog.entries[slot as usize];
                if entry.id != FREE && kind.accepts(entry.directory) {
                    return true;
                }
            }
        }
        let (mut row, mut start) = catalog.first_row_at_least(&needle);
        while row < catalog.rows {
            let end = catalog.row_end(start);
            if &catalog.names[start..end] != needle.as_slice() {
                break;
            }
            if !catalog.is_dirty(row) {
                let entry = &catalog.entries[row];
                if entry.id != FREE && kind.accepts(entry.directory) {
                    return true;
                }
            }
            row += 1;
            start = end + 1;
        }
        false
    }

    pub fn query_filtered(
        &self,
        catalog: &Catalog,
        query: &str,
        limit: usize,
        filter: &QueryFilter,
        folder_sizes: Option<&FolderSizes>,
    ) -> Vec<Slot> {
        if limit == 0 {
            return Vec::new();
        }
        let trimmed = query.trim();
        if !trimmed.is_empty() && filter.is_plain_name() {
            return self.ranked_ids_filtered(
                catalog,
                query,
                limit,
                Filter {
                    kind: filter.kind,
                    under: filter.under,
                },
            );
        }
        let Some(matcher) = NameMatcher::new(query, filter.exact) else {
            return Vec::new();
        };
        let mut runner = QueryRunner::new(catalog, &matcher, limit, filter, folder_sizes);
        runner.run(self);
        runner.finish()
    }

    pub fn fuzzy_ids_query_filtered(
        &self,
        catalog: &Catalog,
        query: &str,
        limit: usize,
        filter: &QueryFilter,
    ) -> Vec<Slot> {
        if filter.exact
            || filter.sort != SortBy::Name
            || filter.reverse
            || filter.needs_meta()
            || query.trim().is_empty()
        {
            return Vec::new();
        }
        let raw = self.fuzzy_ids_filtered(
            catalog,
            query,
            if filter.exclude.is_empty() && filter.max_depth.is_none() && !filter.no_nested {
                limit
            } else {
                limit.saturating_mul(4).min(4096)
            },
            Filter {
                kind: filter.kind,
                under: filter.under,
            },
        );
        if filter.exclude.is_empty() && filter.max_depth.is_none() && !filter.no_nested {
            return raw;
        }
        let mut depth_cache = FastDepthMap::default();
        let mut exclude_cache = FastU32Map::default();
        let mut out = Vec::with_capacity(limit.min(raw.len()));
        for slot in raw {
            let entry = &catalog.entries[slot.0 as usize];
            if entry.id == FREE {
                continue;
            }
            if let Some(max_depth) = filter.max_depth {
                let Some(depth) = catalog.depth_under(entry.parent, filter.under, &mut depth_cache)
                else {
                    continue;
                };
                if depth > max_depth {
                    continue;
                }
            }
            if !filter.exclude.is_empty()
                && catalog.is_excluded_id(
                    entry.id,
                    entry.parent,
                    &filter.exclude,
                    &mut exclude_cache,
                )
            {
                continue;
            }
            out.push(slot);
            if out.len() == limit {
                break;
            }
        }
        out
    }

    pub fn fuzzy_ids_filtered(
        &self,
        catalog: &Catalog,
        query: &str,
        limit: usize,
        filter: Filter,
    ) -> Vec<Slot> {
        let query = Query::parse(query);
        let tokens: Vec<&[u8]> = query
            .text
            .split_whitespace()
            .filter(|token| !token.is_empty())
            .map(str::as_bytes)
            .collect();
        if tokens.len() != 1 || limit == 0 || tokens[0].len() < 2 {
            return Vec::new();
        }
        let token = tokens[0];
        let mut need_parts = vec![token];
        if let [extension] = query.extensions.as_slice() {
            need_parts.push(extension.as_bytes());
        }
        let need_chars = char_mask(&need_parts);
        let segments = catalog.char_filtered_segments(need_chars);
        let shared_floor = AtomicI32::new(i32::MIN);
        let mut fuzzer = Fuzzer::new(catalog, &query, token, limit, filter, &shared_floor);
        if !segments.is_empty() {
            let solo = Solo::enter();
            let groups = catalog.shares(&segments, solo.0, FUZZY_PARALLEL_BYTES);
            if groups.len() <= 1 {
                for &segment in groups.iter().flatten() {
                    fuzzer.scan(segment);
                }
            } else {
                let query_ref = &query;
                let floor_ref = &shared_floor;
                let results: Vec<Mutex<Option<Vec<FuzzyKey>>>> =
                    (0..groups.len()).map(|_| Mutex::new(None)).collect();
                crate::pool::run_scan(groups.len(), |w| {
                    let mut local =
                        Fuzzer::new(catalog, query_ref, token, limit, filter, floor_ref);
                    for &segment in &groups[w] {
                        local.scan(segment);
                    }
                    *results[w].lock().unwrap() = Some(local.heap.into_vec());
                });
                for slot in results {
                    if let Some(keys) = slot.into_inner().unwrap() {
                        for key in keys {
                            fuzzer.offer(key);
                        }
                    }
                }
            }
        }
        for &(slot, start, end) in &self.delta {
            fuzzer.push(&self.delta_names[start as usize..end as usize], slot, None);
        }
        fuzzer.finish()
    }
}

enum NameMatcher {
    Any,
    Exact(Vec<u8>),
    Pattern {
        parsed: Query,
        pattern: Vec<u8>,
        finder: Box<Finder<'static>>,
    },
}

impl NameMatcher {
    fn new(query: &str, exact: bool) -> Option<Self> {
        let trimmed = query.trim();
        if exact {
            if trimmed.is_empty() {
                return None;
            }
            let needle = fold(trimmed).into_bytes();
            if needle.is_empty() || needle.contains(&0) {
                return None;
            }
            return Some(Self::Exact(needle));
        }
        if trimmed.is_empty() {
            return Some(Self::Any);
        }
        let parsed = Query::parse(query);
        if parsed.text.is_empty() && parsed.extensions.is_empty() {
            return Some(Self::Any);
        }
        let pattern = parsed.pattern().as_bytes().to_vec();
        if pattern.contains(&0) {
            return None;
        }
        let finder = Box::new(Finder::new(&pattern).into_owned());
        Some(Self::Pattern {
            parsed,
            pattern,
            finder,
        })
    }

    fn matches(&self, folded: &[u8]) -> bool {
        match self {
            Self::Any => true,
            Self::Exact(needle) => folded == needle.as_slice(),
            Self::Pattern { parsed, finder, .. } => {
                parsed.accepts(folded) && finder.find(folded).is_some()
            }
        }
    }

    fn needle(&self) -> &[u8] {
        match self {
            Self::Any => b"",
            Self::Exact(needle) => needle,
            Self::Pattern { parsed, .. } => parsed.text.as_bytes(),
        }
    }
}

type MetaKey = (u64, u8, u32);
type RevNameKey = (Reverse<Box<[u8]>>, u32);

struct QueryRunner<'a> {
    catalog: &'a Catalog,
    matcher: &'a NameMatcher,
    limit: usize,
    filter: &'a QueryFilter,
    folder_sizes: Option<&'a FolderSizes>,
    name_heap: BinaryHeap<RankKey>,
    rev_name_heap: BinaryHeap<RevNameKey>,
    meta_heap: BinaryHeap<MetaKey>,
    noise_cache: FastU32Map,
    rank_depth_cache: FastU32Map,
    scope_cache: Option<BoolCache>,
    depth_cache: Option<DepthCache>,
    exclude_cache: Option<BoolCache>,
    nested_cache: Option<BoolCache>,
    scratch: Vec<u8>,
}

impl<'a> QueryRunner<'a> {
    fn new(
        catalog: &'a Catalog,
        matcher: &'a NameMatcher,
        limit: usize,
        filter: &'a QueryFilter,
        folder_sizes: Option<&'a FolderSizes>,
    ) -> Self {
        let dense = matches!(matcher, NameMatcher::Any);
        let slots_len = catalog.slots.len();
        let scope_cache = (filter.under.is_some() && filter.max_depth.is_none()).then(|| {
            if dense {
                BoolCache::Dense(RecTriCache::new(slots_len))
            } else {
                BoolCache::Sparse(FastU32Map::default())
            }
        });
        let depth_cache = filter.max_depth.is_some_and(|d| d > 1).then(|| {
            if dense {
                DepthCache::Dense(RecDepthCache::new(slots_len))
            } else {
                DepthCache::Sparse(FastDepthMap::default())
            }
        });
        let exclude_cache = (!filter.exclude.is_empty()).then(|| {
            if dense {
                BoolCache::Dense(RecTriCache::new(slots_len))
            } else {
                BoolCache::Sparse(FastU32Map::default())
            }
        });
        let nested_cache = (filter.no_nested && filter.kind.accepts(true)).then(|| {
            if dense {
                BoolCache::Dense(RecTriCache::new(slots_len))
            } else {
                BoolCache::Sparse(FastU32Map::default())
            }
        });
        Self {
            catalog,
            matcher,
            limit,
            filter,
            folder_sizes,
            name_heap: if filter.sort == SortBy::Name && !filter.reverse {
                BinaryHeap::with_capacity(limit + 1)
            } else {
                BinaryHeap::new()
            },
            rev_name_heap: if filter.sort == SortBy::Name && filter.reverse {
                BinaryHeap::with_capacity(limit + 1)
            } else {
                BinaryHeap::new()
            },
            meta_heap: if filter.sort != SortBy::Name {
                BinaryHeap::with_capacity(limit + 1)
            } else {
                BinaryHeap::new()
            },
            noise_cache: FastU32Map::default(),
            rank_depth_cache: FastU32Map::default(),
            scope_cache,
            depth_cache,
            exclude_cache,
            nested_cache,
            scratch: Vec::new(),
        }
    }

    fn entry_size(&self, pos: usize, directory: bool) -> u64 {
        if directory {
            self.folder_sizes.map_or(0, |fs| fs.get(Slot(pos as u32)))
        } else {
            self.catalog.file_size(pos)
        }
    }

    fn meta_primary(&self, pos: usize, directory: bool) -> u64 {
        match self.filter.sort {
            SortBy::Size => {
                let size = self.entry_size(pos, directory);
                if self.filter.reverse {
                    size
                } else {
                    u64::MAX - size
                }
            }
            SortBy::Modified => {
                let mtime = self.catalog.modified[pos];
                if mtime == 0 {
                    u64::MAX
                } else if self.filter.reverse {
                    u64::from(mtime)
                } else {
                    u64::from(u32::MAX - mtime)
                }
            }
            SortBy::Name => 0,
        }
    }

    fn passes_meta_bounds(&self, pos: usize, directory: bool) -> bool {
        if self.filter.modified_after.is_some() || self.filter.modified_before.is_some() {
            let mtime = self.catalog.modified[pos];
            if mtime == 0 {
                return false;
            }
            if self
                .filter
                .modified_after
                .is_some_and(|after| mtime < after)
            {
                return false;
            }
            if self
                .filter
                .modified_before
                .is_some_and(|before| mtime > before)
            {
                return false;
            }
        }
        if self.filter.min_size.is_some() || self.filter.max_size.is_some() {
            let size = self.entry_size(pos, directory);
            if self.filter.min_size.is_some_and(|min| size < min) {
                return false;
            }
            if self.filter.max_size.is_some_and(|max| size > max) {
                return false;
            }
        }
        true
    }

    fn passes_scope_and_exclude(&mut self, pos: usize) -> bool {
        let entry = &self.catalog.entries[pos];
        if let Some(max_depth) = self.filter.max_depth {
            if max_depth == 0 {
                return false;
            }
            if max_depth == 1 {
                let direct = match self.filter.under {
                    Some(target) => entry.parent == target,
                    None => is_root(entry.parent),
                };
                if !direct {
                    return false;
                }
            } else {
                let ok = match self.depth_cache.as_mut().unwrap() {
                    DepthCache::Dense(cache) => self.catalog.depth_under_rec(
                        entry.parent,
                        self.filter.under,
                        max_depth,
                        cache,
                    ),
                    DepthCache::Sparse(cache) => self
                        .catalog
                        .depth_under(entry.parent, self.filter.under, cache)
                        .is_some_and(|depth| depth <= max_depth),
                };
                if !ok {
                    return false;
                }
            }
        } else if let Some(ancestor) = self.filter.under {
            let ok = match self.scope_cache.as_mut().unwrap() {
                BoolCache::Dense(cache) => self.catalog.is_under_rec(entry.parent, ancestor, cache),
                BoolCache::Sparse(cache) => self.catalog.is_under(entry.parent, ancestor, cache),
            };
            if !ok {
                return false;
            }
        }
        if !self.filter.exclude.is_empty() {
            let blocked = match self.exclude_cache.as_mut().unwrap() {
                BoolCache::Dense(cache) => self.catalog.is_excluded_rec(
                    entry.id,
                    entry.parent,
                    &self.filter.exclude,
                    cache,
                ),
                BoolCache::Sparse(cache) => {
                    self.catalog
                        .is_excluded_id(entry.id, entry.parent, &self.filter.exclude, cache)
                }
            };
            if blocked {
                return false;
            }
        }
        true
    }

    fn dir_matches_self(&mut self, dir_pos: usize) -> bool {
        let entry = &self.catalog.entries[dir_pos];
        if entry.id == FREE || !entry.directory || !self.filter.kind.accepts(true) {
            return false;
        }
        if !matches!(self.matcher, NameMatcher::Any) {
            self.scratch.clear();
            fold_into(self.catalog.name(entry), &mut self.scratch);
            if !self.matcher.matches(&self.scratch) {
                return false;
            }
        }
        if !self.passes_meta_bounds(dir_pos, true) {
            return false;
        }
        self.passes_scope_and_exclude(dir_pos)
    }

    fn has_matching_ancestor(&mut self, mut parent: u64) -> bool {
        if !self.filter.no_nested || !self.filter.kind.accepts(true) {
            return false;
        }
        if self.filter.under == Some(parent) || parent == FREE || is_root(parent) {
            return false;
        }
        let is_dense = matches!(self.nested_cache, Some(BoolCache::Dense(_)));
        if is_dense {
            let Some(first_num) = record_number(parent) else {
                return false;
            };
            if let Some(BoolCache::Dense(cache)) = self.nested_cache.as_ref() {
                match cache.get(first_num) {
                    1 => return false,
                    2 => return self.catalog.position(parent).is_some(),
                    _ => {}
                }
            }
        }
        let mut chain = [0u32; 64];
        let mut depth = 0usize;
        let mut found = false;
        for step in 0..4096 {
            if self.filter.under == Some(parent) || parent == FREE || is_root(parent) {
                break;
            }
            if is_dense {
                let Some(num) = record_number(parent) else {
                    break;
                };
                if step > 0
                    && let Some(BoolCache::Dense(cache)) = self.nested_cache.as_ref()
                {
                    match cache.get(num) {
                        1 => break,
                        2 => {
                            found = self.catalog.position(parent).is_some();
                            break;
                        }
                        _ => {}
                    }
                }
                let Some(next) = self.catalog.position(parent) else {
                    if num < self.catalog.slots.len()
                        && self.catalog.slots[num] == 0
                        && let Some(BoolCache::Dense(cache)) = self.nested_cache.as_mut()
                    {
                        cache.set(num, 1);
                    }
                    break;
                };
                let dir = &self.catalog.entries[next];
                if !dir.directory {
                    if let Some(BoolCache::Dense(cache)) = self.nested_cache.as_mut() {
                        cache.set(num, 1);
                    }
                    break;
                }
                let next_parent = dir.parent;
                if depth < chain.len() {
                    chain[depth] = num as u32;
                    depth += 1;
                }
                if self.dir_matches_self(next) {
                    found = true;
                    break;
                }
                parent = next_parent;
            } else {
                let Some(next) = self.catalog.position(parent) else {
                    break;
                };
                let key = next as u32;
                if let Some(BoolCache::Sparse(cache)) = self.nested_cache.as_ref()
                    && let Some(&cached) = cache.get(&key)
                {
                    found = cached != 0;
                    break;
                }
                let dir = &self.catalog.entries[next];
                if !dir.directory {
                    break;
                }
                let next_parent = dir.parent;
                if depth < chain.len() {
                    chain[depth] = key;
                    depth += 1;
                }
                if self.dir_matches_self(next) {
                    found = true;
                    break;
                }
                parent = next_parent;
            }
        }
        match self.nested_cache.as_mut() {
            Some(BoolCache::Dense(cache)) => {
                let flag = if found { 2 } else { 1 };
                for &num in &chain[..depth] {
                    cache.set(num as usize, flag);
                }
            }
            Some(BoolCache::Sparse(cache)) => {
                let flag = u8::from(found);
                for &key in &chain[..depth] {
                    cache.insert(key, flag);
                }
            }
            None => {}
        }
        found
    }

    fn entry_noise(&mut self, pos: usize, name_opt: Option<&[u8]>) -> u8 {
        let catalog = self.catalog;
        let entry = &catalog.entries[pos];
        if !catalog.stale && entry.noise == 2 {
            return 2;
        }
        let leaf = match name_opt {
            Some(name) => std::str::from_utf8(name)
                .map_or(0, |folded| file_noise(folded).max(segment_noise(folded))),
            None => {
                self.scratch.clear();
                fold_into(catalog.name(entry), &mut self.scratch);
                std::str::from_utf8(&self.scratch)
                    .map_or(0, |folded| file_noise(folded).max(segment_noise(folded)))
            }
        };
        if leaf == 2 {
            return 2;
        }
        if !catalog.stale {
            return leaf.max(entry.noise);
        }
        leaf.max(catalog.dir_noise(entry.parent, &mut self.noise_cache))
    }

    fn offer_meta(&mut self, key: MetaKey) -> bool {
        if self.meta_heap.len() < self.limit {
            self.meta_heap.push(key);
            true
        } else if let Some(&worst) = self.meta_heap.peek()
            && key < worst
        {
            self.meta_heap.pop();
            self.meta_heap.push(key);
            true
        } else {
            false
        }
    }

    fn consider(&mut self, name_opt: Option<&[u8]>, slot: u32) {
        let pos = slot as usize;
        let entry = &self.catalog.entries[pos];
        if entry.id == FREE || !self.filter.kind.accepts(entry.directory) {
            return;
        }
        let directory = entry.directory;
        let parent = entry.parent;
        if let Some(name) = name_opt
            && let NameMatcher::Pattern { parsed, .. } = self.matcher
            && !parsed.accepts(name)
        {
            return;
        }
        if !self.passes_meta_bounds(pos, directory) {
            return;
        }
        if self.filter.sort != SortBy::Name {
            let primary = self.meta_primary(pos, directory);
            if self.meta_heap.len() == self.limit
                && let Some(&worst) = self.meta_heap.peek()
                && (primary, 0, 0) > worst
            {
                return;
            }
            if !self.passes_scope_and_exclude(pos) || self.has_matching_ancestor(parent) {
                return;
            }
            let noise = self.entry_noise(pos, name_opt);
            self.offer_meta((primary, noise, slot));
            return;
        }
        if self.filter.reverse {
            if !self.passes_scope_and_exclude(pos) || self.has_matching_ancestor(parent) {
                return;
            }
            let mut owned_buf = Vec::new();
            let folded: &[u8] = match name_opt {
                Some(name) => name,
                None => {
                    fold_into(
                        self.catalog.name(&self.catalog.entries[pos]),
                        &mut owned_buf,
                    );
                    &owned_buf
                }
            };
            if self.rev_name_heap.len() == self.limit
                && let Some((Reverse(worst_name), worst_slot)) = self.rev_name_heap.peek()
                && (folded < worst_name.as_ref()
                    || (folded == worst_name.as_ref() && slot > *worst_slot))
            {
                return;
            }
            let key = (Reverse(folded.to_vec().into_boxed_slice()), slot);
            if self.rev_name_heap.len() < self.limit {
                self.rev_name_heap.push(key);
            } else {
                self.rev_name_heap.pop();
                self.rev_name_heap.push(key);
            }
            return;
        }
        let mut owned_buf = Vec::new();
        let folded: &[u8] = match name_opt {
            Some(name) => name,
            None => {
                fold_into(
                    self.catalog.name(&self.catalog.entries[pos]),
                    &mut owned_buf,
                );
                &owned_buf
            }
        };
        let tier = tier_of(folded, self.matcher.needle(), directory);
        let len = folded.len().min(usize::from(u16::MAX)) as u16;
        let floor = if self.catalog.stale { 0 } else { entry.noise };
        let worst = (self.name_heap.len() == self.limit)
            .then(|| self.name_heap.peek().copied())
            .flatten();
        if worst.is_some_and(|w| (floor, tier, len) > (w.0, w.1, w.2)) {
            return;
        }
        if !self.passes_scope_and_exclude(pos) || self.has_matching_ancestor(parent) {
            return;
        }
        let Ok(folded_str) = std::str::from_utf8(folded) else {
            return;
        };
        let leaf = file_noise(folded_str).max(segment_noise(folded_str));
        let noise = if leaf == 2 || !self.catalog.stale {
            leaf.max(floor)
        } else {
            if worst.is_some_and(|w| (leaf, tier, len) > (w.0, w.1, w.2)) {
                return;
            }
            leaf.max(self.catalog.dir_noise(parent, &mut self.noise_cache))
        };
        if worst.is_some_and(|w| (noise, tier, len) > (w.0, w.1, w.2)) {
            return;
        }
        if worst.is_some_and(|w| (noise, tier, len) == (w.0, w.1, w.2) && w.3 == 0)
            && !is_root(parent)
        {
            return;
        }
        let depth = self.catalog.dir_depth(parent, &mut self.rank_depth_cache);
        let modified = self.catalog.effective_modified(pos);
        let key = (noise, tier, len, depth, Reverse(modified), slot);
        if self.name_heap.len() < self.limit {
            self.name_heap.push(key);
        } else if let Some(&worst) = self.name_heap.peek()
            && key < worst
        {
            self.name_heap.pop();
            self.name_heap.push(key);
        }
    }

    fn scan_segment(&mut self, finder: &Finder<'_>, (from, first, to): Segment) {
        let catalog = self.catalog;
        let names = &catalog.names;
        let parsed = match self.matcher {
            NameMatcher::Pattern { parsed, .. } => Some(parsed),
            _ => None,
        };
        let (mut position, mut row, mut start) = (from, first, from);
        while position < to {
            let Some(offset) = finder.find(&names[position..to]) else {
                break;
            };
            let found = position + offset;
            let row_start = if found == position {
                position
            } else {
                position + memchr::memrchr(0, &names[position..found]).map_or(0, |zero| zero + 1)
            };
            let end = catalog.row_end(found);
            let name = &names[row_start..end];
            if parsed.is_none_or(|query| query.accepts(name)) {
                (row, _) = catalog.locate(found, row, start);
                if !catalog.is_dirty(row) {
                    self.consider(Some(name), row as u32);
                }
                row += 1;
                start = end + 1;
            }
            position = end + 1;
        }
    }

    fn walk_segment(&mut self, (from, first, to): Segment) {
        let catalog = self.catalog;
        let names = &catalog.names;
        let (mut row, mut start) = (first, from);
        while start < to {
            let end = catalog.row_end(start);
            if !catalog.is_dirty(row) {
                self.consider(Some(&names[start..end]), row as u32);
            }
            row += 1;
            start = end + 1;
        }
    }

    fn run_any_folders_with_sizes(&mut self, fs: &FolderSizes) {
        const CHUNK: usize = 256;
        const PHASES: usize = 61;
        let catalog = self.catalog;
        if self.filter.sort == SortBy::Size && !self.filter.reverse {
            let min_size = self.filter.min_size.unwrap_or(0);
            let max_size = self.filter.max_size;
            let after = self.filter.modified_after;
            let before = self.filter.modified_before;
            let has_time = after.is_some() || before.is_some();
            let mut threshold = min_size;
            let len = fs.dir_pos.len();
            let num_chunks = len.div_ceil(CHUNK);
            for phase in 0..PHASES.min(num_chunks) {
                let mut chunk = phase;
                while chunk < num_chunks {
                    let start = chunk * CHUNK;
                    let end = (start + CHUNK).min(len);
                    for i in start..end {
                        let bytes = fs.dir_bytes[i];
                        if bytes < threshold || max_size.is_some_and(|max| bytes > max) {
                            continue;
                        }
                        let slot = fs.dir_pos[i];
                        let pos = slot as usize;
                        if has_time {
                            let mtime = catalog.modified[pos];
                            if mtime == 0
                                || after.is_some_and(|a| mtime < a)
                                || before.is_some_and(|b| mtime > b)
                            {
                                continue;
                            }
                        }
                        let parent = catalog.entries[pos].parent;
                        if !self.passes_scope_and_exclude(pos) || self.has_matching_ancestor(parent)
                        {
                            continue;
                        }
                        let primary = u64::MAX - bytes;
                        let noise = self.entry_noise(pos, None);
                        if self.offer_meta((primary, noise, slot))
                            && self.meta_heap.len() == self.limit
                            && let Some(&worst) = self.meta_heap.peek()
                        {
                            threshold = (u64::MAX - worst.0).max(min_size);
                        }
                    }
                    chunk += PHASES;
                }
            }
        } else {
            for &slot in &fs.dir_pos {
                self.consider(None, slot);
            }
        }
    }

    fn run_any_files_by_size_desc(&mut self) {
        const CHUNK: usize = 256;
        const PHASES: usize = 61;
        let catalog = self.catalog;
        let min_size = self.filter.min_size.unwrap_or(0);
        let min_raw = min_size.min(u64::from(LARGE_SIZE)) as u32;
        let max_size = self.filter.max_size;
        let after = self.filter.modified_after;
        let before = self.filter.modified_before;
        let has_time = after.is_some() || before.is_some();
        let mut threshold_u32 = min_raw;
        let len = catalog.sizes.len();
        let num_chunks = len.div_ceil(CHUNK);
        for phase in 0..PHASES.min(num_chunks) {
            let mut chunk = phase;
            while chunk < num_chunks {
                let start = chunk * CHUNK;
                let end = (start + CHUNK).min(len);
                for pos in start..end {
                    let raw_size = catalog.sizes[pos];
                    if raw_size < threshold_u32 {
                        continue;
                    }
                    if raw_size < LARGE_SIZE
                        && max_size.is_some_and(|max| u64::from(raw_size) > max)
                    {
                        continue;
                    }
                    if has_time {
                        let mtime = catalog.modified[pos];
                        if mtime == 0
                            || after.is_some_and(|a| mtime < a)
                            || before.is_some_and(|b| mtime > b)
                        {
                            continue;
                        }
                    }
                    let entry = &catalog.entries[pos];
                    if entry.id == FREE || entry.directory {
                        continue;
                    }
                    let size = if raw_size == LARGE_SIZE {
                        let exact = catalog.file_size(pos);
                        if exact < min_size || max_size.is_some_and(|max| exact > max) {
                            continue;
                        }
                        exact
                    } else {
                        u64::from(raw_size)
                    };
                    let primary = u64::MAX - size;
                    if self.meta_heap.len() == self.limit
                        && let Some(&worst) = self.meta_heap.peek()
                        && (primary, 0, 0) > worst
                    {
                        continue;
                    }
                    let parent = entry.parent;
                    if !self.passes_scope_and_exclude(pos) || self.has_matching_ancestor(parent) {
                        continue;
                    }
                    let noise = self.entry_noise(pos, None);
                    if self.offer_meta((primary, noise, pos as u32))
                        && self.meta_heap.len() == self.limit
                        && let Some(&worst) = self.meta_heap.peek()
                    {
                        let min_kept = u64::MAX - worst.0;
                        threshold_u32 = (min_kept.min(u64::from(LARGE_SIZE)) as u32).max(min_raw);
                    }
                }
                chunk += PHASES;
            }
        }
    }

    fn run_any_by_modified_desc(&mut self) {
        const CHUNK: usize = 256;
        const PHASES: usize = 61;
        let catalog = self.catalog;
        let after = self.filter.modified_after;
        let before = self.filter.modified_before;
        let mut threshold_mtime = after.unwrap_or(0);
        let len = catalog.modified.len();
        let num_chunks = len.div_ceil(CHUNK);
        for phase in 0..PHASES.min(num_chunks) {
            let mut chunk = phase;
            while chunk < num_chunks {
                let start = chunk * CHUNK;
                let end = (start + CHUNK).min(len);
                for (offset, &mtime) in catalog.modified[start..end].iter().enumerate() {
                    let pos = start + offset;
                    if mtime < threshold_mtime {
                        continue;
                    }
                    if mtime == 0 && (after.is_some() || before.is_some()) {
                        continue;
                    }
                    if before.is_some_and(|b| mtime > b) {
                        continue;
                    }
                    self.consider(None, pos as u32);
                    if self.meta_heap.len() == self.limit
                        && let Some(&worst) = self.meta_heap.peek()
                        && worst.0 < u64::MAX
                    {
                        let min_mtime = u32::MAX - (worst.0 as u32);
                        threshold_mtime = min_mtime.max(after.unwrap_or(0));
                    }
                }
                chunk += PHASES;
            }
        }
    }

    fn run(&mut self, index: &SearchIndex) {
        let catalog = self.catalog;
        match self.matcher {
            NameMatcher::Any => {
                if self.filter.kind == EntryKind::Folders
                    && let Some(fs) = self.folder_sizes
                {
                    self.run_any_folders_with_sizes(fs);
                } else if self.filter.kind == EntryKind::Files
                    && self.filter.sort == SortBy::Size
                    && !self.filter.reverse
                {
                    self.run_any_files_by_size_desc();
                } else if self.filter.sort == SortBy::Modified && !self.filter.reverse {
                    self.run_any_by_modified_desc();
                } else {
                    for pos in 0..catalog.entries.len() {
                        self.consider(None, pos as u32);
                    }
                }
            }
            NameMatcher::Exact(needle) => {
                for &(slot, start, end) in &index.delta {
                    let name = &index.delta_names[start as usize..end as usize];
                    if name == needle.as_slice() {
                        self.consider(Some(name), slot);
                    }
                }
                let (mut row, mut start) = catalog.first_row_at_least(needle);
                while row < catalog.rows {
                    let end = catalog.row_end(start);
                    let name = &catalog.names[start..end];
                    if name != needle.as_slice() {
                        break;
                    }
                    if !catalog.is_dirty(row) {
                        self.consider(Some(name), row as u32);
                    }
                    row += 1;
                    start = end + 1;
                }
            }
            NameMatcher::Pattern {
                parsed,
                pattern,
                finder,
            } => {
                let single = pattern.len() == 1 && parsed.extensions.is_empty();
                for &(slot, start, end) in &index.delta {
                    let name = &index.delta_names[start as usize..end as usize];
                    if finder.find(name).is_some() {
                        self.consider(Some(name), slot);
                    }
                }
                if single {
                    let (low, low_start) = catalog.first_row_at_least(pattern);
                    let (high, high_start) = match successor(pattern) {
                        Some(next) => catalog.first_row_at_least(&next),
                        None => (catalog.rows, catalog.text),
                    };
                    let _ = high;
                    self.walk_segment((low_start, low, high_start));
                    return;
                }
                let mut parts = vec![pattern.as_slice()];
                if let [extension] = parsed.extensions.as_slice() {
                    parts.push(extension.as_bytes());
                }
                let pieces = catalog.pieces(
                    &[(0, 0, catalog.text)],
                    &gram_mask(&parts),
                    char_mask(&parts),
                );
                for &(_, segment) in &pieces {
                    self.scan_segment(finder, segment);
                }
            }
        }
    }

    fn finish(self) -> Vec<Slot> {
        let catalog = self.catalog;
        if self.filter.sort != SortBy::Name {
            let mut ranked = self.meta_heap.into_vec();
            ranked.sort_unstable_by(|a, b| {
                (a.0, a.1).cmp(&(b.0, b.1)).then_with(|| {
                    let left = &catalog.entries[a.2 as usize];
                    let right = &catalog.entries[b.2 as usize];
                    catalog
                        .name(left)
                        .cmp(catalog.name(right))
                        .then(left.id.cmp(&right.id))
                })
            });
            return ranked.into_iter().map(|(_, _, slot)| Slot(slot)).collect();
        }
        if self.filter.reverse {
            let mut ranked = self.rev_name_heap.into_vec();
            ranked.sort_unstable_by(|a, b| {
                b.0.0.cmp(&a.0.0).then_with(|| {
                    let left = &catalog.entries[a.1 as usize];
                    let right = &catalog.entries[b.1 as usize];
                    catalog
                        .name(right)
                        .cmp(catalog.name(left))
                        .then(left.id.cmp(&right.id))
                })
            });
            return ranked.into_iter().map(|(_, slot)| Slot(slot)).collect();
        }
        let mut ranked = self.name_heap.into_vec();
        ranked.sort_unstable_by(|a, b| {
            (a.0, a.1, a.2, a.3)
                .cmp(&(b.0, b.1, b.2, b.3))
                .then_with(|| {
                    let left = &catalog.entries[a.5 as usize];
                    let right = &catalog.entries[b.5 as usize];
                    catalog
                        .name(left)
                        .cmp(catalog.name(right))
                        .then_with(|| a.4.cmp(&b.4))
                        .then(left.id.cmp(&right.id))
                })
        });
        ranked
            .into_iter()
            .map(|(_, _, _, _, _, slot)| Slot(slot))
            .collect()
    }
}

struct Scan<'a> {
    catalog: &'a Catalog,
    finder: Finder<'static>,
    position: usize,
    row: usize,
    start: usize,
}

impl<'a> Iterator for Scan<'a> {
    type Item = (&'a [u8], u32);

    fn next(&mut self) -> Option<Self::Item> {
        let catalog: &'a Catalog = self.catalog;
        let names = &catalog.names;
        if self.position >= catalog.text {
            return None;
        }
        let found = self.position + self.finder.find(&names[self.position..catalog.text])?;
        let (row, start) = catalog.locate(found, self.row, self.start);
        let end = catalog.row_end(found);
        self.row = row + 1;
        self.start = end + 1;
        self.position = end + 1;
        Some((&names[start..end], row as u32))
    }
}

struct Merge<'a, M: Iterator<Item = (&'a [u8], u32)>> {
    catalog: &'a Catalog,
    main: std::iter::Peekable<M>,
    delta: std::iter::Peekable<std::vec::IntoIter<(&'a [u8], u32)>>,
}

impl<'a, M: Iterator<Item = (&'a [u8], u32)>> Iterator for Merge<'a, M> {
    type Item = Slot;

    fn next(&mut self) -> Option<Slot> {
        let take_delta = match (self.main.peek(), self.delta.peek()) {
            (None, None) => return None,
            (Some(_), None) => false,
            (None, Some(_)) => true,
            (Some(&main), Some(&delta)) => self.catalog.order(delta, main).is_lt(),
        };
        let next = if take_delta {
            self.delta.next()
        } else {
            self.main.next()
        };
        next.map(|(_, slot)| Slot(slot))
    }
}

fn read_array<const SIZE: usize>(reader: &mut impl Read) -> io::Result<[u8; SIZE]> {
    let mut bytes = [0; SIZE];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub fn invalid_data() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Dữ liệu chỉ mục hoặc nhật ký không hợp lệ",
    )
}

pub fn validate_name(name: &[u16]) -> io::Result<()> {
    if name.is_empty()
        || name.len() > 255
        || name == [46]
        || name == [46, 46]
        || name.iter().any(|unit| matches!(unit, 0 | 47 | 58 | 92))
    {
        return Err(invalid_data());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: u64, parent: u64, directory: bool, name: &str, reason: u32) -> Record {
        Record {
            id,
            parent,
            reason,
            directory,
            name: name.encode_utf16().collect(),
            size: 0,
            modified: 0,
        }
    }

    fn record_meta(
        id: u64,
        parent: u64,
        directory: bool,
        name: &str,
        size: u64,
        modified: u32,
    ) -> Record {
        Record {
            id,
            parent,
            reason: 0,
            directory,
            name: name.encode_utf16().collect(),
            size,
            modified,
        }
    }

    #[test]
    fn limits_returned_paths_but_counts_all_accent_insensitive_matches() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(21, 5, false, "Đồ đạc.txt", 0));
        catalog.insert(record(22, 5, false, "a-do.txt", 0));
        catalog.insert(record(23, 5, false, "z-do.txt", 0));
        catalog.insert(record(24, 5, true, "elsewhere", 0));

        let matches = full(&mut catalog, "D:\\", "ĐỒ", 2);

        assert_eq!(matches.total, 3);
        assert_eq!(
            matches.paths,
            [
                PathBuf::from(r"D:\a-do.txt"),
                PathBuf::from(r"D:\Đồ đạc.txt")
            ]
        );
    }

    #[test]
    fn parses_extensions_out_of_the_query() {
        let query = Query::parse("Báo cáo .PDF *.docx .pdf");
        assert_eq!(query.text, "bao cao");
        assert_eq!(query.extensions, [".pdf", ".docx"]);
        assert_eq!(Query::parse("a  b").text, "a  b");
        assert!(Query::parse("v1.2 ...").extensions.is_empty());
    }

    #[test]
    fn filters_matches_by_extension_with_or_without_name_text() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(21, 5, false, "Báo cáo.pdf", 0));
        catalog.insert(record(22, 5, false, "Báo cáo.docx", 0));
        catalog.insert(record(23, 5, false, "notes.pdf", 0));
        catalog.insert(record(24, 5, true, "báo cáo.pdf.d", 0));

        let named = full(&mut catalog, "D:\\", "báo cáo .pdf", 20);
        assert_eq!(named.paths, [PathBuf::from(r"D:\Báo cáo.pdf")]);
        let only = full(&mut catalog, "D:\\", ".pdf", 20);
        assert_eq!(only.total, 2);
        let several = full(&mut catalog, "D:\\", "cáo .pdf .docx", 20);
        assert_eq!(several.total, 2);
    }

    #[test]
    fn resolves_children_after_renaming_a_parent_and_removing_a_file() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(21, 5, true, "first", 0));
        catalog.insert(record(22, 21, false, "file.txt", 0));
        catalog.apply(record(21, 5, true, "first", RENAME_OLD_NAME));
        catalog.apply(record(21, 5, true, "second", RENAME_NEW_NAME));
        let renamed = full(&mut catalog, "D:\\", "file", 20);
        assert_eq!(renamed.paths, [PathBuf::from(r"D:\second\file.txt")]);

        catalog.apply(record(22, 5, false, "file.txt", RENAME_NEW_NAME));
        let moved = full(&mut catalog, "D:\\", "file", 20);
        assert_eq!(moved.paths, [PathBuf::from(r"D:\file.txt")]);

        catalog.apply(record(22, 5, false, "file.txt", FILE_DELETE));
        assert_eq!(full(&mut catalog, "D:\\", "file", 20).total, 0);
    }

    #[test]
    fn keeps_names_with_unpaired_surrogates_and_supplementary_characters() {
        let names: [&[u16]; 3] = [&[0xD800, 0x61], &[0x61, 0xDC00], &[0xD83D, 0xDE00, 0xE9]];
        for name in names {
            let mut bytes = Vec::new();
            encode(name, &mut bytes);
            assert_eq!(decode(&bytes), name);
        }
    }

    #[test]
    fn orders_equal_folded_names_by_original_utf16_units() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(21, 5, false, "x\u{FF21}", 0));
        catalog.insert(record(22, 5, false, "x\u{1F600}", 0));
        catalog.insert(record(23, 5, false, "X\u{FF21}", 0));
        let index = catalog.search_index();
        let ids: Vec<u64> = index
            .matching_ids(&catalog, "x")
            .map(|slot| catalog.path_components(slot).unwrap()[0].id)
            .collect();
        assert_eq!(ids, [23, 21, 22]);
    }

    #[test]
    fn replaces_a_reused_record_and_drops_orphans() {
        let mut catalog = Catalog::new(1, 0);
        let reused = (1 << 48) | 22;
        catalog.insert(record(21, 5, true, "folder", 0));
        catalog.insert(record(22, 21, false, "old.txt", 0));
        catalog.insert(record(23, 99, false, "orphan.txt", 0));
        catalog.insert(record(24, 23, true, "loop", 0));
        catalog.insert(record(reused, 21, false, "new.txt", 0));
        assert!(!catalog.apply(record(22, 21, false, "old.txt", FILE_DELETE)));
        catalog.remove_unreachable();
        assert_eq!(catalog.counts(), (1, 1));
        let found = full(&mut catalog, "D:\\", "txt", 20);
        assert_eq!(found.paths, [PathBuf::from(r"D:\folder\new.txt")]);
    }

    #[test]
    fn sorted_snapshot_is_searchable_before_and_after_journal_replay() {
        let mut catalog = Catalog::new(23, 1500);
        catalog.insert(record(20, 5, true, "Đồ án", 0));
        for id in 21..350 {
            catalog.insert(record_meta(
                id,
                20,
                false,
                &format!("Report_{id}.txt"),
                id,
                12,
            ));
        }
        catalog.insert_link(record(22, 5, false, "Tài liệu.txt", 0));
        catalog.insert(record_meta(400, 20, false, "large.zip", 9 << 30, 54));
        catalog.mark_meta_stale(22);
        catalog.mark_meta_stale(280);
        catalog.set_has_mft_meta(false);
        catalog.remove_unreachable();
        let path = std::env::temp_dir().join(format!("gonavo-ready-{}.bin", std::process::id()));
        catalog.store(&path).unwrap();
        let mut loaded = Catalog::read(std::fs::File::open(&path).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(loaded.settled && loaded.changed.is_empty());
        assert_eq!(loaded.names, catalog.names);
        assert_eq!(loaded.marks, catalog.marks);
        assert_eq!(loaded.grams, catalog.grams);
        assert_eq!(loaded.stale_meta_count(), 2);
        assert!(loaded.is_meta_stale(22) && loaded.is_meta_stale(280));
        assert!(!loaded.has_mft_meta());
        assert!(loaded.is_multi_link(22));
        assert_eq!(
            loaded.entry_meta(loaded.slot_of_id(400).unwrap()),
            Some((false, 9 << 30, 54))
        );
        let mut index = loaded.search_index();
        assert_eq!(
            index.search(&loaded, "D:\\", "tai lieu", 1).paths,
            [PathBuf::from(r"D:\Tài liệu.txt")]
        );
        for item in [
            record(23, 20, false, "bản mới.txt", RENAME_NEW_NAME),
            record(24, 20, false, "Report_24.txt", FILE_DELETE),
            record(900, 20, false, "mới.csv", FILE_CREATE),
        ] {
            assert!(loaded.apply(item));
        }
        index.update(&mut loaded);
        assert_eq!(index.search(&loaded, "D:\\", "moi", 5).total, 2);
        assert_eq!(index.search(&loaded, "D:\\", "report_23.txt", 5).total, 0);
        assert_eq!(index.search(&loaded, "D:\\", "report_24.txt", 5).total, 0);
    }

    #[test]
    fn snapshot_rejects_damage_and_an_expired_checkpoint() {
        let path = std::env::temp_dir().join(format!("gonavo-check-{}.bin", std::process::id()));
        let mut catalog = Catalog::new(9, 12);
        catalog.insert(record(20, 5, false, "document.docx", 0));
        catalog.remove_unreachable();
        catalog.store(&path).unwrap();
        let open = || std::fs::File::open(&path).unwrap();
        assert!(Catalog::read_if_current(open(), |c| c.cursor > 12).is_err());
        let original = std::fs::read(&path).unwrap();
        for at in [0, 8, SNAPSHOT_HEADER + 16, original.len() - 1] {
            let mut bytes = original.clone();
            bytes[at] ^= 1;
            std::fs::write(&path, bytes).unwrap();
            assert!(Catalog::read(open()).is_err());
        }
        std::fs::write(&path, &original[..original.len() - 5]).unwrap();
        assert!(Catalog::read(open()).is_err());
        catalog.store(&path).unwrap();
        assert_eq!(Catalog::read(open()).unwrap().counts(), (1, 0));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn writes_and_reads_the_same_catalog() {
        let mut catalog = Catalog::new(7, 42);
        catalog.insert(record_meta(21, 5, true, "Thư mục", 0, 1_790_000_000));
        catalog.insert(record_meta(
            22,
            21,
            false,
            "Đồ án.docx",
            4_294_967_500,
            1_796_688_000,
        ));
        let path = std::env::temp_dir().join(format!("gonavo-catalog-{}.bin", std::process::id()));
        catalog
            .write(&std::fs::File::create(&path).unwrap())
            .unwrap();
        let mut loaded = Catalog::read(std::fs::File::open(&path).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            (loaded.journal_id, loaded.cursor, loaded.counts()),
            (7, 42, (1, 1))
        );
        let index = loaded.search_index();
        let found = index.search(&loaded, "D:\\", "do an", 20);
        assert_eq!(found.paths, [PathBuf::from(r"D:\Thư mục\Đồ án.docx")]);
        let file_slot = loaded.slot_of_id(22).unwrap();
        assert_eq!(
            loaded.entry_meta(file_slot),
            Some((false, 4_294_967_500, 1_796_688_000))
        );
        let dir_slot = loaded.slot_of_id(21).unwrap();
        assert_eq!(loaded.entry_meta(dir_slot), Some((true, 0, 1_790_000_000)));
    }

    fn full(catalog: &mut Catalog, root: &str, query: &str, limit: usize) -> Matches {
        let index = catalog.search_index();
        index.search(catalog, root, query, limit)
    }

    #[test]
    fn incremental_updates_match_a_full_rebuild() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(21, 5, true, "Dự án", 0));
        for id in 22..60 {
            catalog.insert(record(id, 21, false, &format!("tệp {id}.txt"), 0));
        }
        let mut index = catalog.search_index();
        catalog.apply(record(22, 21, false, "tệp 22.txt", FILE_DELETE));
        catalog.apply(record(23, 5, false, "Ảnh tệp.png", RENAME_NEW_NAME));
        catalog.apply(record(70, 21, false, "aa tệp mới.txt", FILE_CREATE));
        catalog.apply(record(71, 21, false, "zz tệp mới.txt", FILE_CREATE));
        catalog.apply(record(21, 5, true, "Đổi tên", RENAME_NEW_NAME));
        index.update(&mut catalog);
        let incremental = index.search(&catalog, "D:\\", "tep", 100);
        let rebuilt = full(&mut catalog, "D:\\", "tep", 100);
        assert_eq!(incremental.total, 39);
        assert_eq!(incremental.paths, rebuilt.paths);
        assert_eq!(
            incremental.paths[0],
            PathBuf::from(r"D:\Đổi tên\aa tệp mới.txt")
        );
        assert!(
            !incremental
                .paths
                .contains(&PathBuf::from(r"D:\Dự án\tệp 22.txt"))
        );
    }

    #[test]
    fn skips_entries_whose_parent_was_removed_before_a_rebuild() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(21, 5, true, "folder", 0));
        catalog.insert(record(22, 21, false, "inside.txt", 0));
        let mut index = catalog.search_index();
        catalog.apply(record(21, 5, true, "folder", FILE_DELETE));
        index.update(&mut catalog);
        assert_eq!(index.search(&catalog, "D:\\", "inside", 20).total, 0);
    }

    #[test]
    fn finds_names_at_row_boundaries_without_crossing_them() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(21, 5, false, "ab", 0));
        catalog.insert(record(22, 5, false, "cd", 0));
        catalog.insert(record(23, 5, false, "abcd", 0));
        assert_eq!(
            full(&mut catalog, "D:\\", "bc", 20).paths,
            [PathBuf::from(r"D:\abcd")]
        );
        assert_eq!(full(&mut catalog, "D:\\", "d", 20).total, 2);
        assert_eq!(full(&mut catalog, "D:\\", "a", 20).total, 2);
    }

    #[test]
    fn indexes_searches_updates_and_persists_hard_links() {
        let mut catalog = Catalog::new(3, 99);
        catalog.insert_link(record(20, 5, true, "release", 0));
        catalog.insert_link(record(21, 20, true, "deps", 0));
        catalog.insert_link(record(30, 21, false, "my_tool.exe", 0));
        catalog.insert_link(record(30, 20, false, "my-tool.exe", 0));
        catalog.insert_link(record(30, 20, false, "my-tool.exe", 0));
        catalog.remove_unreachable();
        assert_eq!(catalog.counts(), (2, 2));
        assert!(catalog.is_multi_link(30));

        let mut index = catalog.search_index();
        assert_eq!(
            index.search(&catalog, "D:\\", "my-tool.exe", 20).paths,
            [PathBuf::from(r"D:\release\my-tool.exe")]
        );
        assert_eq!(
            index.search(&catalog, "D:\\", "my_tool.exe", 20).paths,
            [PathBuf::from(r"D:\release\deps\my_tool.exe")]
        );

        let path = std::env::temp_dir().join(format!("gonavo-hardlink-{}.bin", std::process::id()));
        catalog
            .write(&std::fs::File::create(&path).unwrap())
            .unwrap();
        let mut loaded = Catalog::read(std::fs::File::open(&path).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(loaded.counts(), (2, 2));
        assert_eq!(
            full(&mut loaded, "D:\\", "my-tool.exe", 20).paths,
            [PathBuf::from(r"D:\release\my-tool.exe")]
        );

        assert!(!catalog.replace_links(
            30,
            vec![
                record(30, 20, false, "my-tool.exe", 0),
                record(30, 21, false, "my_tool.exe", 0),
            ],
        ));
        assert!(catalog.replace_links(30, vec![record(30, 20, false, "my-tool.exe", 0)]));
        assert!(!catalog.is_multi_link(30));
        index.update(&mut catalog);
        assert_eq!(index.search(&catalog, "D:\\", "my_tool.exe", 20).total, 0);
        assert_eq!(
            index.search(&catalog, "D:\\", "my-tool.exe", 20).paths,
            [PathBuf::from(r"D:\release\my-tool.exe")]
        );
    }

    #[test]
    fn fuzzy_ids_ranks_boundary_abbreviations_and_respects_extensions() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(20, 5, false, "my-tool.exe", 0));
        catalog.insert(record(21, 5, false, "memory_total_extra_data.txt", 0));
        catalog.insert(record(22, 5, false, "my-tool.pdf", 0));
        let index = catalog.search_index();
        let fuzzy: Vec<PathBuf> = index
            .fuzzy_ids(&catalog, "mtexe", 10)
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(fuzzy[0], PathBuf::from(r"D:\my-tool.exe"));

        let filtered: Vec<PathBuf> = index
            .fuzzy_ids(&catalog, "mtl .pdf", 10)
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(filtered, [PathBuf::from(r"D:\my-tool.pdf")]);
    }

    #[test]
    fn ranked_ids_puts_clean_stem_match_ahead_of_fingerprint_and_crash_noise() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(20, 5, true, "release", 0));
        catalog.insert(record(21, 5, true, ".fingerprint", 0));
        catalog.insert(record(22, 5, true, "ReportArchive", 0));
        for index in 0..25u64 {
            catalog.insert(record(
                30 + index,
                21,
                true,
                &format!("my-tool-350c12714ec5bb{:02x}", index),
                0,
            ));
        }
        catalog.insert(record(90, 22, true, "AppCrash_my-tool.e_abcd", 0));
        catalog.insert(record(91, 20, false, "my-tool.exe", 0));
        let index = catalog.search_index();
        let top: Vec<PathBuf> = index
            .ranked_ids(&catalog, "my-tool", 5)
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(top[0], PathBuf::from(r"D:\release\my-tool.exe"));
    }

    #[test]
    fn single_char_ranked_ids_uses_prefix_and_multiword_skips_fuzzy() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(20, 5, false, "alpha.txt", 0));
        catalog.insert(record(21, 5, false, "beta.txt", 0));
        catalog.insert(record(22, 5, false, "catalog.txt", 0));
        let index = catalog.search_index();
        let single: Vec<PathBuf> = index
            .ranked_ids(&catalog, "a", 5)
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(single, [PathBuf::from(r"D:\alpha.txt")]);
        assert!(index.fuzzy_ids(&catalog, "bao cao", 5).is_empty());
    }

    #[test]
    fn stored_noise_follows_directory_renames_moves_and_new_files() {
        fn ranked(catalog: &Catalog, index: &SearchIndex) -> Vec<PathBuf> {
            index
                .ranked_ids(catalog, "notes", 5)
                .into_iter()
                .filter_map(|slot| catalog.path("D:\\", slot))
                .collect()
        }
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(20, 5, true, "projects", 0));
        catalog.insert(record(21, 5, true, "temp", 0));
        catalog.insert(record(22, 20, true, "draft", 0));
        catalog.insert(record(23, 22, false, "notes.txt", 0));
        catalog.insert(record(24, 21, false, "notes.md", 0));
        let mut index = catalog.search_index();
        assert_eq!(
            ranked(&catalog, &index),
            [
                PathBuf::from(r"D:\projects\draft\notes.txt"),
                PathBuf::from(r"D:\temp\notes.md"),
            ]
        );
        assert!(catalog.apply(record(20, 5, true, "tmp", RENAME_NEW_NAME)));
        index.update(&mut catalog);
        assert_eq!(
            ranked(&catalog, &index),
            [
                PathBuf::from(r"D:\temp\notes.md"),
                PathBuf::from(r"D:\tmp\draft\notes.txt"),
            ]
        );
        assert!(catalog.apply(record(22, 5, true, "draft", RENAME_NEW_NAME)));
        assert!(catalog.apply(record(25, 20, false, "notes", FILE_CREATE)));
        index.update(&mut catalog);
        assert_eq!(
            ranked(&catalog, &index),
            [
                PathBuf::from(r"D:\draft\notes.txt"),
                PathBuf::from(r"D:\tmp\notes"),
                PathBuf::from(r"D:\temp\notes.md"),
            ]
        );
    }

    #[test]
    fn shrunk_catalog_grows_in_small_steps() {
        let mut catalog = Catalog::new(1, 0);
        for index in 0..4096u64 {
            catalog.insert(record(
                20 + index,
                5,
                false,
                &format!("file {index}.txt"),
                0,
            ));
        }
        catalog.shrink_to_fit();
        catalog.insert(record(9000, 5, false, "late.txt", FILE_CREATE));
        assert!(catalog.entries.capacity() < catalog.entries.len() * 5 / 4);
        assert!(catalog.names.capacity() < catalog.names.len() * 5 / 4);
        let index = catalog.search_index();
        assert!(catalog.entries.capacity() <= catalog.entries.len() + 1024);
        assert_eq!(index.ranked_ids(&catalog, "late", 5).len(), 1);
    }

    #[test]
    fn directory_scope_resolves_nested_renamed_and_accented_folders() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(20, 5, true, "Projects", 0));
        catalog.insert(record(21, 20, true, "gonavo", 0));
        catalog.insert(record(22, 5, true, "backup", 0));
        catalog.insert(record(23, 22, true, "Projects", 0));
        catalog.insert(record(24, 23, true, "gonavo", 0));
        catalog.insert(record(25, 5, true, "Báo", 0));
        catalog.insert(record(26, 5, true, "Bao", 0));
        catalog.insert(record(27, 21, false, "gonavo", 0));
        let mut index = catalog.search_index();

        assert_eq!(index.directory_scope(&catalog, &[]), Scope::All);
        assert_eq!(
            index.directory_scope(&catalog, &["projects", "GONAVO"]),
            Scope::Under(21)
        );
        assert_eq!(
            index.directory_scope(&catalog, &["backup", "Projects", "gonavo"]),
            Scope::Under(24)
        );
        assert_eq!(index.directory_scope(&catalog, &["gonavo"]), Scope::Missing);
        assert_eq!(index.directory_scope(&catalog, &["Báo"]), Scope::Under(25));
        assert_eq!(index.directory_scope(&catalog, &["Bao"]), Scope::Under(26));
        assert_eq!(
            index.directory_scope(&catalog, &["Projects", "gonavo", "gonavo"]),
            Scope::Missing
        );

        assert!(catalog.apply(record(28, 21, true, "src", FILE_CREATE)));
        index.update(&mut catalog);
        assert_eq!(
            index.directory_scope(&catalog, &["Projects", "gonavo", "src"]),
            Scope::Under(28)
        );
    }

    #[test]
    fn ranked_ids_filtered_scopes_by_directory_and_entry_kind() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(20, 5, true, "Projects", 0));
        catalog.insert(record(21, 20, true, "gonavo", 0));
        catalog.insert(record(22, 21, true, "src", 0));
        catalog.insert(record(23, 22, false, "main.rs", 0));
        catalog.insert(record(24, 21, true, "main", 0));
        catalog.insert(record(25, 20, true, "other", 0));
        for i in 0..30u64 {
            catalog.insert(record(100 + i, 25, false, &format!("a{i:02}.rs"), 0));
        }
        catalog.insert(record(26, 25, false, "main.rs", 0));
        let index = catalog.search_index();

        let gonavo_scope = match index.directory_scope(&catalog, &["Projects", "gonavo"]) {
            Scope::Under(id) => Some(id),
            other => panic!("expected Scope::Under, got {other:?}"),
        };
        let scoped_files: Vec<PathBuf> = index
            .ranked_ids_filtered(
                &catalog,
                "main",
                10,
                Filter {
                    kind: EntryKind::Files,
                    under: gonavo_scope,
                },
            )
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(
            scoped_files,
            [PathBuf::from(r"D:\Projects\gonavo\src\main.rs")]
        );

        let scoped_folders: Vec<PathBuf> = index
            .ranked_ids_filtered(
                &catalog,
                "main",
                10,
                Filter {
                    kind: EntryKind::Folders,
                    under: gonavo_scope,
                },
            )
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(scoped_folders, [PathBuf::from(r"D:\Projects\gonavo\main")]);

        let scoped_ext: Vec<PathBuf> = index
            .ranked_ids_filtered(
                &catalog,
                ".rs",
                5,
                Filter {
                    kind: EntryKind::Files,
                    under: gonavo_scope,
                },
            )
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(
            scoped_ext,
            [PathBuf::from(r"D:\Projects\gonavo\src\main.rs")]
        );
    }

    #[test]
    fn fuzzy_ids_filtered_respects_directory_scope_and_entry_kind() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record(20, 5, true, "alpha", 0));
        catalog.insert(record(21, 20, false, "launcher_window.rs", 0));
        catalog.insert(record(22, 20, true, "launcher_widgets", 0));
        catalog.insert(record(23, 5, true, "beta", 0));
        catalog.insert(record(24, 23, false, "launcher_window.rs", 0));
        let index = catalog.search_index();

        let files: Vec<PathBuf> = index
            .fuzzy_ids_filtered(
                &catalog,
                "lwin",
                10,
                Filter {
                    kind: EntryKind::Files,
                    under: Some(20),
                },
            )
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(files, [PathBuf::from(r"D:\alpha\launcher_window.rs")]);

        let folders: Vec<PathBuf> = index
            .fuzzy_ids_filtered(
                &catalog,
                "lw",
                10,
                Filter {
                    kind: EntryKind::Folders,
                    under: Some(20),
                },
            )
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(folders, [PathBuf::from(r"D:\alpha\launcher_widgets")]);
    }

    #[test]
    fn sorts_by_size_and_modified_without_query_and_computes_folder_sizes_with_hardlinks() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert_link(record_meta(20, 5, true, "Games", 0, 1_700_000_000));
        catalog.insert_link(record_meta(
            21,
            20,
            true,
            "Genshin Impact",
            0,
            1_700_000_000,
        ));
        catalog.insert_link(record_meta(
            22,
            21,
            false,
            "audio.pck",
            5_000,
            1_710_000_000,
        ));
        catalog.insert_link(record_meta(23, 5, true, "Projects", 0, 1_750_000_000));
        catalog.insert_link(record_meta(24, 23, true, "gonavo", 0, 1_760_000_000));
        catalog.insert_link(record_meta(25, 24, true, "target", 0, 1_790_000_000));
        catalog.insert_link(record_meta(26, 25, true, "release", 0, 1_790_000_000));
        catalog.insert_link(record_meta(27, 25, true, "deps", 0, 1_790_000_000));
        catalog.insert_link(record_meta(
            28,
            26,
            false,
            "gonavo.exe",
            1_000,
            1_795_000_000,
        ));
        catalog.insert_link(record_meta(28, 27, false, "gonavo-abc.exe", 0, 0));
        catalog.insert_link(record_meta(29, 24, false, "BIGBLOB", 3_000, 1_720_000_000));
        catalog.insert_link(record_meta(30, 5, true, "Temp", 0, 1_600_000_000));
        catalog.insert_link(record_meta(31, 30, false, "old.vmrs", 2_000, 1_650_000_000));
        let index = catalog.search_index();

        let top_files: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                "",
                10,
                &QueryFilter {
                    kind: EntryKind::Files,
                    sort: SortBy::Size,
                    ..Default::default()
                },
                None,
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(
            top_files,
            [
                PathBuf::from(r"D:\Games\Genshin Impact\audio.pck"),
                PathBuf::from(r"D:\Projects\gonavo\BIGBLOB"),
                PathBuf::from(r"D:\Temp\old.vmrs"),
                PathBuf::from(r"D:\Projects\gonavo\target\release\gonavo.exe"),
                PathBuf::from(r"D:\Projects\gonavo\target\deps\gonavo-abc.exe"),
            ]
        );

        let excluded_files: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                "",
                3,
                &QueryFilter {
                    kind: EntryKind::Files,
                    exclude: vec![21],
                    sort: SortBy::Size,
                    ..Default::default()
                },
                None,
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(
            excluded_files,
            [
                PathBuf::from(r"D:\Projects\gonavo\BIGBLOB"),
                PathBuf::from(r"D:\Temp\old.vmrs"),
                PathBuf::from(r"D:\Projects\gonavo\target\release\gonavo.exe"),
            ]
        );

        let fsizes = catalog.folder_sizes(None, &[]);
        assert_eq!(fsizes.get(catalog.slot_of_id(25).unwrap()), 1_000);
        assert_eq!(fsizes.get(catalog.slot_of_id(23).unwrap()), 4_000);
        assert_eq!(fsizes.get(catalog.slot_of_id(20).unwrap()), 5_000);
        assert_eq!(fsizes.get(catalog.slot_of_id(30).unwrap()), 2_000);

        let fsizes_ex = catalog.folder_sizes(None, &[21]);
        assert_eq!(fsizes_ex.get(catalog.slot_of_id(20).unwrap()), 0);
        assert_eq!(fsizes_ex.get(catalog.slot_of_id(23).unwrap()), 4_000);

        let top_dirs: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                "",
                10,
                &QueryFilter {
                    kind: EntryKind::Folders,
                    max_depth: Some(1),
                    sort: SortBy::Size,
                    ..Default::default()
                },
                Some(&fsizes),
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(
            top_dirs,
            [
                PathBuf::from(r"D:\Games"),
                PathBuf::from(r"D:\Projects"),
                PathBuf::from(r"D:\Temp"),
            ]
        );

        let old_files: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                "",
                10,
                &QueryFilter {
                    kind: EntryKind::Files,
                    modified_before: Some(1_715_000_000),
                    sort: SortBy::Modified,
                    reverse: true,
                    ..Default::default()
                },
                None,
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(
            old_files,
            [
                PathBuf::from(r"D:\Temp\old.vmrs"),
                PathBuf::from(r"D:\Games\Genshin Impact\audio.pck"),
            ]
        );
    }

    #[test]
    fn exact_match_and_no_nested_suppress_substrings_and_nested_node_modules() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert_link(record_meta(20, 5, true, "app", 0, 1_700_000_000));
        catalog.insert_link(record_meta(21, 20, true, "node_modules", 0, 1_700_000_000));
        catalog.insert_link(record_meta(22, 21, true, "pkg", 0, 1_700_000_000));
        catalog.insert_link(record_meta(23, 22, true, "node_modules", 0, 1_700_000_000));
        catalog.insert_link(record_meta(24, 23, false, "a.js", 500, 1_700_000_000));
        catalog.insert_link(record_meta(25, 21, false, "b.js", 1_500, 1_700_000_000));
        catalog.insert_link(record_meta(
            26,
            20,
            true,
            "my_node_modules_backup",
            0,
            1_700_000_000,
        ));
        catalog.insert_link(record_meta(27, 5, true, "web", 0, 1_700_000_000));
        catalog.insert_link(record_meta(28, 27, true, "node_modules", 0, 1_700_000_000));
        catalog.insert_link(record_meta(29, 28, false, "c.js", 5_000, 1_700_000_000));
        catalog.insert_link(record_meta(30, 20, false, ".gitignore", 100, 1_700_000_000));
        catalog.insert_link(record_meta(
            31,
            20,
            false,
            "foo.gitignore",
            200,
            1_700_000_000,
        ));
        let index = catalog.search_index();
        let fsizes = catalog.folder_sizes(None, &[]);

        let nm: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                "node_modules",
                20,
                &QueryFilter {
                    kind: EntryKind::Folders,
                    exact: true,
                    no_nested: true,
                    sort: SortBy::Size,
                    ..Default::default()
                },
                Some(&fsizes),
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(
            nm,
            [
                PathBuf::from(r"D:\web\node_modules"),
                PathBuf::from(r"D:\app\node_modules"),
            ]
        );
        assert_eq!(fsizes.get(catalog.slot_of_id(21).unwrap()), 2_000);
        assert_eq!(fsizes.get(catalog.slot_of_id(28).unwrap()), 5_000);

        let exact_dotfile: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                ".gitignore",
                10,
                &QueryFilter {
                    exact: true,
                    ..Default::default()
                },
                None,
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(exact_dotfile, [PathBuf::from(r"D:\app\.gitignore")]);
    }

    #[test]
    fn rename_preserves_metadata_and_stale_meta_bitset_survives_relayout() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert(record_meta(
            20,
            5,
            false,
            "movie.mkv",
            4_000_000_000,
            1_790_000_000,
        ));
        let mut index = catalog.search_index();

        assert!(catalog.apply(record(20, 5, false, "film.mkv", RENAME_NEW_NAME)));
        index.update(&mut catalog);
        let slot = catalog.slot_of_id(20).unwrap();
        assert_eq!(
            catalog.entry_meta(slot),
            Some((false, 4_000_000_000, 1_790_000_000))
        );

        catalog.mark_meta_stale(20);
        assert_eq!(catalog.stale_meta_count(), 1);
        catalog.remove_unreachable();
        assert_eq!(catalog.take_stale_meta_ids(), vec![20]);
        assert_eq!(catalog.stale_meta_count(), 0);
    }

    #[test]
    fn large_sizes_over_4gib_survive_transitions_hardlinks_relayout_disk_and_top_k() {
        const GIB: u64 = 1 << 30;
        let boundary_below = u64::from(u32::MAX) - 1;
        let boundary_exact = u64::from(u32::MAX);
        let size_5g = 5 * GIB;
        let size_8g = 8 * GIB;
        let size_9g = 9 * GIB;
        let size_12g = 12 * GIB;
        let size_50g = 50 * GIB;
        let size_100g = 100 * GIB;

        let mut catalog = Catalog::new(42, 777);
        catalog.insert_link(record_meta(20, 5, true, "VMs", 0, 1_780_000_000));
        catalog.insert_link(record_meta(21, 20, true, "HardA", 0, 1_780_000_000));
        catalog.insert_link(record_meta(22, 20, true, "HardB", 0, 1_780_000_000));

        catalog.insert_link(record_meta(30, 20, false, "below.bin", boundary_below, 100));
        catalog.insert_link(record_meta(31, 20, false, "exact.bin", boundary_exact, 101));
        catalog.insert_link(record_meta(32, 20, false, "five.vhdx", size_5g, 102));
        catalog.insert_link(record_meta(33, 20, false, "grow.vhdx", 128, 103));
        catalog.insert_link(record_meta(34, 20, false, "shrink.vhdx", size_12g, 104));
        catalog.insert_link(record_meta(35, 20, false, "fifty.iso", size_50g, 105));
        catalog.insert_link(record_meta(36, 20, false, "hundred.img", size_100g, 106));
        catalog.insert_link(record_meta(37, 21, false, "shared.vhdx", size_9g, 107));
        catalog.insert_link(record_meta(37, 22, false, "shared_link.vhdx", 0, 0));

        for i in 0..200u64 {
            catalog.insert_link(record_meta(
                100 + i,
                20,
                false,
                &format!("small_{i:03}.txt"),
                (i + 1) * 1024,
                200 + i as u32,
            ));
        }

        catalog.set_size(33, size_8g);
        catalog.set_size(34, 4096);
        assert_eq!(
            catalog.entry_meta(catalog.slot_of_id(30).unwrap()),
            Some((false, boundary_below, 100))
        );
        assert_eq!(
            catalog.entry_meta(catalog.slot_of_id(31).unwrap()),
            Some((false, boundary_exact, 101))
        );
        assert_eq!(
            catalog.entry_meta(catalog.slot_of_id(33).unwrap()),
            Some((false, size_8g, 103))
        );
        assert_eq!(
            catalog.entry_meta(catalog.slot_of_id(34).unwrap()),
            Some((false, 4096, 104))
        );
        assert_eq!(catalog.large_sizes.len(), 7);

        let mut index = catalog.search_index();
        assert_eq!(catalog.large_sizes.len(), 7);
        assert_eq!(
            catalog.entry_meta(catalog.slot_of_id(36).unwrap()),
            Some((false, size_100g, 106))
        );
        assert_eq!(
            catalog.entry_meta(catalog.slot_of_id(31).unwrap()),
            Some((false, boundary_exact, 101))
        );

        let top3: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                "",
                3,
                &QueryFilter {
                    kind: EntryKind::Files,
                    sort: SortBy::Size,
                    ..Default::default()
                },
                None,
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(
            top3,
            [
                PathBuf::from(r"D:\VMs\hundred.img"),
                PathBuf::from(r"D:\VMs\fifty.iso"),
                PathBuf::from(r"D:\VMs\HardA\shared.vhdx"),
            ]
        );

        let ranged: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                "",
                10,
                &QueryFilter {
                    kind: EntryKind::Files,
                    min_size: Some(6 * GIB),
                    max_size: Some(60 * GIB),
                    sort: SortBy::Size,
                    ..Default::default()
                },
                None,
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(
            ranged,
            [
                PathBuf::from(r"D:\VMs\fifty.iso"),
                PathBuf::from(r"D:\VMs\HardA\shared.vhdx"),
                PathBuf::from(r"D:\VMs\HardB\shared_link.vhdx"),
                PathBuf::from(r"D:\VMs\grow.vhdx"),
            ]
        );

        let fsizes = catalog.folder_sizes(None, &[]);
        let expected_small: u64 = (0..200u64).map(|i| (i + 1) * 1024).sum();
        let expected_vms = boundary_below
            + boundary_exact
            + size_5g
            + size_8g
            + 4096
            + size_50g
            + size_100g
            + size_9g
            + expected_small;
        assert_eq!(fsizes.get(catalog.slot_of_id(20).unwrap()), expected_vms);

        let path = std::env::temp_dir().join(format!(
            "gonavo-large-sizes-test-{}.bin",
            std::process::id()
        ));
        catalog
            .write(&std::fs::File::create(&path).unwrap())
            .unwrap();
        let restored = Catalog::read(std::fs::File::open(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            restored.entry_meta(restored.slot_of_id(36).unwrap()),
            Some((false, size_100g, 106))
        );
        assert_eq!(
            restored.entry_meta(restored.slot_of_id(31).unwrap()),
            Some((false, boundary_exact, 101))
        );

        assert!(catalog.apply(record(
            36,
            20,
            false,
            "hundred_renamed.img",
            RENAME_NEW_NAME
        )));
        index.update(&mut catalog);
        assert_eq!(
            catalog.entry_meta(catalog.slot_of_id(36).unwrap()),
            Some((false, size_100g, 106))
        );
        for id in [31u64, 32, 33, 35, 36, 37] {
            assert!(catalog.remove(id));
        }
        assert!(
            catalog.large_sizes.is_empty(),
            "large_sizes leaked entries: {:?}",
            catalog.large_sizes
        );
    }

    #[test]
    fn dense_rec_caches_match_oracle_with_stale_seq_and_260_level_tree() {
        let mut catalog = Catalog::new(1, 0);
        let seq1_dir = (1u64 << 48) | 50;
        let seq2_dir = (2u64 << 48) | 50;
        catalog.insert_link(record_meta(20, 5, true, "Scope", 0, 1_700_000_000));
        catalog.insert_link(record_meta(21, 5, true, "Outside", 0, 1_700_000_000));
        catalog.insert_link(record_meta(seq2_dir, 20, true, "LiveSub", 0, 1_700_000_000));
        catalog.insert_link(record_meta(
            30,
            seq1_dir,
            false,
            "a_orphan.bin",
            9_000,
            1_700_000_100,
        ));
        catalog.insert_link(record_meta(
            31,
            seq2_dir,
            false,
            "b_real.bin",
            8_000,
            1_700_000_200,
        ));
        catalog.insert_link(record_meta(
            32,
            seq1_dir,
            false,
            "z_orphan.bin",
            9_500,
            1_700_000_300,
        ));
        catalog.insert_link(record_meta(22, 20, true, "SkipMe", 0, 1_700_000_000));
        catalog.insert_link(record_meta(
            33,
            22,
            false,
            "skipped.bin",
            9_900,
            1_700_000_400,
        ));

        let mut parent = 21u64;
        for level in 1..=260u64 {
            let dir_id = 1_000 + level;
            catalog.insert_link(record_meta(
                dir_id,
                parent,
                true,
                &format!("d{level:03}"),
                0,
                1_700_000_000 + level as u32,
            ));
            parent = dir_id;
        }
        catalog.insert_link(record_meta(
            2_000,
            parent,
            false,
            "deepest.bin",
            7_000,
            1_700_001_000,
        ));
        let index = catalog.search_index();

        let scoped: Vec<PathBuf> = index
            .query_filtered(
                &catalog,
                "",
                20,
                &QueryFilter {
                    kind: EntryKind::Files,
                    under: Some(20),
                    exclude: vec![22],
                    sort: SortBy::Size,
                    ..Default::default()
                },
                None,
            )
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(scoped, [PathBuf::from(r"D:\Scope\LiveSub\b_real.bin")]);

        let count_at = |max_depth: u32| -> usize {
            index
                .query_filtered(
                    &catalog,
                    "",
                    500,
                    &QueryFilter {
                        kind: EntryKind::Any,
                        under: Some(21),
                        max_depth: Some(max_depth),
                        sort: SortBy::Modified,
                        ..Default::default()
                    },
                    None,
                )
                .len()
        };
        assert_eq!(count_at(1), 1);
        assert_eq!(count_at(2), 2);
        assert_eq!(count_at(253), 253);
        assert_eq!(count_at(254), 254);
        assert_eq!(count_at(260), 260);
        assert_eq!(count_at(261), 261);

        assert!(index.has_exact_match(&catalog, "LiveSub", EntryKind::Folders));
        assert!(!index.has_exact_match(&catalog, "LiveSub", EntryKind::Files));
        assert!(!index.has_exact_match(&catalog, "nonexistent_dir", EntryKind::Folders));
    }

    #[test]
    fn incremental_delta_update_matches_full_rebuild_after_renames_deletes_reuse_and_compaction() {
        let mut catalog = Catalog::new(5, 100);
        catalog.insert_link(record_meta(20, 5, true, "Work", 0, 1_700_000_000));
        for i in 0..400u64 {
            catalog.insert_link(record_meta(
                100 + i,
                20,
                false,
                &format!("base_doc_{i:03}.txt"),
                (i + 1) * 100,
                1_700_000_000 + i as u32,
            ));
        }
        let mut index = catalog.search_index();

        for i in 0..60u64 {
            assert!(catalog.apply(record(
                1_000 + i,
                20,
                false,
                &format!("fresh_alpha_{i:02}.rs"),
                FILE_CREATE,
            )));
            index.update(&mut catalog);
        }

        for round in 0..80u64 {
            for i in 0..20u64 {
                assert!(catalog.apply(record(
                    1_000 + i,
                    20,
                    false,
                    &format!("renamed_long_payload_round_{round:03}_item_{i:02}.rs"),
                    RENAME_NEW_NAME,
                )));
            }
            index.update(&mut catalog);
        }
        assert!(index.delta_names.len() <= index.delta_live_bytes * 2 + 64 * 1024);

        for i in 0..100u64 {
            assert!(catalog.apply(record(100 + i, 20, false, "", FILE_DELETE)));
        }
        for i in 20..50u64 {
            assert!(catalog.apply(record(1_000 + i, 20, false, "", FILE_DELETE)));
        }
        index.update(&mut catalog);

        for i in 0..80u64 {
            assert!(catalog.apply(record(
                2_000 + i,
                20,
                false,
                &format!("reused_slot_{i:02}.pdf"),
                FILE_CREATE,
            )));
        }
        index.update(&mut catalog);

        let mut oracle = Catalog::new(5, 100);
        oracle.insert_link(record_meta(20, 5, true, "Work", 0, 1_700_000_000));
        for i in 100..400u64 {
            oracle.insert_link(record_meta(
                100 + i,
                20,
                false,
                &format!("base_doc_{i:03}.txt"),
                (i + 1) * 100,
                1_700_000_000 + i as u32,
            ));
        }
        for i in 0..20u64 {
            oracle.insert_link(record_meta(
                1_000 + i,
                20,
                false,
                &format!("renamed_long_payload_round_079_item_{i:02}.rs"),
                0,
                0,
            ));
        }
        for i in 50..60u64 {
            oracle.insert_link(record_meta(
                1_000 + i,
                20,
                false,
                &format!("fresh_alpha_{i:02}.rs"),
                0,
                0,
            ));
        }
        for i in 0..80u64 {
            oracle.insert_link(record_meta(
                2_000 + i,
                20,
                false,
                &format!("reused_slot_{i:02}.pdf"),
                0,
                0,
            ));
        }
        let oracle_index = oracle.search_index();

        assert_eq!(catalog.counts(), oracle.counts());
        for query in [
            "base_doc",
            "renamed_long",
            "fresh_alpha",
            "reused_slot",
            ".rs",
            ".pdf",
        ] {
            let got_search = index.search(&catalog, "D:\\", query, 100);
            let want_search = oracle_index.search(&oracle, "D:\\", query, 100);
            assert_eq!(got_search.total, want_search.total, "total for {query}");
            assert_eq!(got_search.paths, want_search.paths, "paths for {query}");

            let got_ranked: Vec<PathBuf> = index
                .ranked_ids(&catalog, query, 100)
                .into_iter()
                .filter_map(|s| catalog.path("D:\\", s))
                .collect();
            let want_ranked: Vec<PathBuf> = oracle_index
                .ranked_ids(&oracle, query, 100)
                .into_iter()
                .filter_map(|s| oracle.path("D:\\", s))
                .collect();
            assert_eq!(got_ranked, want_ranked, "ranked for {query}");
        }
        let got_fuzzy: Vec<PathBuf> = index
            .fuzzy_ids(&catalog, "rsl79", 10)
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        let want_fuzzy: Vec<PathBuf> = oracle_index
            .fuzzy_ids(&oracle, "rsl79", 10)
            .into_iter()
            .filter_map(|s| oracle.path("D:\\", s))
            .collect();
        assert_eq!(got_fuzzy, want_fuzzy);
    }

    #[test]
    fn rare_byte_fuzzy_handles_repeated_rare_bytes_and_scoped_folder_sizes() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert_link(record_meta(20, 5, true, "Alpha", 0, 100));
        catalog.insert_link(record_meta(21, 20, true, "SubA", 0, 100));
        catalog.insert_link(record_meta(22, 5, true, "Beta", 0, 100));
        catalog.insert_link(record_meta(30, 21, false, "z_alpha_z_extra.txt", 500, 100));
        catalog.insert_link(record_meta(31, 21, false, "zz_az_zero_x.txt", 700, 100));
        catalog.insert_link(record_meta(32, 22, false, "other_large.bin", 9_000, 100));
        let index = catalog.search_index();

        let hits: Vec<PathBuf> = index
            .fuzzy_ids(&catalog, "azx", 10)
            .into_iter()
            .filter_map(|s| catalog.path("D:\\", s))
            .collect();
        assert_eq!(hits.len(), 2);
        assert!(hits.contains(&PathBuf::from(r"D:\Alpha\SubA\z_alpha_z_extra.txt")));
        assert!(hits.contains(&PathBuf::from(r"D:\Alpha\SubA\zz_az_zero_x.txt")));

        let scoped_fs = catalog.folder_sizes(Some(20), &[]);
        assert_eq!(scoped_fs.get(catalog.slot_of_id(20).unwrap()), 1_200);
        assert_eq!(scoped_fs.get(catalog.slot_of_id(21).unwrap()), 1_200);
        assert_eq!(scoped_fs.get(catalog.slot_of_id(22).unwrap()), 0);
    }

    #[test]
    fn char_mask_and_anchored_fuzzy_match_brute_force_with_zero_false_negatives() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert_link(record_meta(20, 5, true, "Docs", 0, 100));
        let samples = [
            "Báo cáo tổng kết quý 4.pdf",
            "Đề cương đồ án tốt nghiệp.docx",
            "zzzz_alpha_z_beta_z_omega.rs",
            "q_before_x_mid_q_end_z.txt",
            "x_only_at_start_ab.log",
            "ab_only_before_x.log",
            "zz_ab_zz_cd_zz.rs",
            "launcher_window.rs",
            "日本語_テスト_ファイル.md",
            "hệ_thống_điều_hành_2026.pptx",
        ];
        for (i, name) in samples.iter().enumerate() {
            catalog.insert_link(record_meta(100 + i as u64, 20, false, name, 100, 100));
        }
        for i in 0..320u64 {
            catalog.insert_link(record_meta(
                1000 + i,
                20,
                false,
                &format!("filler_entry_{i:04}.dat"),
                100,
                100,
            ));
        }
        let index = catalog.search_index();
        assert_eq!(catalog.chars.len(), catalog.marks.len());

        for query in [
            "bctkq",
            "bctkq .pdf",
            "dcdt",
            "zabo",
            "qxqz",
            "axb",
            "abx",
            "zabcd",
            "lwin .rs",
            "htdh",
            "日本md",
        ] {
            let parsed = Query::parse(query);
            let token = parsed.text.as_bytes();
            let got: Vec<PathBuf> = index
                .fuzzy_ids(&catalog, query, 50)
                .into_iter()
                .filter_map(|s| catalog.path("D:\\", s))
                .collect();
            let mut expected = Vec::new();
            for name in samples {
                let folded = fold(name);
                if parsed.accepts(folded.as_bytes())
                    && crate::fuzzy::score(token, folded.as_bytes()).is_some()
                {
                    expected.push(PathBuf::from(format!("D:\\Docs\\{name}")));
                }
            }
            for want in &expected {
                assert!(
                    got.contains(want),
                    "missing {want:?} for query {query:?}; got {got:?}"
                );
            }
        }
    }

    #[test]
    fn content_slots_prioritizes_newest_and_stale_and_skips_oversized_or_empty() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert_link(record_meta(20, 5, true, "Docs", 0, 100));
        catalog.insert_link(record_meta(31, 20, false, "old.txt", 100, 1_000));
        catalog.insert_link(record_meta(32, 20, false, "newer.txt", 100, 2_000));
        catalog.insert_link(record_meta(33, 20, false, "newest.md", 100, 3_000));
        catalog.insert_link(record_meta(34, 20, false, "empty.txt", 0, 4_000));
        catalog.insert_link(record_meta(
            35,
            20,
            false,
            "huge.txt",
            10 * 1024 * 1024,
            5_000,
        ));
        catalog.insert_link(record_meta(36, 20, false, "fresh.txt", 0, 0));
        catalog.mark_meta_stale(36);

        let paths: Vec<PathBuf> = catalog
            .content_slots(&[], None, 3)
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(
            paths,
            vec![
                PathBuf::from("D:\\Docs\\fresh.txt"),
                PathBuf::from("D:\\Docs\\newest.md"),
                PathBuf::from("D:\\Docs\\newer.txt"),
            ]
        );

        let mut mixed = Catalog::new(1, 0);
        mixed.insert_link(record_meta(20, 5, true, "Work", 0, 100));
        mixed.insert_link(record_meta(30, 20, false, "old_note.txt", 100, 100));
        for i in 0..8u64 {
            mixed.insert_link(record_meta(
                40 + i,
                20,
                false,
                &format!("code_{i}.rs"),
                100,
                1_000 + i as u32,
            ));
        }
        let mixed_paths: Vec<PathBuf> = mixed
            .content_slots(&[], None, 4)
            .into_iter()
            .filter_map(|slot| mixed.path("D:\\", slot))
            .collect();
        assert!(mixed_paths.contains(&PathBuf::from("D:\\Work\\old_note.txt")));
    }

    #[test]
    fn ranked_ids_prefers_shallower_paths_and_newer_files_over_deep_older_duplicates() {
        let mut catalog = Catalog::new(1, 0);
        catalog.insert_link(record_meta(20, 5, true, "Games", 0, 100));
        catalog.insert_link(record_meta(21, 20, true, "Old", 0, 100));
        for i in 0..40u64 {
            let sub = 100 + i;
            catalog.insert_link(record_meta(sub, 21, true, &format!("s{i:02}"), 0, 100));
            catalog.insert_link(record_meta(500 + i, sub, false, "log.txt", 64, 100));
        }
        catalog.insert_link(record_meta(22, 5, true, "OldDocs", 0, 100));
        catalog.insert_link(record_meta(23, 5, true, "Docs", 0, 100));
        catalog.insert_link(record_meta(24, 5, true, "Fresh", 0, 100));
        catalog.insert_link(record_meta(900, 22, false, "log.txt", 64, 100));
        catalog.insert_link(record_meta(901, 23, false, "log.txt", 64, 500));
        catalog.insert_link(record_meta(902, 24, false, "log.txt", 64, 0));
        catalog.mark_meta_stale(902);
        catalog.insert_link(record_meta(903, 5, false, "log.txt", 64, 50));

        let index = catalog.search_index();
        let paths: Vec<PathBuf> = index
            .ranked_ids(&catalog, "log.txt", 10)
            .into_iter()
            .filter_map(|slot| catalog.path("D:\\", slot))
            .collect();
        assert_eq!(paths[0], PathBuf::from(r"D:\log.txt"));
        assert_eq!(paths[1], PathBuf::from(r"D:\Fresh\log.txt"));
        assert_eq!(paths[2], PathBuf::from(r"D:\Docs\log.txt"));
        assert_eq!(paths[3], PathBuf::from(r"D:\OldDocs\log.txt"));
    }
}

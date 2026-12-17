use crate::i18n::{Language, strings};
use crate::launcher::{Candidate, Kind};
use crate::pipe::wide;
use crate::web::encode_query;
use flate2::read::DeflateDecoder;
use std::collections::HashMap;
use std::ffi::{OsString, c_void};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};

const TRANSLATE_HOST: &str = "translate.googleapis.com";
const MAX_BODY: usize = 64 * 1024;
const MAX_RESULTS: usize = 6;
const MAX_IDX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_DEF_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Auto,
    Pair(&'static str, &'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DictQuery {
    pub direction: Direction,
    pub term: String,
}

impl DictQuery {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim_start();
        if trimmed.is_empty() {
            return None;
        }
        let split_at = trimmed.find(|c: char| c.is_whitespace() || c == ':')?;
        let prefix = &trimmed[..split_at];
        let rest = trimmed[split_at + 1..].trim();
        let direction = match prefix.to_ascii_lowercase().as_str() {
            "dict" | "td" | "tr" | "define" => Direction::Auto,
            "ev" => Direction::Pair("en", "vi"),
            "ve" => Direction::Pair("vi", "en"),
            "en" => Direction::Pair("auto", "en"),
            "vi" => Direction::Pair("auto", "vi"),
            _ => return None,
        };
        Some(Self {
            direction,
            term: rest.to_owned(),
        })
    }

    pub fn ready(&self) -> bool {
        !self.term.is_empty()
    }
}

pub fn is_dict_query(raw: &str) -> bool {
    DictQuery::parse(raw).is_some()
}

pub fn dictionaries_dir() -> Option<PathBuf> {
    Some(crate::settings::path()?.parent()?.join("dictionaries"))
}

pub fn lookup(query: &DictQuery, ui_lang: Language, online_enabled: bool) -> Vec<Candidate> {
    if !query.ready() {
        return Vec::new();
    }
    let mut results = Vec::new();
    if let Some(dir) = dictionaries_dir() {
        results.extend(lookup_stardict_dir(&dir, &query.term, ui_lang));
    }
    if results.is_empty() && online_enabled {
        results.extend(lookup_online(query, ui_lang));
    }
    results.truncate(MAX_RESULTS);
    results
}

fn has_vietnamese_diacritics(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            'ă' | 'Ă'
                | 'â'
                | 'Â'
                | 'đ'
                | 'Đ'
                | 'ê'
                | 'Ê'
                | 'ô'
                | 'Ô'
                | 'ơ'
                | 'Ơ'
                | 'ư'
                | 'Ư'
                | '\u{1EA0}'..='\u{1EF9}'
        )
    })
}

fn target_for_ui(lang: Language) -> &'static str {
    match lang {
        Language::Vi => "vi",
        Language::En => "en",
        Language::ZhCn => "zh-CN",
        Language::Ja => "ja",
        Language::Ru => "ru",
        Language::Ko => "ko",
        Language::Es => "es",
        Language::Fr => "fr",
        Language::De => "de",
    }
}

fn initial_pair(query: &DictQuery, ui_lang: Language) -> (&'static str, &'static str) {
    match query.direction {
        Direction::Pair(sl, tl) => (sl, tl),
        Direction::Auto => {
            if has_vietnamese_diacritics(&query.term) {
                ("vi", "en")
            } else {
                ("auto", target_for_ui(ui_lang))
            }
        }
    }
}

fn lookup_online(query: &DictQuery, ui_lang: Language) -> Vec<Candidate> {
    let (sl, tl) = initial_pair(query, ui_lang);
    let Some(body) = fetch_translate(sl, tl, &query.term) else {
        return Vec::new();
    };
    let Some(parsed) = parse_translate_json(&body) else {
        return Vec::new();
    };
    if query.direction == Direction::Auto
        && tl != "en"
        && same_language(&parsed.src, tl)
        && let Some(flipped_body) = fetch_translate(tl, "en", &query.term)
        && let Some(flipped) = parse_translate_json(&flipped_body)
    {
        return build_online_candidates(&query.term, &flipped, "en", ui_lang);
    }
    build_online_candidates(&query.term, &parsed, tl, ui_lang)
}

fn same_language(detected: &str, target: &str) -> bool {
    let d = detected.split('-').next().unwrap_or(detected);
    let t = target.split('-').next().unwrap_or(target);
    d.eq_ignore_ascii_case(t)
}

#[derive(Debug, Default)]
struct TranslateResponse {
    translation: String,
    phonetic: String,
    src: String,
    dict: Vec<(String, Vec<String>)>,
    definitions: Vec<(String, Vec<String>)>,
}

fn copy_hint(ui_lang: Language) -> &'static str {
    let detail = strings(ui_lang).calc_detail;
    detail.split_once(" · ").map_or(detail, |(_, hint)| hint)
}

fn build_online_candidates(
    term: &str,
    response: &TranslateResponse,
    target_lang: &str,
    ui_lang: Language,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    let hint = copy_hint(ui_lang);
    let src_label = lang_display(&response.src, ui_lang);
    let dst_label = lang_display(target_lang, ui_lang);
    let pair = if same_language(&response.src, target_lang) {
        src_label.to_owned()
    } else {
        format!("{src_label} \u{2192} {dst_label}")
    };
    let same = same_language(&response.src, target_lang);
    if !same && !response.translation.is_empty() {
        let mut detail = String::from(term);
        if !response.phonetic.is_empty() {
            detail.push_str(" · /");
            detail.push_str(&response.phonetic);
            detail.push('/');
        }
        detail.push_str(" · ");
        detail.push_str(&pair);
        detail.push_str(" · ");
        detail.push_str(hint);
        out.push(Candidate {
            name: response.translation.clone(),
            detail,
            kind: Kind::Dict,
            target: OsString::from(&response.translation),
            shell_item: None,
            keywords: "",
        });
    }
    for (pos, terms) in &response.dict {
        if out.len() >= MAX_RESULTS {
            break;
        }
        let joined = terms
            .iter()
            .take(5)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        if joined.is_empty() {
            continue;
        }
        if out.len() == 1 && out[0].name.eq_ignore_ascii_case(&joined) {
            continue;
        }
        let pos_label = pos_display(pos, ui_lang);
        let detail = if pos_label.is_empty() {
            format!("{term} · {pair}")
        } else {
            format!("{pos_label} · {term}")
        };
        out.push(Candidate {
            name: joined.clone(),
            detail,
            kind: Kind::Dict,
            target: OsString::from(joined),
            shell_item: None,
            keywords: "",
        });
    }
    if out.is_empty() || same {
        for (pos, glosses) in &response.definitions {
            for gloss in glosses.iter().take(2) {
                if out.len() >= MAX_RESULTS {
                    break;
                }
                let pos_label = pos_display(pos, ui_lang);
                let mut detail = String::new();
                if !pos_label.is_empty() {
                    detail.push_str(pos_label);
                    detail.push_str(" · ");
                }
                detail.push_str(term);
                if out.is_empty() && !response.phonetic.is_empty() {
                    detail.push_str(" · /");
                    detail.push_str(&response.phonetic);
                    detail.push('/');
                }
                out.push(Candidate {
                    name: gloss.clone(),
                    detail,
                    kind: Kind::Dict,
                    target: OsString::from(gloss),
                    shell_item: None,
                    keywords: "",
                });
            }
        }
    }
    if out.is_empty() && !response.translation.is_empty() {
        out.push(Candidate {
            name: response.translation.clone(),
            detail: format!("{term} · {pair} · {hint}"),
            kind: Kind::Dict,
            target: OsString::from(&response.translation),
            shell_item: None,
            keywords: "",
        });
    }
    out
}

fn lang_display(code: &str, ui_lang: Language) -> &'static str {
    let base = code.split('-').next().unwrap_or(code);
    match ui_lang {
        Language::Vi => match base {
            "en" => "Anh",
            "vi" => "Việt",
            "zh" => "Trung",
            "ja" => "Nhật",
            "ko" => "Hàn",
            "ru" => "Nga",
            "fr" => "Pháp",
            "de" => "Đức",
            "es" => "Tây Ban Nha",
            _ => "Tự động",
        },
        _ => match base {
            "en" => "EN",
            "vi" => "VI",
            "zh" => "ZH",
            "ja" => "JA",
            "ko" => "KO",
            "ru" => "RU",
            "fr" => "FR",
            "de" => "DE",
            "es" => "ES",
            _ => "AUTO",
        },
    }
}

fn pos_display(pos: &str, ui_lang: Language) -> &'static str {
    let lower = pos.trim().to_ascii_lowercase();
    match ui_lang {
        Language::Vi => match lower.as_str() {
            "noun" => "Danh từ",
            "verb" => "Động từ",
            "adjective" => "Tính từ",
            "adverb" => "Trạng từ",
            "preposition" => "Giới từ",
            "conjunction" => "Liên từ",
            "interjection" | "exclamation" => "Thán từ",
            "pronoun" => "Đại từ",
            "abbreviation" => "Viết tắt",
            "phrase" => "Cụm từ",
            _ => "",
        },
        _ => match lower.as_str() {
            "noun" => "noun",
            "verb" => "verb",
            "adjective" => "adjective",
            "adverb" => "adverb",
            "preposition" => "preposition",
            "conjunction" => "conjunction",
            "interjection" | "exclamation" => "interjection",
            "pronoun" => "pronoun",
            "abbreviation" => "abbreviation",
            "phrase" => "phrase",
            _ => "",
        },
    }
}

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn fetch_translate(sl: &str, tl: &str, query: &str) -> Option<String> {
    let agent = wide("Gonavo/0.1");
    let session = Handle::new(unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        )
    })?;
    unsafe { WinHttpSetTimeouts(session.0, 2000, 2000, 2000, 2500) };

    let host = wide(TRANSLATE_HOST);
    let connection = Handle::new(unsafe {
        WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
    })?;

    let verb = wide("GET");
    let path = wide(&format!(
        "/translate_a/single?client=gtx&sl={}&tl={}&dt=t&dt=bd&dt=md&dt=rm&dj=1&q={}",
        encode_query(sl),
        encode_query(tl),
        encode_query(query)
    ));
    let request = Handle::new(unsafe {
        WinHttpOpenRequest(
            connection.0,
            verb.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        )
    })?;

    if unsafe { WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) } == 0 {
        return None;
    }
    if unsafe { WinHttpReceiveResponse(request.0, null_mut()) } == 0 {
        return None;
    }

    let mut status = 0u32;
    let mut status_len = std::mem::size_of::<u32>() as u32;
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut status_len,
            null_mut(),
        )
    } == 0
        || status != 200
    {
        return None;
    }

    let mut body = Vec::new();
    loop {
        let mut available = 0u32;
        if unsafe { WinHttpQueryDataAvailable(request.0, &mut available) } == 0 || available == 0 {
            break;
        }
        let remaining = MAX_BODY.saturating_sub(body.len());
        if remaining == 0 {
            break;
        }
        let chunk = (available as usize).min(remaining);
        let start = body.len();
        body.resize(start + chunk, 0);
        let mut read = 0u32;
        if unsafe {
            WinHttpReadData(
                request.0,
                body[start..].as_mut_ptr().cast(),
                chunk as u32,
                &mut read,
            )
        } == 0
            || read == 0
        {
            body.truncate(start);
            break;
        }
        body.truncate(start + read as usize);
    }

    Some(String::from_utf8_lossy(&body).into_owned())
}

#[derive(Debug)]
enum Json {
    Null,
    Bool,
    Number,
    Str(String),
    Array(Vec<Json>),
    Object(HashMap<String, Json>),
}

impl Json {
    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Self::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(map) => map.get(key),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self, depth: usize) -> Option<Json> {
        if depth > 32 {
            return None;
        }
        self.skip_ws();
        let &b = self.bytes.get(self.pos)?;
        match b {
            b'"' => self.parse_string().map(Json::Str),
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b't' if self.bytes[self.pos..].starts_with(b"true") => {
                self.pos += 4;
                Some(Json::Bool)
            }
            b'f' if self.bytes[self.pos..].starts_with(b"false") => {
                self.pos += 5;
                Some(Json::Bool)
            }
            b'n' if self.bytes[self.pos..].starts_with(b"null") => {
                self.pos += 4;
                Some(Json::Null)
            }
            b'-' | b'0'..=b'9' => {
                while self.pos < self.bytes.len()
                    && matches!(
                        self.bytes[self.pos],
                        b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
                    )
                {
                    self.pos += 1;
                }
                Some(Json::Number)
            }
            _ => None,
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<Json> {
        self.pos += 1;
        let mut map = HashMap::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Some(Json::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b',') => self.pos += 1,
                Some(&b'}') => {
                    self.pos += 1;
                    return Some(Json::Object(map));
                }
                _ => return None,
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Option<Json> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Some(Json::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b',') => self.pos += 1,
                Some(&b']') => {
                    self.pos += 1;
                    return Some(Json::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let slice = self.bytes.get(self.pos..self.pos + 4)?;
        let text = std::str::from_utf8(slice).ok()?;
        let value = u16::from_str_radix(text, 16).ok()?;
        self.pos += 4;
        Some(value)
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Some(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code)
                            && self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u")
                        {
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if (0xDC00..=0xDFFF).contains(&low) {
                                let cp = 0x10000
                                    + (((u32::from(code) - 0xD800) << 10)
                                        | (u32::from(low) - 0xDC00));
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                }
                            }
                        } else if let Some(ch) = char::from_u32(u32::from(code)) {
                            out.push(ch);
                        }
                    }
                    _ => return None,
                }
            } else {
                let start = self.pos;
                while self.pos < self.bytes.len()
                    && self.bytes[self.pos] != b'"'
                    && self.bytes[self.pos] != b'\\'
                {
                    self.pos += 1;
                }
                out.push_str(std::str::from_utf8(&self.bytes[start..self.pos]).ok()?);
            }
        }
        None
    }
}

fn parse_translate_json(body: &str) -> Option<TranslateResponse> {
    let root = JsonParser::new(body).parse_value(0)?;
    let mut out = TranslateResponse {
        src: root
            .get("src")
            .and_then(Json::as_str)
            .unwrap_or("auto")
            .to_owned(),
        ..Default::default()
    };
    if let Some(sentences) = root.get("sentences").and_then(Json::as_array) {
        for item in sentences {
            if let Some(trans) = item.get("trans").and_then(Json::as_str) {
                out.translation.push_str(trans);
            }
            if out.phonetic.is_empty()
                && let Some(phonetic) = item
                    .get("src_translit")
                    .and_then(Json::as_str)
                    .or_else(|| item.get("translit").and_then(Json::as_str))
            {
                out.phonetic = clean_inline(phonetic);
            }
        }
        out.translation = clean_inline(&out.translation);
    }
    if let Some(dict) = root.get("dict").and_then(Json::as_array) {
        for group in dict {
            let pos = group
                .get("pos")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_owned();
            let mut terms = Vec::new();
            if let Some(raw_terms) = group.get("terms").and_then(Json::as_array) {
                for t in raw_terms {
                    if let Some(s) = t.as_str() {
                        let cleaned = clean_inline(s);
                        if !cleaned.is_empty() && !terms.contains(&cleaned) {
                            terms.push(cleaned);
                        }
                    }
                }
            }
            if !terms.is_empty() {
                out.dict.push((pos, terms));
            }
        }
    }
    if let Some(defs) = root.get("definitions").and_then(Json::as_array) {
        for group in defs {
            let pos = group
                .get("pos")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_owned();
            let mut glosses = Vec::new();
            if let Some(entries) = group.get("entry").and_then(Json::as_array) {
                for entry in entries {
                    if let Some(gloss) = entry.get("gloss").and_then(Json::as_str) {
                        let cleaned = clean_inline(gloss);
                        if !cleaned.is_empty() {
                            glosses.push(cleaned);
                        }
                    }
                }
            }
            if !glosses.is_empty() {
                out.definitions.push((pos, glosses));
            }
        }
    }
    Some(out)
}

fn clean_inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_space = true;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

struct Ifo {
    bookname: String,
    offset_64: bool,
}

fn parse_ifo(path: &Path) -> Option<Ifo> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    if !lines.next()?.starts_with("StarDict's dict ifo file") {
        return None;
    }
    let mut bookname = String::new();
    let mut offset_64 = false;
    for line in lines {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "bookname" => bookname = v.trim().to_owned(),
            "idxoffsetbits" => offset_64 = v.trim() == "64",
            _ => {}
        }
    }
    if bookname.is_empty() {
        bookname = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("StarDict")
            .to_owned();
    }
    Some(Ifo {
        bookname,
        offset_64,
    })
}

fn lookup_stardict_dir(dir: &Path, term: &str, ui_lang: Language) -> Vec<Candidate> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut ifos = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ifo"))
        {
            ifos.push(path);
        }
    }
    ifos.sort();
    let wanted = term.trim().to_lowercase();
    let hint = copy_hint(ui_lang);
    let mut results = Vec::new();
    for ifo_path in ifos {
        if results.len() >= MAX_RESULTS {
            break;
        }
        let Some(ifo) = parse_ifo(&ifo_path) else {
            continue;
        };
        let idx_path = ifo_path.with_extension("idx");
        let Ok(meta) = fs::metadata(&idx_path) else {
            continue;
        };
        if meta.len() == 0 || meta.len() > MAX_IDX_BYTES {
            continue;
        }
        let Ok(idx_bytes) = fs::read(&idx_path) else {
            continue;
        };
        let Some((offset, size)) = find_in_idx(&idx_bytes, &wanted, ifo.offset_64) else {
            continue;
        };
        let dict_dz = ifo_path.with_extension("dict.dz");
        let dict_raw = ifo_path.with_extension("dict");
        let raw_def = if dict_dz.is_file() {
            read_dictzip(&dict_dz, offset, size)
        } else if dict_raw.is_file() {
            read_plain_dict(&dict_raw, offset, size)
        } else {
            None
        };
        let Some(def) = raw_def else {
            continue;
        };
        for line in format_stardict_lines(&def, 3) {
            if results.len() >= MAX_RESULTS {
                break;
            }
            results.push(Candidate {
                name: line.clone(),
                detail: format!("{term} · {} · {hint}", ifo.bookname),
                kind: Kind::Dict,
                target: OsString::from(line),
                shell_item: None,
                keywords: "",
            });
        }
    }
    results
}

fn find_in_idx(data: &[u8], wanted_lower: &str, offset_64: bool) -> Option<(u64, usize)> {
    let tail_len = if offset_64 { 12 } else { 8 };
    let mut pos = 0usize;
    while pos < data.len() {
        let rel = memchr::memchr(0, &data[pos..])?;
        let word_bytes = &data[pos..pos + rel];
        let meta_start = pos + rel + 1;
        if meta_start + tail_len > data.len() {
            return None;
        }
        if let Ok(word) = std::str::from_utf8(word_bytes)
            && word.to_lowercase() == wanted_lower
        {
            let (offset, size) = if offset_64 {
                let off = u64::from_be_bytes(data[meta_start..meta_start + 8].try_into().ok()?);
                let sz = u32::from_be_bytes(data[meta_start + 8..meta_start + 12].try_into().ok()?)
                    as usize;
                (off, sz)
            } else {
                let off = u64::from(u32::from_be_bytes(
                    data[meta_start..meta_start + 4].try_into().ok()?,
                ));
                let sz = u32::from_be_bytes(data[meta_start + 4..meta_start + 8].try_into().ok()?)
                    as usize;
                (off, sz)
            };
            if size == 0 || size > MAX_DEF_BYTES {
                return None;
            }
            return Some((offset, size));
        }
        pos = meta_start + tail_len;
    }
    None
}

fn read_plain_dict(path: &Path, offset: u64, size: usize) -> Option<String> {
    let mut file = File::open(path).ok()?;
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = vec![0u8; size];
    file.read_exact(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn read_dictzip(path: &Path, offset: u64, size: usize) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 10];
    file.read_exact(&mut header).ok()?;
    if header[0] != 0x1f || header[1] != 0x8b || header[2] != 8 {
        return None;
    }
    let flags = header[3];
    if flags & 0x04 == 0 {
        return None;
    }
    let mut xlen_buf = [0u8; 2];
    file.read_exact(&mut xlen_buf).ok()?;
    let xlen = u16::from_le_bytes(xlen_buf) as usize;
    let mut extra = vec![0u8; xlen];
    file.read_exact(&mut extra).ok()?;
    let (chunk_len, chunks) = parse_dictzip_extra(&extra)?;
    if chunk_len == 0 || chunks.is_empty() {
        return None;
    }
    if flags & 0x08 != 0 {
        skip_cstr(&mut file)?;
    }
    if flags & 0x10 != 0 {
        skip_cstr(&mut file)?;
    }
    if flags & 0x02 != 0 {
        let mut crc = [0u8; 2];
        file.read_exact(&mut crc).ok()?;
    }
    let data_start = file.stream_position().ok()?;
    let first_chunk = (offset / chunk_len as u64) as usize;
    let last_offset = offset.checked_add(size as u64)?.checked_sub(1)?;
    let last_chunk = (last_offset / chunk_len as u64) as usize;
    if last_chunk >= chunks.len() || last_chunk - first_chunk > 8 {
        return None;
    }
    let mut compressed_offset = data_start;
    for &len in &chunks[..first_chunk] {
        compressed_offset = compressed_offset.checked_add(u64::from(len))?;
    }
    file.seek(SeekFrom::Start(compressed_offset)).ok()?;
    let mut unpacked = Vec::new();
    let mut comp_buf = Vec::new();
    for &len in &chunks[first_chunk..=last_chunk] {
        comp_buf.resize(usize::from(len), 0);
        file.read_exact(&mut comp_buf).ok()?;
        let mut decoder = DeflateDecoder::new(&comp_buf[..]);
        let _ = decoder.read_to_end(&mut unpacked);
    }
    let start_in_unpacked = (offset % chunk_len as u64) as usize;
    let end_in_unpacked = start_in_unpacked.checked_add(size)?;
    let slice = unpacked.get(start_in_unpacked..end_in_unpacked)?;
    Some(String::from_utf8_lossy(slice).into_owned())
}

fn parse_dictzip_extra(extra: &[u8]) -> Option<(usize, Vec<u16>)> {
    let mut pos = 0usize;
    while pos + 4 <= extra.len() {
        let si1 = extra[pos];
        let si2 = extra[pos + 1];
        let slen = u16::from_le_bytes([extra[pos + 2], extra[pos + 3]]) as usize;
        pos += 4;
        if pos + slen > extra.len() {
            return None;
        }
        if si1 == b'R' && si2 == b'A' && slen >= 6 {
            let sub = &extra[pos..pos + slen];
            let ver = u16::from_le_bytes([sub[0], sub[1]]);
            if ver != 1 {
                return None;
            }
            let chlen = u16::from_le_bytes([sub[2], sub[3]]) as usize;
            let chcnt = u16::from_le_bytes([sub[4], sub[5]]) as usize;
            if 6 + chcnt * 2 > sub.len() {
                return None;
            }
            let mut chunks = Vec::with_capacity(chcnt);
            for i in 0..chcnt {
                let base = 6 + i * 2;
                chunks.push(u16::from_le_bytes([sub[base], sub[base + 1]]));
            }
            return Some((chlen, chunks));
        }
        pos += slen;
    }
    None
}

fn skip_cstr(file: &mut File) -> Option<()> {
    let mut byte = [0u8; 1];
    for _ in 0..4096 {
        file.read_exact(&mut byte).ok()?;
        if byte[0] == 0 {
            return Some(());
        }
    }
    None
}

fn format_stardict_lines(raw: &str, max_lines: usize) -> Vec<String> {
    let stripped = strip_markup(raw);
    let mut out = Vec::new();
    for line in stripped.lines() {
        let cleaned = clean_inline(line);
        let cleaned = cleaned.trim_start_matches(['-', '*', '•', ' ']).trim();
        if cleaned.is_empty() || cleaned.starts_with('@') {
            continue;
        }
        out.push(cleaned.to_owned());
        if out.len() >= max_lines {
            break;
        }
    }
    if out.is_empty() {
        let fallback = clean_inline(&stripped);
        if !fallback.is_empty() {
            out.push(fallback);
        }
    }
    out
}

fn strip_markup(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            for next in chars.by_ref() {
                if next == '>' {
                    break;
                }
                if tag.len() < 16 {
                    tag.push(next.to_ascii_lowercase());
                }
            }
            let name = tag.trim_start_matches('/');
            if name.starts_with("br") || name == "p" || name == "div" || name == "li" {
                out.push('\n');
            }
        } else if ch == '&' {
            let mut entity = String::new();
            while let Some(&next) = chars.peek() {
                chars.next();
                if next == ';' || entity.len() >= 10 {
                    break;
                }
                entity.push(next);
            }
            match entity.as_str() {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" | "#39" => out.push('\''),
                "nbsp" => out.push(' '),
                _ => {}
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    fn assert_copy_hint(detail: &str, lang: Language) {
        let (name, hint) = strings(lang).calc_detail.split_once(" · ").unwrap();
        for prefix in [name, "Calculator", "Máy tính"] {
            assert!(!detail.contains(prefix), "{detail}");
        }
        assert!(detail.ends_with(&format!(" · {hint}")), "{detail}");
        match lang {
            Language::En => assert_eq!(hint, "Press Enter to copy"),
            Language::Vi => assert_eq!(hint, "Nhấn Enter để sao chép"),
            _ => {}
        }
    }

    #[test]
    fn parses_dictionary_prefixes_without_capturing_plain_words() {
        assert!(DictQuery::parse("dictionary").is_none());
        assert!(DictQuery::parse("event").is_none());
        assert!(DictQuery::parse("video").is_none());

        let q1 = DictQuery::parse("dict ephemeral").unwrap();
        assert_eq!(q1.direction, Direction::Auto);
        assert_eq!(q1.term, "ephemeral");
        assert!(q1.ready());

        let q2 = DictQuery::parse("ev bank").unwrap();
        assert_eq!(q2.direction, Direction::Pair("en", "vi"));
        assert_eq!(q2.term, "bank");

        let q3 = DictQuery::parse("ve phát triển").unwrap();
        assert_eq!(q3.direction, Direction::Pair("vi", "en"));
        assert_eq!(q3.term, "phát triển");

        let q4 = DictQuery::parse("td ").unwrap();
        assert!(!q4.ready());
    }

    #[test]
    fn parses_google_dictionary_json_for_en_vi_and_en_definitions() {
        let sample = r#"{
            "sentences": [
                {"trans": "không lâu", "orig": "ephemeral"},
                {"src_translit": "\u0259\u02C8fem(\u0259)r\u0259l"}
            ],
            "src": "en",
            "dict": [
                {"pos": "adjective", "terms": ["không lâu", "mau tàn", "ngắn ngủi"]}
            ]
        }"#;
        let parsed = parse_translate_json(sample).unwrap();
        assert_eq!(parsed.translation, "không lâu");
        assert_eq!(parsed.phonetic, "əˈfem(ə)rəl");
        let items = build_online_candidates("ephemeral", &parsed, "vi", Language::Vi);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "không lâu");
        assert!(items[0].detail.contains("/əˈfem(ə)rəl/"));
        assert!(items[0].detail.contains("Anh → Việt"));
        for setting in crate::i18n::ALL_SETTINGS.into_iter().skip(1) {
            let lang = setting.resolve();
            let translated = build_online_candidates("ephemeral", &parsed, "vi", lang);
            assert_copy_hint(&translated[0].detail, lang);
        }
        assert_eq!(items[1].name, "không lâu, mau tàn, ngắn ngủi");
        assert!(items[1].detail.contains("Tính từ"));

        let mono = r#"{
            "sentences": [
                {"trans": "ephemeral", "orig": "ephemeral"},
                {"src_translit": "\u0259\u02C8fem(\u0259)r\u0259l"}
            ],
            "src": "en",
            "definitions": [
                {"pos": "adjective", "entry": [{"gloss": "lasting for a very short time."}]}
            ]
        }"#;
        let parsed_mono = parse_translate_json(mono).unwrap();
        let mono_items = build_online_candidates("ephemeral", &parsed_mono, "en", Language::En);
        assert_eq!(mono_items.len(), 1);
        assert_eq!(mono_items[0].name, "lasting for a very short time.");
        assert!(mono_items[0].detail.contains("/əˈfem(ə)rəl/"));
    }

    #[test]
    fn reads_offline_stardict_plain_and_dictzip_archives() {
        let root = std::env::temp_dir().join(format!("gonavo-stardict-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let def_bytes = b"@hello\n- xin ch\xc3\xa0o<br>- l\xe1\xbb\x9di ch\xc3\xa0o";
        let mut idx = Vec::new();
        idx.extend_from_slice(b"hello\0");
        idx.extend_from_slice(&0u32.to_be_bytes());
        idx.extend_from_slice(&(def_bytes.len() as u32).to_be_bytes());

        fs::write(
            root.join("ev.ifo"),
            "StarDict's dict ifo file\nversion=2.4.2\nbookname=Anh - Việt\nwordcount=1\n",
        )
        .unwrap();
        fs::write(root.join("ev.idx"), &idx).unwrap();
        fs::write(root.join("ev.dict"), def_bytes).unwrap();

        let plain_hits = lookup_stardict_dir(&root, "Hello", Language::Vi);
        assert_eq!(plain_hits.len(), 2);
        assert_eq!(plain_hits[0].name, "xin chào");
        assert!(plain_hits[0].detail.contains("Anh - Việt"));
        for setting in crate::i18n::ALL_SETTINGS.into_iter().skip(1) {
            let lang = setting.resolve();
            let hits = lookup_stardict_dir(&root, "Hello", lang);
            assert_eq!(hits.len(), 2);
            for hit in hits {
                assert_copy_hint(&hit.detail, lang);
            }
        }

        fs::remove_file(root.join("ev.dict")).unwrap();
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(def_bytes).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut dz = vec![0x1f, 0x8b, 8, 0x04, 0, 0, 0, 0, 0, 3];
        let extra_len: u16 = 4 + 6 + 2;
        dz.extend_from_slice(&extra_len.to_le_bytes());
        dz.extend_from_slice(b"RA");
        dz.extend_from_slice(&8u16.to_le_bytes());
        dz.extend_from_slice(&1u16.to_le_bytes());
        dz.extend_from_slice(&58315u16.to_le_bytes());
        dz.extend_from_slice(&1u16.to_le_bytes());
        dz.extend_from_slice(&(compressed.len() as u16).to_le_bytes());
        dz.extend_from_slice(&compressed);
        fs::write(root.join("ev.dict.dz"), &dz).unwrap();

        let dz_hits = lookup_stardict_dir(&root, "hello", Language::Vi);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(dz_hits.len(), 2);
        assert_eq!(dz_hits[0].name, "xin chào");
        assert_eq!(dz_hits[1].name, "lời chào");
    }
}

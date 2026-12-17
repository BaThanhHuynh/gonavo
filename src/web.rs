use crate::catalog::fold;
use crate::i18n::{Language, format_site_search, format_web_search, strings};
use crate::launcher::{Candidate, Kind};
use crate::pipe::wide;
use std::collections::HashSet;
use std::ffi::{OsString, c_void};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};

pub const MAX_ITEMS: usize = 5;
const MAX_BODY: usize = 64 * 1024;
const MAX_SITES_BYTES: u64 = 64 * 1024;
const MAX_CUSTOM_SITES: usize = 200;
const SUGGEST_HOST: &str = "suggestqueries.google.com";
const SITES_TEMPLATE: &str = "# Custom web search keywords for Gonavo (one per line):\r\n\
# keyword = Site Name | https://example.com/search?q={query}\r\n\
# Placeholders: {query}, {0}, or %s ({lang} for interface language)\r\n\
#\r\n\
# Examples (remove the leading # to enable):\r\n\
# r = Reddit | https://www.reddit.com/search/?q={query}\r\n\
# so = Stack Overflow | https://stackoverflow.com/search?q={query}\r\n\
# npm = npm | https://www.npmjs.com/search?q={query}\r\n\
# crates = crates.io | https://crates.io/search?q={query}\r\n\
# per = Perplexity | https://www.perplexity.ai/search?q={query}\r\n";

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

pub fn encode_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0f) as usize] as char);
            }
        }
    }
    out
}

pub fn search_url(query: &str) -> String {
    format!("https://www.google.com/search?q={}", encode_query(query))
}

pub fn direct_url(query: &str) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    {
        let host = rest.split('/').next().unwrap_or("");
        let valid = !host.is_empty()
            && !host.starts_with('.')
            && !host.ends_with('.')
            && (host == "localhost"
                || host.starts_with("localhost:")
                || host.contains('.')
                || host.contains(':'));
        return valid.then(|| trimmed.to_owned());
    }
    if let Some(rest) = lower.strip_prefix("www.") {
        let host = rest.split('/').next().unwrap_or("");
        if let Some((name, tld)) = host.rsplit_once('.')
            && !name.is_empty()
            && !name.starts_with('.')
            && tld.len() >= 2
            && tld.bytes().all(|b| b.is_ascii_alphabetic())
        {
            return Some(format!("https://{trimmed}"));
        }
    }
    None
}

pub fn direct_candidate(query: &str, lang: Language) -> Option<Candidate> {
    let url = direct_url(query)?;
    Some(Candidate {
        name: url.clone(),
        detail: strings(lang).web_direct_detail.to_owned(),
        kind: Kind::Web,
        target: OsString::from(url),
        shell_item: None,
        keywords: "",
    })
}

pub struct SiteSearch {
    pub keyword: &'static str,
    pub site: &'static str,
    url: &'static str,
}

pub const SITE_SEARCHES: [SiteSearch; 4] = [
    SiteSearch {
        keyword: "yt",
        site: "YouTube",
        url: "https://www.youtube.com/results?search_query={0}",
    },
    SiteSearch {
        keyword: "maps",
        site: "Google Maps",
        url: "https://www.google.com/maps/search/?api=1&query={0}",
    },
    SiteSearch {
        keyword: "wiki",
        site: "Wikipedia",
        url: "https://{lang}.wikipedia.org/w/index.php?search={0}",
    },
    SiteSearch {
        keyword: "gh",
        site: "GitHub",
        url: "https://github.com/search?q={0}",
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomSite {
    pub keyword: String,
    pub site: String,
    pub url: String,
}

pub fn sites_path() -> Option<PathBuf> {
    Some(crate::settings::path()?.parent()?.join("sites.ini"))
}

pub fn ensure_sites_file() -> io::Result<PathBuf> {
    let path = sites_path().ok_or_else(|| io::Error::other("Missing settings directory"))?;
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, SITES_TEMPLATE)?;
    }
    Ok(path)
}

fn valid_keyword(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 24
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn valid_site_url(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    !host.is_empty()
        && !host.starts_with('.')
        && !raw.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn host_label(url: &str) -> String {
    let without_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let host = without_scheme.split('/').next().unwrap_or(without_scheme);
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

pub fn parse_custom_sites(text: &str) -> Vec<CustomSite> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            continue;
        };
        let keyword = left.trim().to_ascii_lowercase();
        if !valid_keyword(&keyword) || !seen.insert(keyword.clone()) {
            continue;
        }
        let (site, url) = match right.split_once('|') {
            Some((name, target)) => (name.trim().to_owned(), target.trim().to_owned()),
            None => {
                let target = right.trim().to_owned();
                (host_label(&target), target)
            }
        };
        if !valid_site_url(&url) {
            continue;
        }
        let site = if site.is_empty() {
            host_label(&url)
        } else {
            site
        };
        out.push(CustomSite { keyword, site, url });
        if out.len() >= MAX_CUSTOM_SITES {
            break;
        }
    }
    out
}

pub fn load_custom_sites() -> Vec<CustomSite> {
    let Some(path) = sites_path() else {
        return Vec::new();
    };
    let Ok(meta) = fs::metadata(&path) else {
        return Vec::new();
    };
    if meta.len() > MAX_SITES_BYTES {
        return Vec::new();
    }
    fs::read_to_string(&path)
        .map(|text| parse_custom_sites(&text))
        .unwrap_or_default()
}

pub fn site_search(query: &str) -> Option<(&'static SiteSearch, &str)> {
    let (word, rest) = query.trim_start().split_once(char::is_whitespace)?;
    let term = rest.trim();
    if term.is_empty() {
        return None;
    }
    SITE_SEARCHES
        .iter()
        .find(|site| site.keyword.eq_ignore_ascii_case(word))
        .map(|site| (site, term))
}

pub fn site_search_with<'a>(
    query: &'a str,
    custom: &'a [CustomSite],
) -> Option<(&'a str, &'a str, &'a str)> {
    let (word, rest) = query.trim_start().split_once(char::is_whitespace)?;
    let term = rest.trim();
    if term.is_empty() {
        return None;
    }
    if let Some(site) = custom
        .iter()
        .find(|site| site.keyword.eq_ignore_ascii_case(word))
    {
        return Some((site.site.as_str(), site.url.as_str(), term));
    }
    SITE_SEARCHES
        .iter()
        .find(|site| site.keyword.eq_ignore_ascii_case(word))
        .map(|site| (site.site, site.url, term))
}

pub fn site_candidate(query: &str, lang: Language) -> Option<Candidate> {
    site_candidate_with(query, lang, &[])
}

pub fn site_candidate_with(
    query: &str,
    lang: Language,
    custom: &[CustomSite],
) -> Option<Candidate> {
    let (site_name, template, term) = site_search_with(query, custom)?;
    let wiki_language = lang.code().split('-').next().unwrap_or("en");
    let encoded = encode_query(term);
    let url = if template.contains("{query}") || template.contains("{0}") || template.contains("%s")
    {
        template
            .replace("{lang}", wiki_language)
            .replace("{query}", &encoded)
            .replace("{0}", &encoded)
            .replace("%s", &encoded)
    } else {
        format!("{}{}", template.replace("{lang}", wiki_language), encoded)
    };
    Some(Candidate {
        name: format_site_search(lang, site_name, term),
        detail: strings(lang).web_search_detail.to_owned(),
        kind: Kind::Web,
        target: OsString::from(url),
        shell_item: None,
        keywords: "",
    })
}

pub fn suggest(query: &str, lang: Language) -> Vec<String> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let Some(body) = fetch(query, lang.google_hl()) else {
        return Vec::new();
    };
    parse_suggestions(&body)
}

fn fetch(query: &str, hl: &str) -> Option<String> {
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

    let host = wide(SUGGEST_HOST);
    let connection = Handle::new(unsafe {
        WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
    })?;

    let verb = wide("GET");
    let path = wide(&format!(
        "/complete/search?client=firefox&hl={}&ie=utf-8&oe=utf-8&q={}",
        hl,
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

pub fn candidates(query: &str, suggestions: &[String], lang: Language) -> Vec<Candidate> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let text = strings(lang);
    let mut items = Vec::with_capacity(MAX_ITEMS);
    let mut seen = HashSet::new();
    seen.insert(fold(query));
    items.push(Candidate {
        name: format_web_search(lang, query),
        detail: text.web_search_detail.to_owned(),
        kind: Kind::Web,
        target: OsString::from(search_url(query)),
        shell_item: None,
        keywords: "",
    });
    for suggestion in suggestions {
        if items.len() >= MAX_ITEMS {
            break;
        }
        let suggestion_text = suggestion.trim();
        if suggestion_text.is_empty() || !seen.insert(fold(suggestion_text)) {
            continue;
        }
        items.push(Candidate {
            name: suggestion_text.to_owned(),
            detail: text.web_suggestion_detail.to_owned(),
            kind: Kind::Web,
            target: OsString::from(search_url(suggestion_text)),
            shell_item: None,
            keywords: "",
        });
    }
    items
}

pub fn parse_suggestions(body: &str) -> Vec<String> {
    let mut parser = Parser::new(body);
    parser.skip_ws();
    if !parser.take(b'[') {
        return Vec::new();
    }
    parser.skip_ws();
    if parser.parse_string().is_none() {
        return Vec::new();
    }
    parser.skip_ws();
    if !parser.take(b',') {
        return Vec::new();
    }
    parser.skip_ws();
    if !parser.take(b'[') {
        return Vec::new();
    }
    let mut out = Vec::new();
    loop {
        parser.skip_ws();
        if parser.take(b']') {
            break;
        }
        let Some(item) = parser.parse_string() else {
            break;
        };
        if !item.trim().is_empty() {
            out.push(item);
        }
        parser.skip_ws();
        if parser.take(b',') {
            continue;
        }
        if parser.take(b']') {
            break;
        }
        break;
    }
    out
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn take(&mut self, expected: u8) -> bool {
        if self.bytes.get(self.pos) == Some(&expected) {
            self.pos += 1;
            true
        } else {
            false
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
        if !self.take(b'"') {
            return None;
        }
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if byte == b'"' {
                self.pos += 1;
                return Some(out);
            }
            if byte == b'\\' {
                self.pos += 1;
                let escaped = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match escaped {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let first = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&first) {
                            if self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u") {
                                self.pos += 2;
                                let second = self.parse_hex4()?;
                                if (0xDC00..=0xDFFF).contains(&second) {
                                    let code = 0x10000
                                        + (((first as u32 - 0xD800) << 10)
                                            | (second as u32 - 0xDC00));
                                    if let Some(ch) = char::from_u32(code) {
                                        out.push(ch);
                                    }
                                }
                            }
                        } else if let Some(ch) = char::from_u32(first as u32) {
                            out.push(ch);
                        }
                    }
                    _ => return None,
                }
            } else {
                let rest = std::str::from_utf8(&self.bytes[self.pos..]).ok()?;
                let ch = rest.chars().next()?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_keywords_search_the_named_site_with_the_rest_of_the_query() {
        let youtube = site_candidate("  YT  sơn tùng mtp ", Language::Vi).unwrap();
        assert_eq!(
            youtube.target.to_string_lossy(),
            "https://www.youtube.com/results?search_query=s%C6%A1n%20t%C3%B9ng%20mtp"
        );
        assert_eq!(youtube.name, "Tìm trên YouTube “sơn tùng mtp”");
        assert!(youtube.kind == Kind::Web);
        let wiki = site_candidate("wiki Hà Nội", Language::Vi).unwrap();
        assert!(
            wiki.target
                .to_string_lossy()
                .starts_with("https://vi.wikipedia.org/w/index.php?search=H%C3%A0")
        );
        let chinese = site_candidate("wiki rust", Language::ZhCn).unwrap();
        assert!(
            chinese
                .target
                .to_string_lossy()
                .starts_with("https://zh.wikipedia.org/")
        );
        assert!(
            site_candidate("maps cafe", Language::En)
                .unwrap()
                .target
                .to_string_lossy()
                .starts_with("https://www.google.com/maps/search/?api=1&query=cafe")
        );
        assert!(site_candidate("gh gonavo", Language::En).is_some());
        assert!(site_search("maps").is_none());
        assert!(site_search("yt   ").is_none());
        assert!(site_search("youtube cats").is_none());
        assert!(site_search("mapsx cafe").is_none());
    }

    #[test]
    fn encodes_ascii_spaces_punctuation_and_vietnamese() {
        assert_eq!(encode_query("hello world"), "hello%20world");
        assert_eq!(encode_query("a+b&c=d?e"), "a%2Bb%26c%3Dd%3Fe");
        assert_eq!(encode_query("thời tiết"), "th%E1%BB%9Di%20ti%E1%BA%BFt");
        assert_eq!(
            search_url("rust lang"),
            "https://www.google.com/search?q=rust%20lang"
        );
    }

    #[test]
    fn parses_google_firefox_suggestions_and_escapes() {
        let body =
            r#"["thoi tiet",["th\u1eddi ti\u1ebft","thời tiết hôm nay","a \"quoted\" \\ item"]]"#;
        assert_eq!(
            parse_suggestions(body),
            vec![
                "thời tiết".to_owned(),
                "thời tiết hôm nay".to_owned(),
                "a \"quoted\" \\ item".to_owned(),
            ]
        );
        assert!(parse_suggestions(r#"["q",[]]"#).is_empty());
        assert!(parse_suggestions("not json").is_empty());
    }

    #[test]
    fn parses_surrogate_pairs_in_json_strings() {
        let body = r#"["emoji",["sun \uD83D\uDE00"]]"#;
        assert_eq!(parse_suggestions(body), vec!["sun 😀".to_owned()]);
    }

    #[test]
    fn builds_deduplicated_candidates_capped_at_five() {
        let suggestions: Vec<String> = [
            "Thời tiết",
            "thời tiết hôm nay",
            "thời tiết hà nội",
            "thời tiết hà nội",
            "thời tiết tp hcm",
            "thời tiết đà nẵng",
            "thời tiết huế",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let items = candidates("thời tiết", &suggestions, Language::Vi);
        assert_eq!(items.len(), MAX_ITEMS);
        assert_eq!(items[0].name, "Tìm trên Google “thời tiết”");
        assert_eq!(items[1].name, "thời tiết hôm nay");
        assert_eq!(items[2].name, "thời tiết hà nội");
        assert_eq!(items[3].name, "thời tiết tp hcm");
        assert_eq!(items[4].name, "thời tiết đà nẵng");
        assert!(items.iter().all(|item| item.kind == Kind::Web));
    }

    #[test]
    fn recognizes_explicit_urls_without_confusing_filenames() {
        assert_eq!(
            direct_url("https://github.com/rust-lang/rust").as_deref(),
            Some("https://github.com/rust-lang/rust")
        );
        assert_eq!(
            direct_url("http://localhost:3000/test").as_deref(),
            Some("http://localhost:3000/test")
        );
        assert_eq!(
            direct_url("www.google.com").as_deref(),
            Some("https://www.google.com")
        );
        assert_eq!(direct_url("report.pdf"), None);
        assert_eq!(direct_url("index.html"), None);
        assert_eq!(direct_url("https://"), None);
        assert_eq!(direct_url("www.example.com extra"), None);
    }

    #[test]
    fn custom_site_keywords_parse_override_and_reject_unsafe_urls() {
        let sites = parse_custom_sites(
            "# comment\n\
             r = Reddit | https://www.reddit.com/search/?q={query}\n\
             so = https://stackoverflow.com/search?q=%s\n\
             yt = Custom YT | https://yewtu.be/search?q={0}\n\
             bad = Evil | javascript:alert(1)\n\
             bad2 = Local | file:///C:/Windows\n\
             r = Duplicate | https://example.com/?q={query}\n",
        );
        assert_eq!(sites.len(), 3);
        let reddit = site_candidate_with("r rust lang", Language::En, &sites).unwrap();
        assert_eq!(reddit.name, "Search Reddit “rust lang”");
        assert_eq!(
            reddit.target.to_string_lossy(),
            "https://www.reddit.com/search/?q=rust%20lang"
        );
        let so = site_candidate_with("so lifetime", Language::En, &sites).unwrap();
        assert_eq!(so.name, "Search stackoverflow.com “lifetime”");
        assert_eq!(
            so.target.to_string_lossy(),
            "https://stackoverflow.com/search?q=lifetime"
        );
        let yt = site_candidate_with("yt lofi", Language::En, &sites).unwrap();
        assert_eq!(
            yt.target.to_string_lossy(),
            "https://yewtu.be/search?q=lofi"
        );
        assert!(site_candidate_with("bad x", Language::En, &sites).is_none());
        assert!(site_candidate_with("gh gonavo", Language::En, &sites).is_some());
    }
}

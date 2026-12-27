use crate::catalog::EntryKind;
use crate::cli::{parse_size, parse_time_bound};
use std::ptr::null;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{
    DYNAMIC_TIME_ZONE_INFORMATION, FileTimeToSystemTime, SystemTimeToFileTime,
    TzSpecificLocalTimeToSystemTimeEx,
};

const DAY: u32 = 86_400;
const TICKS_PER_SECOND: u64 = 10_000_000;
const UNIX_EPOCH_SECS: u64 = 11_644_473_600;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    pub terms: String,
    pub scope: Option<String>,
    pub kind: EntryKind,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub modified_after: Option<u32>,
    pub modified_before: Option<u32>,
}

impl Filters {
    pub fn is_constrained(&self) -> bool {
        self.scope.is_some()
            || self.kind != EntryKind::Any
            || self.min_size.is_some()
            || self.max_size.is_some()
            || self.modified_after.is_some()
            || self.modified_before.is_some()
    }

    pub fn is_searchable(&self) -> bool {
        !self.terms.trim().is_empty() || self.is_constrained()
    }
}

pub fn has_filter(text: &str) -> bool {
    parse(text).is_some()
}

pub fn keywords(text: &str) -> String {
    parse(text).map_or_else(|| text.to_owned(), |filters| filters.terms)
}

pub fn parse(text: &str) -> Option<Filters> {
    if crate::content::is_content_query(text) {
        return None;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default();
    parse_at(text, now)
}

pub fn parse_at(text: &str, now: u64) -> Option<Filters> {
    let mut filters = Filters::default();
    let mut terms: Vec<String> = Vec::new();
    let mut matched = false;
    for token in split_tokens(text) {
        match apply(&mut filters, &token, now) {
            Some(rest) => {
                matched = true;
                if !rest.is_empty() {
                    terms.push(rest);
                }
            }
            None => terms.push(token),
        }
    }
    if !matched {
        return None;
    }
    filters.terms = terms.join(" ");
    Some(filters)
}

pub fn is_path_like(value: &str) -> bool {
    let bytes = value.as_bytes();
    match bytes {
        [letter, b':', rest @ ..] if letter.is_ascii_alphabetic() => {
            rest.is_empty() || matches!(rest[0], b'\\' | b'/')
        }
        [b'\\', b'\\', ..] | [b'~', ..] | [b'%', ..] => true,
        [b'"', ..] => is_path_like(value.trim_start_matches('"')),
        _ => false,
    }
}

pub fn scope_token(token: &str) -> Option<String> {
    let (key, value) = token.split_once(':')?;
    if !key.eq_ignore_ascii_case("in") {
        return None;
    }
    let value = unquote(value);
    is_path_like(value).then(|| value.to_owned())
}

pub fn split_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for ch in text.chars() {
        if ch == '"' {
            quoted = !quoted;
            current.push(ch);
        } else if ch.is_whitespace() && !quoted {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn unquote(value: &str) -> &str {
    let value = value.strip_prefix('"').unwrap_or(value);
    value.strip_suffix('"').unwrap_or(value)
}

fn apply(filters: &mut Filters, token: &str, now: u64) -> Option<String> {
    let (key, value) = token.split_once(':')?;
    if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return None;
    }
    match key.to_ascii_lowercase().as_str() {
        "in" => {
            let scope = scope_token(token)?;
            filters.scope = Some(scope);
            Some(String::new())
        }
        "folder" | "folders" => {
            filters.kind = EntryKind::Folders;
            Some(unquote(value).to_owned())
        }
        "file" | "files" => {
            filters.kind = EntryKind::Files;
            Some(unquote(value).to_owned())
        }
        "size" => {
            apply_size(filters, value);
            Some(String::new())
        }
        "modified" | "date" => {
            apply_modified(filters, value, now);
            Some(String::new())
        }
        _ => None,
    }
}

fn split_operator(value: &str) -> (&str, &str) {
    for operator in [">=", "<=", ">", "<", "="] {
        if let Some(rest) = value.strip_prefix(operator) {
            return (operator, rest);
        }
    }
    ("", value)
}

fn apply_size(filters: &mut Filters, value: &str) {
    let (operator, amount) = split_operator(value);
    let Ok(bytes) = parse_size(amount) else {
        return;
    };
    match operator {
        "<" => filters.max_size = Some(bytes.saturating_sub(1)),
        "<=" => filters.max_size = Some(bytes),
        "=" => {
            filters.min_size = Some(bytes);
            filters.max_size = Some(bytes);
        }
        ">" => filters.min_size = Some(bytes.saturating_add(1)),
        _ => filters.min_size = Some(bytes),
    }
}

fn apply_modified(filters: &mut Filters, value: &str, now: u64) {
    let (operator, amount) = split_operator(value);
    if amount.contains('-') {
        let day = local_day(amount, None).or_else(|| {
            let start = parse_time_bound(amount, now, false).ok()?;
            (amount.len() > 10).then(|| (start, start.saturating_add(DAY)))
        });
        let Some((start, end)) = day else {
            return;
        };
        match operator {
            ">" | ">=" => filters.modified_after = Some(start),
            "<" | "<=" => filters.modified_before = Some(start.saturating_sub(1)),
            _ => {
                filters.modified_after = Some(start);
                filters.modified_before = Some(end.saturating_sub(1));
            }
        }
    } else {
        let Ok(bound) = parse_time_bound(amount, now, false) else {
            return;
        };
        match operator {
            ">" | ">=" => filters.modified_before = Some(bound),
            _ => filters.modified_after = Some(bound),
        }
    }
}

fn local_day(text: &str, zone: Option<&DYNAMIC_TIME_ZONE_INFORMATION>) -> Option<(u32, u32)> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || (year.len(), month.len(), day.len()) != (4, 2, 2) {
        return None;
    }
    let midnight = SYSTEMTIME {
        wYear: year.parse().ok()?,
        wMonth: month.parse().ok()?,
        wDay: day.parse().ok()?,
        ..Default::default()
    };
    let start = ticks(&midnight)?;
    let next = start + u64::from(DAY) * TICKS_PER_SECOND;
    Some((local_secs(start, zone)?, local_secs(next, zone)?))
}

fn ticks(time: &SYSTEMTIME) -> Option<u64> {
    let mut file = FILETIME::default();
    (unsafe { SystemTimeToFileTime(time, &mut file) } != 0)
        .then(|| u64::from(file.dwHighDateTime) << 32 | u64::from(file.dwLowDateTime))
}

fn local_secs(local: u64, zone: Option<&DYNAMIC_TIME_ZONE_INFORMATION>) -> Option<u32> {
    let file = FILETIME {
        dwLowDateTime: local as u32,
        dwHighDateTime: (local >> 32) as u32,
    };
    let (mut time, mut utc) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let zone = zone.map_or(null(), std::ptr::from_ref);
    let converted = unsafe {
        FileTimeToSystemTime(&file, &mut time) != 0
            && TzSpecificLocalTimeToSystemTimeEx(zone, &time, &mut utc) != 0
    };
    if !converted {
        return None;
    }
    let secs = (ticks(&utc)? / TICKS_PER_SECOND).checked_sub(UNIX_EPOCH_SECS)?;
    u32::try_from(secs).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Time::GetDynamicTimeZoneInformation;

    const NOW: u64 = 1_800_000_000;

    #[test]
    fn plain_text_has_no_filters() {
        assert_eq!(parse_at("report .pdf", NOW), None);
        assert_eq!(parse_at("http://example.com", NOW), None);
        assert_eq!(parse_at("in: budget", NOW), None);
        assert_eq!(parse_at("in:budget", NOW), None);
    }

    #[test]
    fn scope_accepts_drive_and_quoted_paths() {
        let parsed = parse_at(r"in:D:\Projects report", NOW).unwrap();
        assert_eq!(parsed.scope.as_deref(), Some(r"D:\Projects"));
        assert_eq!(parsed.terms, "report");
        let quoted = parse_at(r#"in:"D:\My Projects" .rs"#, NOW).unwrap();
        assert_eq!(quoted.scope.as_deref(), Some(r"D:\My Projects"));
        assert_eq!(quoted.terms, ".rs");
        let home = parse_at(r"IN:~\Downloads", NOW).unwrap();
        assert_eq!(home.scope.as_deref(), Some(r"~\Downloads"));
        assert!(home.is_searchable());
        assert_eq!(home.terms, "");
    }

    #[test]
    fn kind_keywords_keep_their_value_as_a_term() {
        let parsed = parse_at("folder:invoice 2024", NOW).unwrap();
        assert_eq!(parsed.kind, EntryKind::Folders);
        assert_eq!(parsed.terms, "invoice 2024");
        let files = parse_at("files: notes", NOW).unwrap();
        assert_eq!(files.kind, EntryKind::Files);
        assert_eq!(files.terms, "notes");
    }

    #[test]
    fn size_operators() {
        let parsed = parse_at("size:>100mb video", NOW).unwrap();
        assert_eq!(parsed.min_size, Some(100 * 1024 * 1024 + 1));
        assert_eq!(parsed.terms, "video");
        let range = parse_at("size:>=1gb size:<2gb", NOW).unwrap();
        assert_eq!(range.min_size, Some(1 << 30));
        assert_eq!(range.max_size, Some((2u64 << 30) - 1));
        let partial = parse_at("size:> movie", NOW).unwrap();
        assert!(!partial.is_constrained());
        assert_eq!(partial.terms, "movie");
    }

    #[test]
    fn modified_ages_and_dates() {
        let recent = parse_at("modified:7d", NOW).unwrap();
        assert_eq!(recent.modified_after, Some((NOW - 7 * 86_400) as u32));
        let old = parse_at("modified:>30d", NOW).unwrap();
        assert_eq!(old.modified_before, Some((NOW - 30 * 86_400) as u32));
        assert_eq!(old.modified_after, None);
        let day = parse_at("date:2026-01-05", NOW).unwrap();
        let start = day.modified_after.unwrap();
        assert_eq!(day.modified_before, Some(start + DAY - 1));
        let before = parse_at("modified:<2026-01-05", NOW).unwrap();
        assert_eq!(before.modified_before, Some(start - 1));
    }

    #[test]
    fn dates_cover_the_local_day() {
        let mut vietnam = DYNAMIC_TIME_ZONE_INFORMATION {
            Bias: -420,
            ..Default::default()
        };
        for (unit, letter) in vietnam
            .TimeZoneKeyName
            .iter_mut()
            .zip("SE Asia Standard Time".encode_utf16())
        {
            *unit = letter;
        }
        let (start, end) = local_day("2026-01-05", Some(&vietnam)).unwrap();
        let utc = |text| parse_time_bound(text, NOW, false).unwrap();
        assert_eq!(start, utc("2026-01-04T17:00:00Z"));
        assert_eq!(end, utc("2026-01-05T17:00:00Z"));
        let half_past_six = utc("2026-01-04T23:30:00Z");
        assert!((start..end).contains(&half_past_six));
        let mut here = DYNAMIC_TIME_ZONE_INFORMATION::default();
        unsafe { GetDynamicTimeZoneInformation(&mut here) };
        assert_eq!(
            local_day("2026-07-05", None),
            local_day("2026-07-05", Some(&here))
        );
        assert_eq!(local_day("2026-02-30", Some(&vietnam)), None);
        assert_eq!(local_day("2026-1-5", None), None);
        assert_eq!(local_day("2026-01-05T00:00:00Z", None), None);
    }

    #[test]
    fn keywords_drop_filters_but_keep_content_queries() {
        assert_eq!(keywords(r"in:D:\Docs"), "");
        assert_eq!(keywords(r"in:D:\Docs size:>1mb report"), "report");
        assert_eq!(keywords("report"), "report");
        assert_eq!(parse(r"in: budget in:D:\Docs"), None);
        assert_eq!(keywords(r"in: budget in:D:\Docs"), r"in: budget in:D:\Docs");
    }

    #[test]
    fn path_like_values() {
        assert!(is_path_like(r"C:\"));
        assert!(is_path_like("D:"));
        assert!(is_path_like(r"\\server\share"));
        assert!(is_path_like("%USERPROFILE%"));
        assert!(!is_path_like("budget"));
        assert!(!is_path_like("c:budget"));
        assert!(!is_path_like(""));
    }
}

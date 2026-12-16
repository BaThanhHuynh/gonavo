use crate::catalog::fold;
use crate::launcher::Candidate;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegEnumValueW, RegOpenKeyExW,
};

const USER_ASSIST: [&str; 2] = [
    "{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}",
    "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}",
];
const OWN_WEIGHT: u32 = 3;
const LEARNED_LIMIT: usize = 500;

#[derive(Default, Clone)]
pub struct Learned {
    entries: Vec<(String, String, u32)>,
}

pub struct LearnedQuery {
    boosts: HashMap<String, u32>,
}

impl LearnedQuery {
    pub fn boost(&self, target: &OsStr) -> u32 {
        if self.boosts.is_empty() {
            return 0;
        }
        let key = target.to_string_lossy().to_lowercase();
        self.boosts.get(&key).copied().unwrap_or(0)
    }
}

impl Learned {
    pub fn load() -> Self {
        Self {
            entries: parse_learned(&read_learned()),
        }
    }

    pub fn add(&mut self, query: &str, target: &OsStr) {
        let query = fold(query.trim());
        let target = target.to_string_lossy().into_owned();
        if query.is_empty()
            || target.is_empty()
            || query.contains(['\t', '\n', '\r'])
            || target.contains(['\t', '\n', '\r'])
        {
            return;
        }
        let target_lower = target.to_lowercase();
        match self
            .entries
            .iter_mut()
            .find(|(q, t, _)| *q == query && t.to_lowercase() == target_lower)
        {
            Some((_, stored, count)) => {
                *stored = target;
                *count = count.saturating_add(1);
            }
            None => self.entries.push((query, target, 1)),
        }
        if self.entries.len() > LEARNED_LIMIT {
            self.entries.sort_by_key(|entry| std::cmp::Reverse(entry.2));
            self.entries.truncate(LEARNED_LIMIT);
        }
    }

    pub fn prepare(&self, query: &str) -> LearnedQuery {
        let query = fold(query.trim());
        if query.is_empty() || self.entries.is_empty() {
            return LearnedQuery {
                boosts: HashMap::new(),
            };
        }
        let mut counts: HashMap<String, (u32, u32)> = HashMap::new();
        for (stored_query, stored_target, count) in &self.entries {
            let is_exact = *stored_query == query;
            let is_prefix = !is_exact && query.len() >= 2 && stored_query.starts_with(&query);
            if !is_exact && !is_prefix {
                continue;
            }
            let entry = counts.entry(stored_target.to_lowercase()).or_default();
            if is_exact {
                entry.0 = entry.0.saturating_add(*count);
            } else {
                entry.1 = entry.1.saturating_add(*count);
            }
        }
        let boosts = counts
            .into_iter()
            .map(|(target, (exact, prefix))| {
                let score = if exact > 0 {
                    exact.saturating_mul(100).saturating_add(prefix)
                } else {
                    prefix
                };
                (target, score)
            })
            .collect();
        LearnedQuery { boosts }
    }

    pub fn boost(&self, query: &str, target: &OsStr) -> u32 {
        let query = fold(query.trim());
        if query.is_empty() || self.entries.is_empty() {
            return 0;
        }
        let mut target_lower: Option<String> = None;
        let mut exact = 0u32;
        let mut prefix = 0u32;
        for (stored_query, stored_target, count) in &self.entries {
            let is_exact = *stored_query == query;
            let is_prefix = !is_exact && query.len() >= 2 && stored_query.starts_with(&query);
            if !is_exact && !is_prefix {
                continue;
            }
            let want = target_lower.get_or_insert_with(|| target.to_string_lossy().to_lowercase());
            if stored_target.to_lowercase() != *want {
                continue;
            }
            if is_exact {
                exact = exact.saturating_add(*count);
            } else {
                prefix = prefix.saturating_add(*count);
            }
        }
        if exact > 0 {
            exact.saturating_mul(100).saturating_add(prefix)
        } else {
            prefix
        }
    }

    pub fn targets_for(&self, query: &str) -> Vec<String> {
        let query = fold(query.trim());
        if query.is_empty() {
            return Vec::new();
        }
        let mut ranked: Vec<(u32, &str)> = Vec::new();
        for (stored_query, stored_target, count) in &self.entries {
            let weight = if *stored_query == query {
                count.saturating_mul(100)
            } else if query.len() >= 2 && stored_query.starts_with(&query) {
                *count
            } else {
                0
            };
            if weight > 0 {
                ranked.push((weight, stored_target.as_str()));
            }
        }
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let mut out = Vec::new();
        for (_, target) in ranked {
            let lower = target.to_lowercase();
            if !out
                .iter()
                .any(|existing: &String| existing.to_lowercase() == lower)
            {
                out.push(target.to_owned());
                if out.len() >= 5 {
                    break;
                }
            }
        }
        out
    }
}

pub fn record_learned(query: &str, target: &OsStr) {
    let Some(path) = learned_path() else { return };
    let mut learned = Learned::load();
    let before = learned.entries.clone();
    learned.add(query, target);
    if learned.entries == before {
        return;
    }
    let text: String = learned
        .entries
        .iter()
        .map(|(q, t, count)| format!("{count}\t{q}\t{t}\n"))
        .collect();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let temporary = path.with_extension("tmp");
    if fs::write(&temporary, text).is_ok() && fs::rename(&temporary, &path).is_err() {
        let _ = fs::remove_file(&temporary);
    }
}

fn learned_path() -> Option<PathBuf> {
    crate::settings::data_dir().map(|root| root.join("learned.txt"))
}

fn read_learned() -> String {
    learned_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_default()
}

fn parse_learned(text: &str) -> Vec<(String, String, u32)> {
    text.lines()
        .filter_map(|line| {
            let (count, rest) = line.split_once('\t')?;
            let (query, target) = rest.split_once('\t')?;
            let count = count.trim().parse().ok()?;
            (!query.is_empty() && !target.is_empty())
                .then(|| (fold(query), target.to_owned(), count))
        })
        .collect()
}

#[derive(Default)]
pub struct Usage {
    counts: HashMap<String, u32>,
}

impl Usage {
    pub fn load() -> Self {
        let mut counts = user_assist();
        for (target, opens) in parse_opens(&read_opens()) {
            add(&mut counts, &target, opens.saturating_mul(OWN_WEIGHT));
        }
        Self { counts }
    }

    pub fn score(&self, item: &Candidate) -> u32 {
        if self.counts.is_empty() {
            return 0;
        }
        let target = item.target.to_string_lossy().to_lowercase();
        if let Some(&count) = self.counts.get(&target)
            && count > 0
        {
            return count;
        }
        let file = leaf(&target);
        if file != target
            && let Some(&count) = self.counts.get(file)
            && count > 0
        {
            return count;
        }
        let shortcut = format!("{}.lnk", item.name.to_lowercase());
        self.counts.get(&shortcut).copied().unwrap_or(0)
    }

    pub fn most_used(&self, apps: &[Candidate], limit: usize) -> Vec<Candidate> {
        let mut scored: Vec<(u32, &Candidate)> = apps
            .iter()
            .map(|item| (self.score(item), item))
            .filter(|(score, _)| *score > 0)
            .collect();
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| fold(&a.1.name).cmp(&fold(&b.1.name)))
        });
        scored
            .into_iter()
            .take(limit)
            .map(|(_, item)| item.clone())
            .collect()
    }
}

pub fn record(target: &OsStr) {
    let Some(path) = opens_path() else { return };
    let key = target.to_string_lossy().to_lowercase();
    if key.is_empty() || key.contains(['\t', '\n', '\r']) {
        return;
    }
    let mut opens = parse_opens(&read_opens());
    match opens.iter_mut().find(|(existing, _)| *existing == key) {
        Some((_, count)) => *count = count.saturating_add(1),
        None => opens.push((key, 1)),
    }
    let text: String = opens
        .iter()
        .map(|(target, count)| format!("{count}\t{target}\n"))
        .collect();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let temporary = path.with_extension("tmp");
    if fs::write(&temporary, text).is_ok() && fs::rename(&temporary, &path).is_err() {
        let _ = fs::remove_file(&temporary);
    }
}

fn opens_path() -> Option<PathBuf> {
    crate::settings::data_dir().map(|root| root.join("usage.txt"))
}

fn read_opens() -> String {
    opens_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_default()
}

fn parse_opens(text: &str) -> Vec<(String, u32)> {
    text.lines()
        .filter_map(|line| {
            let (count, target) = line.split_once('\t')?;
            let count = count.trim().parse().ok()?;
            (!target.is_empty()).then(|| (target.to_lowercase(), count))
        })
        .collect()
}

fn leaf(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
}

fn add(counts: &mut HashMap<String, u32>, key: &str, count: u32) {
    *counts.entry(key.to_owned()).or_insert(0) += count;
    let file = leaf(key);
    if file != key {
        *counts.entry(file.to_owned()).or_insert(0) += count;
    }
}

fn rot13(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'a'..='z' => (((c as u8 - b'a' + 13) % 26) + b'a') as char,
            'A'..='Z' => (((c as u8 - b'A' + 13) % 26) + b'A') as char,
            _ => c,
        })
        .collect()
}

fn user_assist() -> HashMap<String, u32> {
    let mut counts = HashMap::new();
    for guid in USER_ASSIST {
        let path: Vec<u16> = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist\\{guid}\\Count"
        )
        .encode_utf16()
        .chain([0])
        .collect();
        let mut key: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut key) }
            != ERROR_SUCCESS
        {
            continue;
        }
        for index in 0.. {
            let mut name = [0u16; 1024];
            let mut name_len = name.len() as u32;
            let mut data = [0u8; 128];
            let mut data_len = data.len() as u32;
            let status = unsafe {
                RegEnumValueW(
                    key,
                    index,
                    name.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    data.as_mut_ptr(),
                    &mut data_len,
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status != ERROR_SUCCESS || data_len < 8 {
                continue;
            }
            let count = i32::from_le_bytes([data[4], data[5], data[6], data[7]]);
            if !(1..=100_000).contains(&count) {
                continue;
            }
            let decoded = rot13(&String::from_utf16_lossy(&name[..name_len as usize]));
            add(&mut counts, &decoded.to_lowercase(), count as u32);
        }
        unsafe { RegCloseKey(key) };
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::Kind;
    use std::ffi::OsString;

    fn app(name: &str, target: &str) -> Candidate {
        Candidate {
            name: name.to_owned(),
            detail: String::new(),
            kind: Kind::Application,
            target: OsString::from(target),
            shell_item: None,
            keywords: "",
        }
    }

    #[test]
    fn decodes_rot13_names() {
        assert_eq!(
            rot13("Zvpebfbsg.Jvaqbjf.Rkcybere"),
            "Microsoft.Windows.Explorer"
        );
    }

    #[test]
    fn matches_by_target_file_or_shortcut_and_ranks_by_count() {
        let mut usage = Usage::default();
        add(&mut usage.counts, "chrome", 40);
        add(&mut usage.counts, r"{guid}\microsoft vs code\code.exe", 25);
        add(&mut usage.counts, r"{guid}\accessories\paint.lnk", 9);
        let apps = [
            app("Paint", "Microsoft.Paint_8wekyb3d8bbwe!App"),
            app("Code", r"C:\Tools\Code.exe"),
            app("Google Chrome", "Chrome"),
            app("Unused", "Unused"),
        ];
        let names: Vec<_> = usage
            .most_used(&apps, 7)
            .into_iter()
            .map(|item| item.name)
            .collect();
        assert_eq!(names, ["Google Chrome", "Code", "Paint"]);
    }

    #[test]
    fn parses_own_opens_and_skips_bad_lines() {
        let opens = parse_opens("3\tChrome\nbad\n\tx\n2\tC:\\A.lnk\n");
        assert_eq!(
            opens,
            [("chrome".to_owned(), 3), ("c:\\a.lnk".to_owned(), 2)]
        );
    }

    #[test]
    fn learns_query_choices_and_boosts_exact_and_prefix_queries() {
        let mut learned = Learned::default();
        learned.add("bc", OsStr::new(r"D:\Docs\Bao cao.pdf"));
        learned.add("bc", OsStr::new(r"D:\Docs\Bao cao.pdf"));
        learned.add("bao cao", OsStr::new(r"D:\Docs\Bao cao.pdf"));
        assert_eq!(learned.boost("BC", OsStr::new(r"d:\docs\bao cao.pdf")), 200);
        assert_eq!(learned.boost("bao", OsStr::new(r"D:\Docs\Bao cao.pdf")), 1);
        assert_eq!(
            learned.targets_for("bc"),
            [r"D:\Docs\Bao cao.pdf".to_owned()]
        );
        let parsed = parse_learned("2\tbc\tD:\\Docs\\Bao cao.pdf\nbad\n");
        assert_eq!(
            parsed,
            [("bc".to_owned(), r"D:\Docs\Bao cao.pdf".to_owned(), 2)]
        );
        for probe in ["bc", "BC", "bao", "b", "other"] {
            let prepared = learned.prepare(probe);
            for target in [
                OsStr::new(r"d:\docs\bao cao.pdf"),
                OsStr::new(r"D:\Docs\Bao cao.pdf"),
                OsStr::new(r"C:\other.txt"),
            ] {
                assert_eq!(
                    prepared.boost(target),
                    learned.boost(probe, target),
                    "mismatch for {probe:?} / {target:?}"
                );
            }
        }
    }
}

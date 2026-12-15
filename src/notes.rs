use crate::i18n::{ALL_SETTINGS, Language, LanguageSetting};

pub const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const MAX_SUMMARY: usize = 600;
const MAX_DETAIL: usize = 400;
const MAX_DETAILS: usize = 40;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub summary: String,
    pub details: Vec<String>,
}

impl Notes {
    pub fn is_empty(&self) -> bool {
        self.summary.is_empty() && self.details.is_empty()
    }
}

pub fn current(lang: Language) -> Notes {
    version_section(CHANGELOG, env!("CARGO_PKG_VERSION"))
        .map(|section| for_language(section, lang))
        .unwrap_or_default()
}

pub fn for_language(markdown: &str, lang: Language) -> Notes {
    let sections = language_sections(markdown);
    let pick = |wanted: Option<Language>| {
        sections
            .iter()
            .filter(|(language, _)| *language == wanted)
            .map(|(_, text)| parse(text))
            .find(|notes| !notes.is_empty())
    };
    pick(Some(lang))
        .or_else(|| pick(Some(Language::En)))
        .or_else(|| pick(None))
        .or_else(|| {
            sections
                .iter()
                .map(|(_, text)| parse(text))
                .find(|notes| !notes.is_empty())
        })
        .unwrap_or_default()
}

pub fn has_language(markdown: &str, lang: Language) -> bool {
    language_sections(markdown)
        .iter()
        .any(|(language, text)| *language == Some(lang) && !parse(text).is_empty())
}

pub fn version_section<'a>(changelog: &'a str, version: &str) -> Option<&'a str> {
    let mut start = None;
    let mut offset = 0;
    for line in changelog.split_inclusive('\n') {
        let line_start = offset;
        offset += line.len();
        let Some((2, title)) = heading(line) else {
            continue;
        };
        if let Some(begin) = start {
            return Some(changelog[begin..line_start].trim());
        }
        if names_version(title, version) {
            start = Some(offset);
        }
    }
    start.map(|begin| changelog[begin..].trim())
}

pub fn excerpt(text: &str, max_units: usize) -> String {
    if text.encode_utf16().count() <= max_units {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 1;
    for ch in text.chars() {
        if used + ch.len_utf16() > max_units {
            break;
        }
        used += ch.len_utf16();
        out.push(ch);
    }
    let mut out = out.trim_end().to_owned();
    out.push('\u{2026}');
    out
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim();
    let level = line.bytes().take_while(|&byte| byte == b'#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &line[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some((level, rest.trim().trim_end_matches('#').trim()))
}

fn names_version(title: &str, version: &str) -> bool {
    let title = title.trim_start_matches('[');
    let title = title
        .strip_prefix('v')
        .or_else(|| title.strip_prefix('V'))
        .unwrap_or(title);
    title
        .strip_prefix(version)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([']', ' ', '\t', '(']))
}

fn languages() -> impl Iterator<Item = Language> {
    ALL_SETTINGS.iter().filter_map(|setting| match setting {
        LanguageSetting::Fixed(language) => Some(*language),
        LanguageSetting::Auto => None,
    })
}

fn heading_language(title: &str) -> Option<Language> {
    let title = title.trim().to_lowercase();
    languages().find(|language| {
        title == language.native_name().to_lowercase()
            || title == language.code().to_lowercase()
            || title == english_name(*language)
    })
}

fn english_name(language: Language) -> &'static str {
    match language {
        Language::En => "english",
        Language::Vi => "vietnamese",
        Language::ZhCn => "chinese",
        Language::Ja => "japanese",
        Language::Ru => "russian",
        Language::Ko => "korean",
        Language::Es => "spanish",
        Language::Fr => "french",
        Language::De => "german",
    }
}

fn language_sections(markdown: &str) -> Vec<(Option<Language>, &str)> {
    let mut sections = Vec::new();
    let mut current = None;
    let mut begin = 0;
    let mut offset = 0;
    for line in markdown.split_inclusive('\n') {
        let line_start = offset;
        offset += line.len();
        if let Some(language) = heading(line).and_then(|(_, title)| heading_language(title)) {
            sections.push((current, &markdown[begin..line_start]));
            current = Some(language);
            begin = offset;
        }
    }
    sections.push((current, &markdown[begin..]));
    sections
}

fn bullet(line: &str) -> Option<&str> {
    if let Some(rest) = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("+ "))
    {
        return Some(rest);
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 3 {
        return None;
    }
    line[digits..]
        .strip_prefix(". ")
        .or_else(|| line[digits..].strip_prefix(") "))
}

fn is_rule(line: &str) -> bool {
    let compact: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
    compact.len() >= 3
        && (compact.bytes().all(|byte| byte == b'-')
            || compact.bytes().all(|byte| byte == b'*')
            || compact.bytes().all(|byte| byte == b'_'))
}

fn is_changelog_link(line: &str) -> bool {
    line.trim_start_matches(['*', '_'])
        .to_ascii_lowercase()
        .starts_with("full changelog")
}

fn strip_comments(line: &str, inside: &mut bool) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        if *inside {
            match rest.find("-->") {
                Some(end) => {
                    rest = &rest[end + 3..];
                    *inside = false;
                }
                None => return out,
            }
        } else {
            match rest.find("<!--") {
                Some(begin) => {
                    out.push_str(&rest[..begin]);
                    rest = &rest[begin + 4..];
                    *inside = true;
                }
                None => {
                    out.push_str(rest);
                    return out;
                }
            }
        }
    }
}

fn strip_summary(line: &str, inside: &mut bool) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        let lower = rest.to_ascii_lowercase();
        if *inside {
            match lower.find("</summary>") {
                Some(end) => {
                    rest = &rest[end + "</summary>".len()..];
                    *inside = false;
                }
                None => return out,
            }
        } else {
            let mut search = 0;
            let found = loop {
                let Some(pos) = lower[search..].find("<summary") else {
                    break None;
                };
                let start = search + pos;
                let after = start + "<summary".len();
                if let Some(rel_gt) = lower[after..].find('>') {
                    let next = lower.as_bytes().get(after).copied();
                    if matches!(next, Some(b'>' | b' ' | b'\t')) {
                        break Some((start, after + rel_gt + 1));
                    }
                }
                search = after;
            };
            match found {
                Some((begin, tag_end)) => {
                    out.push_str(&rest[..begin]);
                    rest = &rest[tag_end..];
                    *inside = true;
                }
                None => {
                    out.push_str(rest);
                    return out;
                }
            }
        }
    }
}

fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        if ch == '`' {
            let ticks = rest.bytes().take_while(|&byte| byte == b'`').count();
            let fence = &rest[..ticks];
            if let Some(end) = rest[ticks..].find(fence) {
                out.push_str(rest[ticks..ticks + end].trim());
                rest = &rest[ticks + end + ticks..];
            } else {
                rest = &rest[ticks..];
            }
            continue;
        }
        if (ch == '!' && rest[1..].starts_with('[')) || ch == '[' {
            let label = if ch == '!' { 2 } else { 1 };
            if let Some(close) = rest[label..].find(']') {
                let target = label + close + 1;
                if rest[target..].starts_with('(')
                    && let Some(end) = rest[target + 1..].find(')')
                {
                    out.push_str(&rest[label..label + close]);
                    rest = &rest[target + 1 + end + 1..];
                    continue;
                }
            }
        }
        if rest.starts_with("**") || rest.starts_with("__") {
            rest = &rest[2..];
            continue;
        }
        if ch == '<'
            && let Some(end) = rest.find('>')
        {
            let tag = &rest[1..end];
            if tag.starts_with("http://") || tag.starts_with("https://") {
                out.push_str(tag);
                rest = &rest[end + 1..];
                continue;
            }
            if is_html_tag(tag) {
                out.push(' ');
                rest = &rest[end + 1..];
                continue;
            }
        }
        if ch == '&' {
            let entity = [
                ("&amp;", '&'),
                ("&lt;", '<'),
                ("&gt;", '>'),
                ("&quot;", '"'),
                ("&#39;", '\''),
                ("&nbsp;", ' '),
            ]
            .into_iter()
            .find(|(name, _)| rest.starts_with(name));
            if let Some((name, value)) = entity {
                out.push(value);
                rest = &rest[name.len()..];
                continue;
            }
        }
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_html_tag(tag: &str) -> bool {
    let body = tag.trim_start_matches('/').trim_end_matches('/').trim();
    let (name, attributes) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
    let attributes = attributes.trim();
    (attributes.is_empty() || attributes.contains('='))
        && matches!(
            name.to_ascii_lowercase().as_str(),
            "a" | "b"
                | "br"
                | "code"
                | "details"
                | "div"
                | "em"
                | "i"
                | "img"
                | "kbd"
                | "p"
                | "span"
                | "strong"
                | "sub"
                | "summary"
                | "sup"
        )
}

fn limit(text: String, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text;
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out = out.trim_end().to_owned();
    out.push('\u{2026}');
    out
}

fn parse(markdown: &str) -> Notes {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut details: Vec<String> = Vec::new();
    let mut item: Option<String> = None;
    let mut paragraph: Option<String> = None;
    let mut in_comment = false;
    let mut in_summary = false;
    let mut in_code = false;
    let finish = |slot: &mut Option<String>, into: &mut Vec<String>| {
        if let Some(text) = slot.take().filter(|text| !text.is_empty()) {
            into.push(text);
        }
    };
    for raw in markdown.lines() {
        let line = strip_comments(raw, &mut in_comment);
        let line = strip_summary(&line, &mut in_summary);
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if line.is_empty() || heading(line).is_some() {
            finish(&mut item, &mut details);
            finish(&mut paragraph, &mut paragraphs);
            continue;
        }
        if is_rule(line) || is_changelog_link(line) {
            continue;
        }
        if let Some(rest) = bullet(line) {
            finish(&mut item, &mut details);
            finish(&mut paragraph, &mut paragraphs);
            item = Some(clean(rest));
            continue;
        }
        let text = clean(line);
        if text.is_empty() {
            continue;
        }
        let slot = if item.is_some() || !details.is_empty() {
            &mut item
        } else {
            &mut paragraph
        };
        if let Some(existing) = slot.as_mut() {
            existing.push(' ');
            existing.push_str(&text);
        } else {
            *slot = Some(text);
        }
    }
    finish(&mut item, &mut details);
    finish(&mut paragraph, &mut paragraphs);
    Notes {
        summary: limit(paragraphs.join("\n"), MAX_SUMMARY),
        details: details
            .into_iter()
            .take(MAX_DETAILS)
            .map(|detail| limit(detail, MAX_DETAIL))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
Intro line before languages.

### Tiếng Việt

Bản này giúp **xem trước** bản cập nhật.
Dòng thứ hai của tóm tắt.

- Thêm [trang Cập nhật](https://github.com/qivarnq3g/gonavo) riêng.
- Nút sao chép `email`,
  nối dòng tiếp theo.
<!-- ẩn -->

### English

Preview updates before installing.

1. Adds an **Updates** page.
2) Adds a copy button.

**Full Changelog**: https://github.com/qivarnq3g/gonavo/compare/v0.2.20...v0.2.21
";

    #[test]
    fn picks_the_section_for_the_interface_language() {
        let notes = for_language(SAMPLE, Language::Vi);
        assert_eq!(
            notes.summary,
            "Bản này giúp xem trước bản cập nhật. Dòng thứ hai của tóm tắt."
        );
        assert_eq!(
            notes.details,
            vec![
                "Thêm trang Cập nhật riêng.".to_owned(),
                "Nút sao chép email, nối dòng tiếp theo.".to_owned(),
            ]
        );
    }

    #[test]
    fn falls_back_to_english_then_to_untagged_text() {
        let notes = for_language(SAMPLE, Language::De);
        assert_eq!(notes.summary, "Preview updates before installing.");
        assert_eq!(
            notes.details,
            vec![
                "Adds an Updates page.".to_owned(),
                "Adds a copy button.".to_owned()
            ]
        );
        let plain = for_language("Just a fix.\n\n- One change\n", Language::Ja);
        assert_eq!(plain.summary, "Just a fix.");
        assert_eq!(plain.details, vec!["One change".to_owned()]);
        assert!(has_language(SAMPLE, Language::Vi));
        assert!(has_language(SAMPLE, Language::En));
        assert!(!has_language(SAMPLE, Language::Fr));
    }

    #[test]
    fn ignores_generated_links_rules_comments_and_code() {
        let notes = for_language(
            "<!-- hidden\nstill hidden -->\n---\n```\nlet x = 1;\n```\n**Full Changelog**: x\n",
            Language::En,
        );
        assert!(notes.is_empty());
        assert!(for_language("", Language::Vi).is_empty());
    }

    #[test]
    fn parses_collapsible_release_notes_without_leaking_summary_text() {
        let body = "\
English summary.

- English detail one.
- English detail two.

<details>
<summary>Other languages (Tiếng Việt, Deutsch)</summary>

### Tiếng Việt

Tóm tắt tiếng Việt.

- Chi tiết một.
- Chi tiết hai.

### Deutsch

Deutsche Zusammenfassung.

- Detail eins.
- Detail zwei.

</details>
";
        let en = for_language(body, Language::En);
        assert_eq!(en.summary, "English summary.");
        assert_eq!(
            en.details,
            vec![
                "English detail one.".to_owned(),
                "English detail two.".to_owned()
            ]
        );
        let vi = for_language(body, Language::Vi);
        assert_eq!(vi.summary, "Tóm tắt tiếng Việt.");
        assert_eq!(
            vi.details,
            vec!["Chi tiết một.".to_owned(), "Chi tiết hai.".to_owned()]
        );
        let de = for_language(body, Language::De);
        assert_eq!(de.summary, "Deutsche Zusammenfassung.");
        assert_eq!(
            de.details,
            vec!["Detail eins.".to_owned(), "Detail zwei.".to_owned()]
        );
        let fr = for_language(body, Language::Fr);
        assert_eq!(fr, en);
    }

    #[test]
    fn keeps_paragraphs_after_the_list_as_their_own_details() {
        let notes = for_language("Summary.\n\n- First\n\nClosing note.\n", Language::En);
        assert_eq!(notes.summary, "Summary.");
        assert_eq!(
            notes.details,
            vec!["First".to_owned(), "Closing note.".to_owned()]
        );
        let two = for_language("First paragraph.\n\nSecond paragraph.\n", Language::En);
        assert_eq!(two.summary, "First paragraph.\nSecond paragraph.");
    }

    #[test]
    fn cleans_inline_markdown_without_touching_plain_symbols() {
        assert_eq!(
            clean("Use `200 * 15%` and __bold__ &amp; ![logo](a.png) <br> <https://x.dev> a_b"),
            "Use 200 * 15% and bold & logo https://x.dev a_b"
        );
        assert_eq!(clean("Literal [brackets] stay"), "Literal [brackets] stay");
        assert_eq!(clean("[a] and [b](https://x.dev)"), "[a] and b");
        assert_eq!(clean("if a<b and c>d"), "if a<b and c>d");
        assert_eq!(clean("2 < 3 > 1"), "2 < 3 > 1");
    }

    #[test]
    fn finds_exact_version_sections() {
        let changelog = "# Changelog\n\n## v0.2.21 - 2026-12-06\n\nNew.\n\n## [0.2.2]\n\nOld.\n\n## 0.2.1\nOlder.";
        assert_eq!(version_section(changelog, "0.2.21"), Some("New."));
        assert_eq!(version_section(changelog, "0.2.2"), Some("Old."));
        assert_eq!(version_section(changelog, "0.2.1"), Some("Older."));
        assert_eq!(version_section(changelog, "0.2"), None);
        assert_eq!(version_section(changelog, "0.2.20"), None);
    }

    #[test]
    fn limits_long_text_and_excerpts_by_utf16_units() {
        let long = format!("- {}\n", "a".repeat(MAX_DETAIL + 50));
        let notes = for_language(&long, Language::En);
        assert_eq!(notes.details[0].chars().count(), MAX_DETAIL);
        assert!(notes.details[0].ends_with('\u{2026}'));
        assert_eq!(excerpt("short", 10), "short");
        assert_eq!(excerpt("Cập nhật mới", 6), "Cập n\u{2026}");
        assert!(excerpt(&"😀".repeat(10), 7).encode_utf16().count() <= 7);
    }

    #[test]
    fn changelog_describes_the_current_version_in_every_language() {
        let version = env!("CARGO_PKG_VERSION");
        let section = version_section(CHANGELOG, version)
            .unwrap_or_else(|| panic!("CHANGELOG.md has no section for v{version}"));
        let english = current(Language::En);
        assert!(!english.summary.is_empty() && !english.details.is_empty());
        for language in languages() {
            let name = language.native_name();
            assert!(
                has_language(section, language),
                "CHANGELOG.md v{version} lacks a {name} section"
            );
            let notes = current(language);
            assert!(
                !notes.summary.is_empty(),
                "CHANGELOG.md v{version} has no {name} summary"
            );
            assert_eq!(
                notes.details.len(),
                english.details.len(),
                "CHANGELOG.md v{version} lists a different number of {name} changes"
            );
            if language != Language::En {
                assert_ne!(
                    notes, english,
                    "the {name} section repeats the English text"
                );
            }
        }
    }
}

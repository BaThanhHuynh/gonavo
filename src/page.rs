use crate::content::{self, zip_entry, zip_names};
use std::borrow::Cow;
use std::path::Path;
use std::ptr::null;
use std::sync::OnceLock;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_MULTI_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap,
    ID2D1Factory, ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapCacheOnLoad, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{IUnknown, Interface, PCWSTR, w};
use windows_numerics::{Matrix3x2, Vector2};

const XML_LIMIT: usize = 6 * 1024 * 1024;
const MEDIA_LIMIT: usize = 12 * 1024 * 1024;
const MAX_BLOCKS: usize = 90;
const MAX_CHARS: usize = 7000;
const MAX_ROWS: usize = 48;
const MAX_COLS: usize = 18;
const MAX_LINES: usize = 90;
const TEXT_BYTES: usize = 24 * 1024;
const EMU_PER_PX: f32 = 9525.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Word,
    Markdown,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    Title,
    Subtitle,
    Heading(u8),
    #[default]
    Body,
    Quote,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Para {
    pub style: Style,
    pub indent: u8,
    pub marker: Option<String>,
    pub center: bool,
    pub spans: Vec<Span>,
}

impl Para {
    fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    fn is_blank(&self) -> bool {
        self.spans.iter().all(|span| span.text.trim().is_empty())
    }

    fn push(&mut self, text: &str, bold: bool, italic: bool) {
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.spans.last_mut()
            && last.bold == bold
            && last.italic == italic
            && !last.code
            && !last.link
        {
            last.text.push_str(text);
            return;
        }
        self.spans.push(Span {
            text: text.to_owned(),
            bold,
            italic,
            ..Span::default()
        });
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Para(Para),
    Code(Vec<String>),
    Table(Vec<Vec<String>>, Vec<f32>),
    Rule,
    Image {
        bytes: Vec<u8>,
        width: f32,
        height: f32,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cell {
    pub text: String,
    pub number: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub text: String,
    pub level: u8,
    pub bullet: bool,
    pub size: f32,
    pub bold: bool,
    pub center: bool,
    pub color: Option<u32>,
    pub auto: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub placed: bool,
    pub role: Role,
    pub fill: Option<u32>,
    pub scale: f32,
    pub middle: bool,
    pub lines: Vec<Line>,
    pub image: Option<Vec<u8>>,
    pub slot: Option<(String, Option<u32>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Text,
    Title,
    CenterTitle,
    Subtitle,
    Body,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    Document {
        flavor: Flavor,
        blocks: Vec<Block>,
    },
    Text {
        lines: Vec<String>,
        wrap: bool,
    },
    Sheet {
        name: String,
        rows: Vec<Vec<Cell>>,
        widths: Vec<f32>,
    },
    Slide {
        width: f32,
        height: f32,
        background: Option<u32>,
        shapes: Vec<Shape>,
    },
    Picture(Vec<u8>),
}

pub fn kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "docx" | "docm" | "dotx" => "word",
        "xlsx" | "xlsm" | "xltx" => "excel",
        "pptx" | "pptm" | "ppsx" | "potx" => "powerpoint",
        "csv" | "tsv" => "table",
        "md" | "markdown" | "mdown" | "mkd" => "markdown",
        _ => return None,
    })
}

pub fn read(path: &Path, plain: bool) -> Option<Page> {
    match kind(path) {
        Some("word" | "excel" | "powerpoint") => {
            let size = std::fs::metadata(path).ok()?.len();
            if size > content::MAX_OFFICE_BYTES {
                return None;
            }
            let zip = std::fs::read(path).ok()?;
            match kind(path) {
                Some("word") => docx(&zip),
                Some("excel") => xlsx(&zip),
                _ => pptx(&zip),
            }
        }
        Some("table") => {
            let text = content::preview_text(path, TEXT_BYTES)?;
            let tab = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tsv"));
            let name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            let rows = delimited(&text, tab);
            (!rows.is_empty()).then_some(Page::Sheet {
                name,
                rows,
                widths: Vec::new(),
            })
        }
        Some(_) => {
            let text = content::preview_text(path, TEXT_BYTES)?;
            Some(Page::Document {
                flavor: Flavor::Markdown,
                blocks: markdown(&text),
            })
        }
        None if plain => {
            let text = content::preview_text(path, TEXT_BYTES)?;
            let wrap = path.extension().is_none_or(|ext| {
                ["txt", "log", "text", "srt"]
                    .iter()
                    .any(|known| ext.eq_ignore_ascii_case(known))
            });
            Some(Page::Text {
                lines: text
                    .lines()
                    .take(MAX_LINES)
                    .map(|line| line.chars().take(400).collect())
                    .collect(),
                wrap,
            })
        }
        None => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tok<'a> {
    Open(&'a str, &'a str, bool),
    Close(&'a str),
    Text(&'a str),
}

struct Xml<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Xml<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }
}

impl<'a> Iterator for Xml<'a> {
    type Item = Tok<'a>;

    fn next(&mut self) -> Option<Tok<'a>> {
        loop {
            let rest = self.src.get(self.pos..)?;
            if rest.is_empty() {
                return None;
            }
            if !rest.starts_with('<') {
                let end = rest.find('<').unwrap_or(rest.len());
                self.pos += end;
                return Some(Tok::Text(&rest[..end]));
            }
            if let Some(body) = rest.strip_prefix("<![CDATA[") {
                let end = body.find("]]>").unwrap_or(body.len());
                self.pos += 9 + end + 3;
                return Some(Tok::Text(&body[..end]));
            }
            if rest.starts_with("<!--") {
                let end = rest.find("-->").map_or(rest.len(), |at| at + 3);
                self.pos += end;
                continue;
            }
            let end = rest.find('>')?;
            self.pos += end + 1;
            let inner = &rest[1..end];
            if inner.starts_with('?') || inner.starts_with('!') {
                continue;
            }
            if let Some(name) = inner.strip_prefix('/') {
                return Some(Tok::Close(name.trim()));
            }
            let empty = inner.ends_with('/');
            let inner = inner.trim_end_matches('/');
            let split = inner
                .find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(inner.len());
            return Some(Tok::Open(&inner[..split], &inner[split..], empty));
        }
    }
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn attr<'a>(attrs: &'a str, key: &str) -> Option<Cow<'a, str>> {
    let mut rest = attrs;
    loop {
        rest = rest.trim_start();
        let eq = rest.find('=')?;
        let name = rest[..eq].trim();
        let after = rest[eq + 1..].trim_start();
        let quote = after.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let close = after[1..].find(quote)?;
        let value = &after[1..1 + close];
        if name == key {
            return Some(unescape(value));
        }
        rest = &after[close + 2..];
    }
}

fn unescape(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.as_bytes()[..rest.len().min(12)]
            .iter()
            .position(|&byte| byte == b';')
        else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(ch) => {
                out.push(ch);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

fn on(attrs: &str) -> bool {
    attr(attrs, "w:val")
        .or_else(|| attr(attrs, "val"))
        .is_none_or(|value| !matches!(value.as_ref(), "0" | "false" | "off" | "none"))
}

fn entry_text(zip: &[u8], name: &str) -> Option<String> {
    let bytes = zip_entry(zip, name, XML_LIMIT)?;
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn relationships(zip: &[u8], part: &str) -> Vec<(String, String)> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let rels = if dir.is_empty() {
        format!("_rels/{file}.rels")
    } else {
        format!("{dir}/_rels/{file}.rels")
    };
    let Some(xml) = entry_text(zip, &rels) else {
        return Vec::new();
    };
    Xml::new(&xml)
        .filter_map(|tok| match tok {
            Tok::Open(name, attrs, _) if local(name) == "Relationship" => {
                if attr(attrs, "TargetMode").is_some_and(|mode| mode == "External") {
                    return None;
                }
                let id = attr(attrs, "Id")?.into_owned();
                let target = attr(attrs, "Target")?;
                Some((id, resolve(dir, &target)))
            }
            _ => None,
        })
        .collect()
}

fn resolve(dir: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_owned();
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn target<'a>(rels: &'a [(String, String)], id: &str) -> Option<&'a str> {
    rels.iter()
        .find(|(key, _)| key == id)
        .map(|(_, path)| path.as_str())
}

fn heading_of(name: &str) -> Option<Style> {
    let name = name.to_ascii_lowercase().replace([' ', '_', '-'], "");
    if name == "title" {
        return Some(Style::Title);
    }
    if name == "subtitle" {
        return Some(Style::Subtitle);
    }
    if name.contains("quote") {
        return Some(Style::Quote);
    }
    let level = name.strip_prefix("heading")?;
    let level: u8 = level.parse().ok()?;
    Some(Style::Heading(level.clamp(1, 6)))
}

fn word_styles(zip: &[u8]) -> Vec<(String, Style)> {
    let Some(xml) = entry_text(zip, "word/styles.xml") else {
        return Vec::new();
    };
    let mut styles = Vec::new();
    let mut current: Option<String> = None;
    for tok in Xml::new(&xml) {
        match tok {
            Tok::Open(name, attrs, _) if local(name) == "style" => {
                current = attr(attrs, "w:styleId").map(Cow::into_owned);
            }
            Tok::Open(name, attrs, _) if local(name) == "name" => {
                if let (Some(id), Some(value)) = (current.take(), attr(attrs, "w:val"))
                    && let Some(style) = heading_of(&value)
                {
                    styles.push((id, style));
                }
            }
            _ => {}
        }
    }
    styles
}

#[derive(Default)]
struct WordState {
    para: Para,
    in_ppr: bool,
    in_rpr: bool,
    in_text: bool,
    in_run: bool,
    bold: bool,
    italic: bool,
    skip: usize,
    tables: usize,
    table: Vec<Vec<String>>,
    grid: Vec<f32>,
    extent: (f32, f32),
    images: Vec<Block>,
    chars: usize,
}

fn end_para(state: &mut WordState, blocks: &mut Vec<Block>) {
    let para = std::mem::take(&mut state.para);
    state.chars += para.text().len();
    if state.tables > 0 {
        if let Some(cell) = state.table.last_mut().and_then(|row| row.last_mut()) {
            if !cell.is_empty() {
                cell.push(' ');
            }
            cell.push_str(para.text().trim());
        }
    } else {
        let blank = para.is_blank();
        let previous_blank = matches!(blocks.last(), Some(Block::Para(last)) if last.is_blank());
        if !blank || (!previous_blank && !blocks.is_empty()) {
            blocks.push(Block::Para(para));
        }
    }
    blocks.append(&mut state.images);
}

pub fn docx(zip: &[u8]) -> Option<Page> {
    let xml = entry_text(zip, "word/document.xml")?;
    let rels = relationships(zip, "word/document.xml");
    let styles = word_styles(zip);
    let mut blocks: Vec<Block> = Vec::new();
    let mut state = WordState::default();
    for tok in Xml::new(&xml) {
        if state.skip > 0 {
            match tok {
                Tok::Open(_, _, false) => state.skip += 1,
                Tok::Close(_) => state.skip -= 1,
                _ => {}
            }
            continue;
        }
        match tok {
            Tok::Open(name, attrs, empty) => match local(name) {
                "Fallback" | "delText" | "instrText" if !empty => state.skip = 1,
                "p" if empty => {
                    state.para = Para::default();
                    end_para(&mut state, &mut blocks);
                }
                "p" => state.para = Para::default(),
                "pPr" if !empty => state.in_ppr = true,
                "rPr" if !empty => state.in_rpr = true,
                "pStyle" if state.in_ppr => {
                    if let Some(id) = attr(attrs, "w:val") {
                        let style = styles
                            .iter()
                            .find(|(key, _)| *key == id)
                            .map(|(_, style)| *style)
                            .or_else(|| heading_of(&id));
                        if let Some(style) = style {
                            state.para.style = style;
                        }
                        if id.to_ascii_lowercase().contains("list") && state.para.marker.is_none() {
                            state.para.marker = Some("•".to_owned());
                        }
                    }
                }
                "outlineLvl" if state.in_ppr && state.para.style == Style::Body => {
                    if let Some(level) = attr(attrs, "w:val").and_then(|v| v.parse::<u8>().ok())
                        && level < 6
                    {
                        state.para.style = Style::Heading(level + 1);
                    }
                }
                "jc" if state.in_ppr => {
                    state.para.center = attr(attrs, "w:val").is_some_and(|v| v == "center");
                }
                "numPr" if state.in_ppr => {
                    state.para.marker = Some("•".to_owned());
                }
                "ilvl" if state.in_ppr => {
                    state.para.indent = attr(attrs, "w:val")
                        .and_then(|v| v.parse::<u8>().ok())
                        .unwrap_or(0)
                        .min(6);
                }
                "r" if !empty => {
                    state.in_run = true;
                    state.bold = false;
                    state.italic = false;
                }
                "b" if state.in_rpr && !state.in_ppr => state.bold = on(attrs),
                "i" if state.in_rpr && !state.in_ppr => state.italic = on(attrs),
                "t" if !empty && state.in_run => state.in_text = true,
                "tab" if state.in_run && !state.in_ppr => {
                    state.para.push("\t", state.bold, state.italic);
                }
                "br" | "cr" if state.in_run => {
                    state.para.push("\n", state.bold, state.italic);
                }
                "tbl" if !empty => {
                    state.tables += 1;
                    if state.tables == 1 {
                        state.table.clear();
                        state.grid.clear();
                    }
                }
                "gridCol" if state.tables == 1 => {
                    state.grid.push(
                        attr(attrs, "w:w")
                            .and_then(|v| v.parse::<f32>().ok())
                            .unwrap_or(0.0),
                    );
                }
                "tr" if state.tables == 1 && state.table.len() < MAX_ROWS => {
                    state.table.push(Vec::new());
                }
                "tc" if state.tables == 1 => {
                    if let Some(row) = state.table.last_mut() {
                        row.push(String::new());
                    }
                }
                "extent" => {
                    let size = |key| {
                        attr(attrs, key)
                            .and_then(|v| v.parse::<f32>().ok())
                            .unwrap_or(0.0)
                            / EMU_PER_PX
                    };
                    state.extent = (size("cx"), size("cy"));
                }
                "blip" => {
                    if state.images.len() < 4
                        && let Some(path) = attr(attrs, "r:embed")
                            .and_then(|id| target(&rels, &id).map(str::to_owned))
                        && let Some(bytes) = zip_entry(zip, &path, MEDIA_LIMIT)
                    {
                        state.images.push(Block::Image {
                            bytes,
                            width: state.extent.0,
                            height: state.extent.1,
                        });
                    }
                }
                _ => {}
            },
            Tok::Close(name) => match local(name) {
                "pPr" => state.in_ppr = false,
                "rPr" => state.in_rpr = false,
                "t" => state.in_text = false,
                "r" => state.in_run = false,
                "p" => end_para(&mut state, &mut blocks),
                "tbl" => {
                    state.tables = state.tables.saturating_sub(1);
                    if state.tables == 0 {
                        let table = std::mem::take(&mut state.table);
                        if table.iter().any(|row| !row.is_empty()) {
                            blocks.push(Block::Table(table, std::mem::take(&mut state.grid)));
                        }
                    }
                }
                _ => {}
            },
            Tok::Text(text) if state.in_text => {
                let text = unescape(text);
                state.para.push(&text, state.bold, state.italic);
            }
            Tok::Text(_) => {}
        }
        if blocks.len() >= MAX_BLOCKS || state.chars >= MAX_CHARS {
            break;
        }
    }
    while matches!(blocks.last(), Some(Block::Para(last)) if last.is_blank()) {
        blocks.pop();
    }
    (!blocks.is_empty()).then_some(Page::Document {
        flavor: Flavor::Word,
        blocks,
    })
}

fn column_of(reference: &str) -> Option<(usize, usize)> {
    let letters = reference
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .count();
    if letters == 0 {
        return None;
    }
    let col = reference[..letters].bytes().fold(0usize, |acc, b| {
        acc * 26 + usize::from(b.to_ascii_uppercase() - b'A' + 1)
    });
    let row: usize = reference[letters..].parse().ok()?;
    Some((col.checked_sub(1)?, row.checked_sub(1)?))
}

pub fn column_name(mut index: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

fn number(raw: &str) -> String {
    let Ok(value) = raw.trim().parse::<f64>() else {
        return raw.to_owned();
    };
    if value.fract() == 0.0 && value.abs() < 1e15 {
        return format!("{}", value as i64);
    }
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn shared_strings(zip: &[u8]) -> Vec<String> {
    let Some(xml) = entry_text(zip, "xl/sharedStrings.xml") else {
        return Vec::new();
    };
    let mut strings = Vec::new();
    let mut current = String::new();
    let mut in_text = false;
    let mut phonetic = false;
    for tok in Xml::new(&xml) {
        match tok {
            Tok::Open(name, _, false) => match local(name) {
                "si" => current.clear(),
                "t" => in_text = true,
                "rPh" => phonetic = true,
                _ => {}
            },
            Tok::Close(name) => match local(name) {
                "si" => strings.push(std::mem::take(&mut current)),
                "t" => in_text = false,
                "rPh" => phonetic = false,
                _ => {}
            },
            Tok::Text(text) if in_text && !phonetic => current.push_str(&unescape(text)),
            _ => {}
        }
    }
    strings
}

fn first_sheet(zip: &[u8]) -> Option<(String, String)> {
    let xml = entry_text(zip, "xl/workbook.xml")?;
    let rels = relationships(zip, "xl/workbook.xml");
    Xml::new(&xml).find_map(|tok| match tok {
        Tok::Open(name, attrs, _) if local(name) == "sheet" => {
            if attr(attrs, "state").is_some_and(|state| state != "visible") {
                return None;
            }
            let title = attr(attrs, "name")?.into_owned();
            let path = target(&rels, &attr(attrs, "r:id")?)?.to_owned();
            Some((title, path))
        }
        _ => None,
    })
}

pub fn xlsx(zip: &[u8]) -> Option<Page> {
    let shared = shared_strings(zip);
    let (name, path) = first_sheet(zip).unwrap_or_else(|| {
        let fallback = zip_names(zip)
            .into_iter()
            .filter(|entry| entry.starts_with("xl/worksheets/sheet") && entry.ends_with(".xml"))
            .min_by_key(|entry| (entry.len(), entry.clone()))
            .unwrap_or_else(|| "xl/worksheets/sheet1.xml".to_owned());
        ("Sheet1".to_owned(), fallback)
    });
    let xml = entry_text(zip, &path)?;
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    let mut row = 0usize;
    let mut col = 0usize;
    let mut kind = String::new();
    let mut value = String::new();
    let mut capture = false;
    let mut started = false;
    let mut widths: Vec<f32> = Vec::new();
    for tok in Xml::new(&xml) {
        match tok {
            Tok::Open(tag, attrs, empty) => match local(tag) {
                "col" => {
                    let read = |key| attr(attrs, key).and_then(|v| v.parse::<f32>().ok());
                    if let (Some(min), Some(max), Some(width)) =
                        (read("min"), read("max"), read("width"))
                    {
                        let last = (max as usize).min(40);
                        if widths.len() < last {
                            widths.resize(last, 0.0);
                        }
                        let hidden = attr(attrs, "hidden").is_some_and(|v| v == "1");
                        for slot in widths.iter_mut().take(last).skip((min as usize).max(1) - 1) {
                            *slot = if hidden {
                                0.1
                            } else {
                                (width * 7.0 + 5.0).trunc()
                            };
                        }
                    }
                }
                "row" => {
                    row = attr(attrs, "r")
                        .and_then(|r| r.parse::<usize>().ok())
                        .map_or(if started { row + 1 } else { 0 }, |r| r.saturating_sub(1));
                    started = true;
                    col = 0;
                    if row >= MAX_ROWS {
                        break;
                    }
                }
                "c" => {
                    if let Some((c, r)) = attr(attrs, "r").and_then(|r| column_of(&r)) {
                        col = c;
                        row = r;
                    }
                    kind = attr(attrs, "t").map(Cow::into_owned).unwrap_or_default();
                    value.clear();
                    if empty {
                        col += 1;
                    }
                }
                "v" | "t" if !empty => capture = true,
                _ => {}
            },
            Tok::Close(tag) => match local(tag) {
                "v" | "t" => capture = false,
                "c" => {
                    let text = match kind.as_str() {
                        "s" => value
                            .trim()
                            .parse::<usize>()
                            .ok()
                            .and_then(|index| shared.get(index).cloned())
                            .unwrap_or_default(),
                        "b" => (if value.trim() == "1" { "TRUE" } else { "FALSE" }).to_owned(),
                        "inlineStr" | "str" | "e" => value.clone(),
                        _ => number(&value),
                    };
                    let numeric = !matches!(kind.as_str(), "s" | "inlineStr" | "str" | "e")
                        && value.trim().parse::<f64>().is_ok();
                    if row < MAX_ROWS && col < MAX_COLS && !text.is_empty() {
                        if rows.len() <= row {
                            rows.resize_with(row + 1, Vec::new);
                        }
                        let line = &mut rows[row];
                        if line.len() <= col {
                            line.resize_with(col + 1, Cell::default);
                        }
                        line[col] = Cell {
                            text: text.replace('\n', " "),
                            number: numeric || kind == "b",
                        };
                    }
                    col += 1;
                }
                _ => {}
            },
            Tok::Text(text) if capture => value.push_str(&unescape(text)),
            Tok::Text(_) => {}
        }
    }
    Some(Page::Sheet { name, rows, widths })
}

pub fn delimited(text: &str, tab: bool) -> Vec<Vec<Cell>> {
    let first = text.lines().next().unwrap_or("");
    let separator = if tab {
        '\t'
    } else if first.matches(';').count() > first.matches(',').count() {
        ';'
    } else {
        ','
    };
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let finish = |field: &mut String, row: &mut Vec<Cell>| {
        let text = std::mem::take(field);
        let number = text.trim().replace(',', ".").parse::<f64>().is_ok();
        if row.len() < MAX_COLS {
            row.push(Cell {
                text: text.trim().to_owned(),
                number,
            });
        }
    };
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else if ch != '\r' {
                field.push(if ch == '\n' { ' ' } else { ch });
            }
            continue;
        }
        match ch {
            '"' if field.trim().is_empty() => {
                field.clear();
                quoted = true;
            }
            '\r' => {}
            '\n' => {
                finish(&mut field, &mut row);
                rows.push(std::mem::take(&mut row));
                if rows.len() >= MAX_ROWS {
                    return rows;
                }
            }
            ch if ch == separator => finish(&mut field, &mut row),
            ch => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        finish(&mut field, &mut row);
        rows.push(row);
    }
    rows
}

fn color(attrs: &str) -> Option<u32> {
    let value = attr(attrs, "val")?;
    u32::from_str_radix(value.trim(), 16)
        .ok()
        .filter(|_| value.len() == 6)
}

fn first_slide(zip: &[u8]) -> (f32, f32, String) {
    let rels = relationships(zip, "ppt/presentation.xml");
    let mut size = (12_192_000.0, 6_858_000.0);
    let mut slide = None;
    if let Some(xml) = entry_text(zip, "ppt/presentation.xml") {
        for tok in Xml::new(&xml) {
            if let Tok::Open(name, attrs, _) = tok {
                match local(name) {
                    "sldSz" => {
                        let read = |key| attr(attrs, key).and_then(|v| v.parse::<f32>().ok());
                        if let (Some(cx), Some(cy)) = (read("cx"), read("cy"))
                            && cx > 0.0
                            && cy > 0.0
                        {
                            size = (cx, cy);
                        }
                    }
                    "sldId" if slide.is_none() => {
                        slide = attr(attrs, "r:id")
                            .and_then(|id| target(&rels, &id).map(str::to_owned));
                    }
                    _ => {}
                }
            }
        }
    }
    (
        size.0,
        size.1,
        slide.unwrap_or_else(|| "ppt/slides/slide1.xml".to_owned()),
    )
}

#[derive(Default)]
struct SlideState {
    shape: Option<Shape>,
    depth: usize,
    in_sppr: usize,
    in_line: usize,
    in_rpr: bool,
    in_bg: bool,
    in_text: bool,
    line: Line,
    explicit_bullet: Option<bool>,
}

pub fn pptx(zip: &[u8]) -> Option<Page> {
    let (cx, cy, path) = first_slide(zip);
    let picture = || {
        zip_entry(zip, "docProps/thumbnail.jpeg", MEDIA_LIMIT)
            .or_else(|| zip_entry(zip, "docProps/thumbnail.png", MEDIA_LIMIT))
            .map(Page::Picture)
    };
    let Some(xml) = entry_text(zip, &path) else {
        return picture();
    };
    let rels = relationships(zip, &path);
    let mut shapes = Vec::new();
    let mut background = None;
    let mut state = SlideState::default();
    for tok in Xml::new(&xml) {
        match tok {
            Tok::Open(name, attrs, empty) => {
                let tag = local(name);
                if state.shape.is_some() && !empty {
                    state.depth += 1;
                }
                match tag {
                    "sp" | "pic" | "graphicFrame" | "cxnSp" if state.shape.is_none() && !empty => {
                        state.shape = Some(Shape {
                            scale: 1.0,
                            ..Shape::default()
                        });
                        state.depth = 1;
                    }
                    "bg" if !empty => state.in_bg = true,
                    "srgbClr" if state.in_bg => background = background.or(color(attrs)),
                    _ => {}
                }
                let Some(shape) = state.shape.as_mut() else {
                    continue;
                };
                match tag {
                    "ph" => {
                        shape.slot = Some((
                            attr(attrs, "type").map(Cow::into_owned).unwrap_or_default(),
                            attr(attrs, "idx").and_then(|v| v.parse().ok()),
                        ));
                        shape.role = match attr(attrs, "type").as_deref() {
                            Some("title") => Role::Title,
                            Some("ctrTitle") => Role::CenterTitle,
                            Some("subTitle") => Role::Subtitle,
                            Some("dt" | "ftr" | "sldNum" | "hdr") => {
                                state.shape = None;
                                state.depth = 0;
                                continue;
                            }
                            _ => Role::Body,
                        };
                        shape.middle = matches!(shape.role, Role::Title | Role::CenterTitle);
                    }
                    "spPr" | "xfrm" if !empty => state.in_sppr += 1,
                    "ln" | "effectLst" if !empty => state.in_line += 1,
                    "off" if state.in_sppr > 0 && !shape.placed => {
                        let read = |key| attr(attrs, key).and_then(|v| v.parse::<f32>().ok());
                        shape.x = read("x").unwrap_or(0.0) / cx;
                        shape.y = read("y").unwrap_or(0.0) / cy;
                    }
                    "ext" if state.in_sppr > 0 && !shape.placed => {
                        let read = |key| attr(attrs, key).and_then(|v| v.parse::<f32>().ok());
                        if let (Some(w), Some(h)) = (read("cx"), read("cy")) {
                            shape.w = w / cx;
                            shape.h = h / cy;
                            shape.placed = true;
                        }
                    }
                    "srgbClr" if state.in_rpr => {
                        state.line.color = state.line.color.or(color(attrs))
                    }
                    "srgbClr" if state.in_sppr > 0 && state.in_line == 0 => {
                        shape.fill = shape.fill.or(color(attrs));
                    }
                    "bodyPr" => {
                        if let Some(anchor) = attr(attrs, "anchor") {
                            shape.middle = anchor == "ctr";
                        }
                    }
                    "normAutofit" => {
                        if let Some(scale) =
                            attr(attrs, "fontScale").and_then(|v| v.parse::<f32>().ok())
                        {
                            shape.scale = (scale / 100_000.0).clamp(0.2, 1.0);
                        }
                    }
                    "p" if !empty => {
                        state.line = Line::default();
                        state.explicit_bullet = None;
                    }
                    "pPr" => {
                        state.line.level = attr(attrs, "lvl")
                            .and_then(|v| v.parse::<u8>().ok())
                            .unwrap_or(0)
                            .min(6);
                        state.line.center = attr(attrs, "algn").is_some_and(|v| v == "ctr");
                    }
                    "buNone" => state.explicit_bullet = Some(false),
                    "buChar" | "buAutoNum" => state.explicit_bullet = Some(true),
                    "rPr" | "endParaRPr" | "defRPr" => {
                        if state.line.size == 0.0
                            && let Some(size) =
                                attr(attrs, "sz").and_then(|v| v.parse::<f32>().ok())
                        {
                            state.line.size = size / 100.0;
                        }
                        if tag == "rPr" {
                            state.line.bold |= attr(attrs, "b").is_some_and(|v| v == "1");
                            state.in_rpr = !empty;
                        }
                    }
                    "t" if !empty => state.in_text = true,
                    "br" => state.line.text.push('\n'),
                    "blip" => {
                        if let Some(path) = attr(attrs, "r:embed")
                            .and_then(|id| target(&rels, &id).map(str::to_owned))
                        {
                            shape.image = zip_entry(zip, &path, MEDIA_LIMIT);
                        }
                    }
                    _ => {}
                }
            }
            Tok::Close(name) => {
                let tag = local(name);
                if tag == "bg" {
                    state.in_bg = false;
                }
                let Some(shape) = state.shape.as_mut() else {
                    continue;
                };
                match tag {
                    "spPr" | "xfrm" => state.in_sppr = state.in_sppr.saturating_sub(1),
                    "ln" | "effectLst" => state.in_line = state.in_line.saturating_sub(1),
                    "rPr" => state.in_rpr = false,
                    "t" => state.in_text = false,
                    "p" => {
                        let mut line = std::mem::take(&mut state.line);
                        line.bullet = state.explicit_bullet.unwrap_or(false);
                        line.auto = state.explicit_bullet.is_none();
                        shape.lines.push(line);
                    }
                    _ => {}
                }
                state.depth = state.depth.saturating_sub(1);
                if state.depth == 0
                    && let Some(mut shape) = state.shape.take()
                {
                    let filled = shape
                        .lines
                        .iter()
                        .filter(|line| !line.text.trim().is_empty())
                        .count();
                    if shape.role == Role::Body && filled >= 2 {
                        for line in &mut shape.lines {
                            line.bullet |= line.auto && !line.text.trim().is_empty();
                        }
                    }
                    let has_text = shape.lines.iter().any(|line| !line.text.trim().is_empty());
                    if has_text || shape.image.is_some() || (shape.fill.is_some() && shape.placed) {
                        shapes.push(shape);
                    }
                    state.in_sppr = 0;
                    state.in_line = 0;
                }
            }
            Tok::Text(text) if state.in_text => state.line.text.push_str(&unescape(text)),
            Tok::Text(_) => {}
        }
        if shapes.len() >= 40 {
            break;
        }
    }
    if shapes.is_empty() {
        return picture();
    }
    let layout = rels
        .iter()
        .find(|(_, part)| part.contains("slideLayouts/"))
        .map(|(_, part)| part.clone());
    let layout_xml = layout.as_deref().and_then(|part| entry_text(zip, part));
    let master_xml = layout.as_deref().and_then(|part| {
        relationships(zip, part)
            .into_iter()
            .find(|(_, target)| target.contains("slideMasters/"))
            .and_then(|(_, target)| entry_text(zip, &target))
    });
    let (layout_frames, layout_back) = layout_xml
        .as_deref()
        .map(|xml| frames(xml, cx, cy))
        .unwrap_or_default();
    let (master_frames, master_back) = master_xml
        .as_deref()
        .map(|xml| frames(xml, cx, cy))
        .unwrap_or_default();
    for shape in &mut shapes {
        if shape.placed {
            continue;
        }
        let Some((kind, idx)) = &shape.slot else {
            continue;
        };
        let found = inherit(&layout_frames, kind, *idx, false)
            .or_else(|| inherit(&master_frames, kind, *idx, true));
        if let Some([x, y, w, h]) = found {
            (shape.x, shape.y, shape.w, shape.h) = (x, y, w, h);
            shape.placed = true;
        }
    }
    let background = background.or(layout_back).or(master_back);
    Some(Page::Slide {
        width: cx,
        height: cy,
        background,
        shapes,
    })
}

type Frame = (String, Option<u32>, [f32; 4]);

fn frames(xml: &str, cx: f32, cy: f32) -> (Vec<Frame>, Option<u32>) {
    let mut found = Vec::new();
    let mut background = None;
    let mut in_bg = false;
    let mut in_sp = false;
    let mut slot: Option<(String, Option<u32>)> = None;
    let mut origin: Option<(f32, f32)> = None;
    let mut frame: Option<[f32; 4]> = None;
    for tok in Xml::new(xml) {
        match tok {
            Tok::Open(name, attrs, empty) => {
                let read = |key| attr(attrs, key).and_then(|v| v.parse::<f32>().ok());
                match local(name) {
                    "bg" if !empty => in_bg = true,
                    "srgbClr" if in_bg => background = background.or(color(attrs)),
                    "sp" if !empty => {
                        in_sp = true;
                        slot = None;
                        origin = None;
                        frame = None;
                    }
                    "ph" if in_sp => {
                        slot = Some((
                            attr(attrs, "type").map(Cow::into_owned).unwrap_or_default(),
                            attr(attrs, "idx").and_then(|v| v.parse().ok()),
                        ));
                    }
                    "off" if in_sp && origin.is_none() => {
                        origin = Some((read("x").unwrap_or(0.0), read("y").unwrap_or(0.0)));
                    }
                    "ext" if in_sp && frame.is_none() => {
                        if let (Some((x, y)), Some(w), Some(h)) = (origin, read("cx"), read("cy")) {
                            frame = Some([x / cx, y / cy, w / cx, h / cy]);
                        }
                    }
                    _ => {}
                }
            }
            Tok::Close(name) => match local(name) {
                "bg" => in_bg = false,
                "sp" => {
                    in_sp = false;
                    if let (Some((kind, idx)), Some(frame)) = (slot.take(), frame.take()) {
                        found.push((kind, idx, frame));
                    }
                }
                _ => {}
            },
            Tok::Text(_) => {}
        }
    }
    (found, background)
}

fn inherit(frames: &[Frame], kind: &str, idx: Option<u32>, master: bool) -> Option<[f32; 4]> {
    let family = |kind: &str| -> String {
        match kind {
            "title" | "ctrTitle" => "title",
            "subTitle" if master => "body",
            "" | "obj" => "body",
            other => other,
        }
        .to_owned()
    };
    let wanted = family(kind);
    if !master
        && let Some(idx) = idx
        && let Some((_, _, frame)) = frames.iter().find(|(_, at, _)| *at == Some(idx))
    {
        return Some(*frame);
    }
    frames
        .iter()
        .find(|(other, _, _)| family(other) == wanted)
        .map(|(_, _, frame)| *frame)
}

fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let tag = tail[1..].chars().next();
        if !tag.is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!') {
            out.push('<');
            rest = &tail[1..];
            continue;
        }
        let close = if tail.starts_with("<!--") {
            tail.find("-->").map(|end| end + 3)
        } else {
            tail.find('>').map(|end| end + 1)
        };
        let Some(close) = close else {
            rest = "";
            break;
        };
        let lower = tail[..close].to_ascii_lowercase();
        if lower.starts_with("<br") || lower.starts_with("</p") || lower.starts_with("</h") {
            out.push(' ');
        }
        rest = &tail[close..];
    }
    out.push_str(rest);
    let text = unescape(&out).into_owned();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn html_block(html: &str) -> Option<Block> {
    let lower = html.to_ascii_lowercase();
    let heading = (1..=6u8).find(|level| lower.contains(&format!("<h{level}")));
    let text = strip_tags(html);
    if text.is_empty() {
        return None;
    }
    Some(Block::Para(Para {
        style: heading.map_or(Style::Body, Style::Heading),
        center: lower.contains("align=\"center\"") || lower.contains("text-align:center"),
        spans: inline(&text),
        ..Para::default()
    }))
}

pub fn markdown(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = text.lines().peekable();
    let mut paragraph: Vec<String> = Vec::new();
    let flush = |paragraph: &mut Vec<String>, blocks: &mut Vec<Block>| {
        if paragraph.is_empty() {
            return;
        }
        let joined = paragraph.join(" ");
        paragraph.clear();
        blocks.push(Block::Para(Para {
            spans: inline(&joined),
            ..Para::default()
        }));
    };
    while let Some(raw) = lines.next() {
        if blocks.len() >= MAX_BLOCKS {
            break;
        }
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        let indent = (line.len() - trimmed.len()) as u8;
        if let Some(fence) = ["```", "~~~"].into_iter().find(|f| trimmed.starts_with(f)) {
            flush(&mut paragraph, &mut blocks);
            let mut code = Vec::new();
            for next in lines.by_ref() {
                if next.trim_start().starts_with(fence) {
                    break;
                }
                if code.len() < 40 {
                    code.push(next.replace('\t', "    "));
                }
            }
            blocks.push(Block::Code(code));
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut paragraph, &mut blocks);
            continue;
        }
        if paragraph.is_empty()
            && trimmed.starts_with('<')
            && trimmed[1..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '!')
        {
            let mut html = vec![trimmed.to_owned()];
            while let Some(next) = lines.peek() {
                if next.trim().is_empty() {
                    break;
                }
                html.push(next.trim().to_owned());
                lines.next();
            }
            if let Some(block) = html_block(&html.join(" ")) {
                blocks.push(block);
            }
            continue;
        }
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            flush(&mut paragraph, &mut blocks);
            blocks.push(Block::Para(Para {
                style: Style::Heading(hashes as u8),
                spans: inline(trimmed[hashes..].trim().trim_end_matches('#').trim()),
                ..Para::default()
            }));
            continue;
        }
        let rule: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
        if rule.len() >= 3
            && ['-', '*', '_']
                .iter()
                .any(|mark| rule.chars().all(|c| c == *mark))
        {
            flush(&mut paragraph, &mut blocks);
            blocks.push(Block::Rule);
            continue;
        }
        if trimmed.starts_with('|') {
            flush(&mut paragraph, &mut blocks);
            let mut table = vec![cells(trimmed)];
            while let Some(next) = lines.peek() {
                let next = next.trim();
                if !next.starts_with('|') {
                    break;
                }
                lines.next();
                if next.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
                    continue;
                }
                if table.len() < MAX_ROWS {
                    table.push(cells(next));
                }
            }
            blocks.push(Block::Table(table, Vec::new()));
            continue;
        }
        if let Some(quote) = trimmed.strip_prefix('>') {
            flush(&mut paragraph, &mut blocks);
            blocks.push(Block::Para(Para {
                style: Style::Quote,
                spans: inline(quote.trim()),
                ..Para::default()
            }));
            continue;
        }
        let bullet = ["- ", "* ", "+ "]
            .iter()
            .find_map(|mark| trimmed.strip_prefix(mark))
            .map(|rest| {
                let (marker, rest) = if let Some(done) = rest.strip_prefix("[x] ") {
                    ("☑", done)
                } else if let Some(open) = rest.strip_prefix("[ ] ") {
                    ("☐", open)
                } else {
                    ("•", rest)
                };
                (marker.to_owned(), rest)
            })
            .or_else(|| {
                let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0 && digits < 4)
                    .then(|| trimmed[digits..].strip_prefix(". "))
                    .flatten()
                    .map(|rest| (format!("{}.", &trimmed[..digits]), rest))
            });
        if let Some((marker, rest)) = bullet {
            flush(&mut paragraph, &mut blocks);
            blocks.push(Block::Para(Para {
                indent: (indent / 2).min(6),
                marker: Some(marker),
                spans: inline(rest.trim()),
                ..Para::default()
            }));
            continue;
        }
        if paragraph.len() == 1 {
            let underline = trimmed.chars().all(|c| c == '=') || trimmed.chars().all(|c| c == '-');
            if underline {
                let title = paragraph.remove(0);
                blocks.push(Block::Para(Para {
                    style: Style::Heading(if trimmed.starts_with('=') { 1 } else { 2 }),
                    spans: inline(&title),
                    ..Para::default()
                }));
                continue;
            }
        }
        paragraph.push(trimmed.to_owned());
    }
    flush(&mut paragraph, &mut blocks);
    blocks
}

fn cells(line: &str) -> Vec<String> {
    let line = line.trim().trim_start_matches('|').trim_end_matches('|');
    line.split('|')
        .take(MAX_COLS)
        .map(|cell| {
            inline(cell.trim())
                .into_iter()
                .map(|span| span.text)
                .collect()
        })
        .collect()
}

pub fn inline(text: &str) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut bold = false;
    let mut italic = false;
    let mut current = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    let flush = |current: &mut String, spans: &mut Vec<Span>, bold, italic| {
        if !current.is_empty() {
            spans.push(Span {
                text: std::mem::take(current),
                bold,
                italic,
                ..Span::default()
            });
        }
    };
    while index < chars.len() {
        let ch = chars[index];
        let next = chars.get(index + 1).copied();
        if ch == '\\' && next.is_some_and(|c| c.is_ascii_punctuation()) {
            current.push(chars[index + 1]);
            index += 2;
            continue;
        }
        if ch == '`'
            && let Some(len) = chars[index + 1..].iter().position(|&c| c == '`')
        {
            flush(&mut current, &mut spans, bold, italic);
            spans.push(Span {
                text: chars[index + 1..index + 1 + len].iter().collect(),
                code: true,
                ..Span::default()
            });
            index += len + 2;
            continue;
        }
        if (ch == '*' || ch == '_') && next == Some(ch) {
            flush(&mut current, &mut spans, bold, italic);
            bold = !bold;
            index += 2;
            continue;
        }
        if ch == '*' || ch == '_' {
            let before = index.checked_sub(1).map(|at| chars[at]);
            let opens = !italic
                && next.is_some_and(|c| !c.is_whitespace())
                && (ch == '*' || before.is_none_or(|c| !c.is_alphanumeric()));
            let closes = italic
                && before.is_some_and(|c| !c.is_whitespace())
                && (ch == '*' || next.is_none_or(|c| !c.is_alphanumeric()));
            if opens || closes {
                flush(&mut current, &mut spans, bold, italic);
                italic = !italic;
                index += 1;
                continue;
            }
        }
        if ch == '<'
            && next.is_some_and(|c| c.is_ascii_alphabetic() || c == '/')
            && let Some(close) = chars[index..].iter().take(240).position(|&c| c == '>')
        {
            let tag: String = chars[index..index + close].iter().collect();
            if tag.to_ascii_lowercase().starts_with("<br") {
                current.push(' ');
            }
            index += close + 1;
            continue;
        }
        let image = ch == '!' && next == Some('[');
        if ch == '[' || image {
            let open = if image { index + 1 } else { index };
            if let Some(close) = chars[open..]
                .iter()
                .position(|&c| c == ']')
                .map(|at| open + at)
                && chars.get(close + 1) == Some(&'(')
                && let Some(end) = chars[close..]
                    .iter()
                    .position(|&c| c == ')')
                    .map(|at| close + at)
            {
                flush(&mut current, &mut spans, bold, italic);
                spans.push(Span {
                    text: chars[open + 1..close].iter().collect(),
                    bold,
                    italic,
                    link: !image,
                    ..Span::default()
                });
                index = end + 1;
                continue;
            }
        }
        current.push(ch);
        index += 1;
    }
    flush(&mut current, &mut spans, bold, italic);
    spans
}

const DOC_W: f32 = 460.0;
const DOC_H: f32 = 595.0;
const DOC_OUT: f32 = 360.0;
const SHEET_W: f32 = 520.0;
const SHEET_H: f32 = 352.0;
const SHEET_OUT: f32 = 440.0;
const SLIDE_OUT: f32 = 400.0;
const PICTURE_OUT: f32 = 400.0;
const EMU_PER_POINT: f32 = 12700.0;
const PAPER: u32 = 0xFFFFFF;
const EDGE: u32 = 0xD0D0D0;

fn color_f(rgb: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xff) as f32 / 255.0,
        g: ((rgb >> 8) & 0xff) as f32 / 255.0,
        b: (rgb & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

fn area(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn dark(rgb: u32) -> bool {
    let r = ((rgb >> 16) & 0xff) as f32;
    let g = ((rgb >> 8) & 0xff) as f32;
    let b = (rgb & 0xff) as f32;
    0.299 * r + 0.587 * g + 0.114 * b < 140.0
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn wide_z(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Clone, Copy)]
struct Look {
    family: &'static str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    italic: bool,
    color: u32,
}

impl Look {
    const fn new(family: &'static str, size: f32, color: u32) -> Self {
        Self {
            family,
            size,
            weight: DWRITE_FONT_WEIGHT_NORMAL,
            italic: false,
            color,
        }
    }

    const fn bold(mut self) -> Self {
        self.weight = DWRITE_FONT_WEIGHT_BOLD;
        self
    }

    const fn semibold(mut self) -> Self {
        self.weight = DWRITE_FONT_WEIGHT_SEMI_BOLD;
        self
    }

    const fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
}

struct Painter {
    target: ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    link: IUnknown,
    code: IUnknown,
    write: IDWriteFactory,
    wic: IWICImagingFactory,
    scale: f32,
}

impl Painter {
    fn brush(&self, rgb: u32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color_f(rgb)) };
        &self.brush
    }

    fn fill(&self, rect: D2D_RECT_F, rgb: u32) {
        unsafe { self.target.FillRectangle(&rect, self.brush(rgb)) };
    }

    fn round(&self, rect: D2D_RECT_F, radius: f32, rgb: u32) {
        let rounded = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        unsafe { self.target.FillRoundedRectangle(&rounded, self.brush(rgb)) };
    }

    fn frame(&self, rect: D2D_RECT_F, rgb: u32, width: f32) {
        unsafe {
            self.target
                .DrawRectangle(&rect, self.brush(rgb), width, None)
        };
    }

    fn line(&self, from: (f32, f32), to: (f32, f32), rgb: u32, width: f32) {
        unsafe {
            self.target.DrawLine(
                Vector2 {
                    X: from.0,
                    Y: from.1,
                },
                Vector2 { X: to.0, Y: to.1 },
                self.brush(rgb),
                width,
                None,
            )
        };
    }

    fn layout(
        &self,
        text: &str,
        look: Look,
        width: f32,
        wrap: bool,
        align: DWRITE_TEXT_ALIGNMENT,
    ) -> Option<IDWriteTextLayout> {
        let family = wide_z(look.family);
        let format = unsafe {
            self.write.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None,
                look.weight,
                if look.italic {
                    DWRITE_FONT_STYLE_ITALIC
                } else {
                    DWRITE_FONT_STYLE_NORMAL
                },
                DWRITE_FONT_STRETCH_NORMAL,
                look.size,
                w!("en-us"),
            )
        }
        .ok()?;
        unsafe {
            format
                .SetWordWrapping(if wrap {
                    DWRITE_WORD_WRAPPING_WRAP
                } else {
                    DWRITE_WORD_WRAPPING_NO_WRAP
                })
                .ok()?;
            format.SetTextAlignment(align).ok()?;
            format.SetIncrementalTabStop(look.size * 2.4).ok()?;
        }
        let text = utf16(text);
        unsafe {
            self.write
                .CreateTextLayout(&text, &format, width.max(1.0), 10_000.0)
        }
        .ok()
    }

    fn styled(
        &self,
        spans: &[Span],
        look: Look,
        mono: &'static str,
        width: f32,
        center: bool,
    ) -> Option<IDWriteTextLayout> {
        let text: String = spans.iter().map(|span| span.text.as_str()).collect();
        let align = if center {
            DWRITE_TEXT_ALIGNMENT_CENTER
        } else {
            DWRITE_TEXT_ALIGNMENT_LEADING
        };
        let layout = self.layout(&text, look, width, true, align)?;
        let mono = wide_z(mono);
        let mut start = 0u32;
        for span in spans {
            let length = span.text.encode_utf16().count() as u32;
            let range = DWRITE_TEXT_RANGE {
                startPosition: start,
                length,
            };
            start += length;
            unsafe {
                if span.bold {
                    let _ = layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range);
                }
                if span.italic {
                    let _ = layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, range);
                }
                if span.code {
                    let _ = layout.SetFontFamilyName(PCWSTR(mono.as_ptr()), range);
                    let _ = layout.SetFontSize(look.size * 0.9, range);
                    let _ = layout.SetDrawingEffect(&self.code, range);
                }
                if span.link {
                    let _ = layout.SetUnderline(true, range);
                    let _ = layout.SetDrawingEffect(&self.link, range);
                }
            }
        }
        Some(layout)
    }

    fn metrics(layout: &IDWriteTextLayout) -> DWRITE_TEXT_METRICS {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        let _ = unsafe { layout.GetMetrics(&mut metrics) };
        metrics
    }

    fn height(layout: &IDWriteTextLayout) -> f32 {
        Self::metrics(layout).height
    }

    fn draw(&self, layout: &IDWriteTextLayout, x: f32, y: f32, rgb: u32) {
        unsafe {
            self.target.DrawTextLayout(
                Vector2 { X: x, Y: y },
                layout,
                self.brush(rgb),
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            )
        };
    }

    fn text(&self, text: &str, look: Look, rect: D2D_RECT_F, align: DWRITE_TEXT_ALIGNMENT) {
        if text.is_empty() {
            return;
        }
        if let Some(layout) = self.layout(text, look, rect.right - rect.left, false, align) {
            unsafe {
                let _ = layout.SetMaxHeight(rect.bottom - rect.top);
                let _ = layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            }
            self.draw(&layout, rect.left, rect.top, look.color);
        }
    }

    fn clip<T>(&self, rect: D2D_RECT_F, body: impl FnOnce() -> T) -> T {
        unsafe {
            self.target
                .PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_ALIASED)
        };
        let result = body();
        unsafe { self.target.PopAxisAlignedClip() };
        result
    }

    fn picture(&self, bytes: &[u8], max_w: f32, max_h: f32) -> Option<(ID2D1Bitmap, f32, f32)> {
        let (source, width, height) = decode(
            &self.wic,
            bytes,
            (max_w * self.scale).ceil().max(1.0) as u32,
            (max_h * self.scale).ceil().max(1.0) as u32,
        )?;
        let bitmap = unsafe { self.target.CreateBitmapFromWicBitmap(&source, None) }.ok()?;
        Some((bitmap, width as f32, height as f32))
    }

    fn bitmap(&self, bitmap: &ID2D1Bitmap, rect: D2D_RECT_F) {
        unsafe {
            self.target.DrawBitmap(
                bitmap,
                Some(&rect),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            )
        };
    }
}

fn decode(
    wic: &IWICImagingFactory,
    bytes: &[u8],
    max_w: u32,
    max_h: u32,
) -> Option<(IWICBitmapSource, u32, u32)> {
    unsafe {
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = wic
            .CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut width, mut height) = (0u32, 0u32);
        frame.GetSize(&mut width, &mut height).ok()?;
        if width == 0 || height == 0 {
            return None;
        }
        let natural = (width, height);
        let mut source: IWICBitmapSource = frame.cast().ok()?;
        let ratio = (max_w as f32 / width as f32).min(max_h as f32 / height as f32);
        if ratio < 1.0 {
            width = ((width as f32 * ratio).round() as u32).max(1);
            height = ((height as f32 * ratio).round() as u32).max(1);
            let scaler = wic.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(&source, width, height, WICBitmapInterpolationModeFant)
                .ok()?;
            source = scaler.cast().ok()?;
        }
        let converter = wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &source,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .ok()?;
        Some((converter.cast().ok()?, natural.0, natural.1))
    }
}

struct SharedFactory(ID2D1Factory);

unsafe impl Send for SharedFactory {}
unsafe impl Sync for SharedFactory {}

static FACTORY: OnceLock<Option<SharedFactory>> = OnceLock::new();

fn d2d_factory() -> Option<ID2D1Factory> {
    FACTORY
        .get_or_init(|| {
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None) }
                .ok()
                .map(SharedFactory)
        })
        .as_ref()
        .map(|shared| shared.0.clone())
}

fn wic_factory() -> Option<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()
}

pub fn render(page: &Page, scale: f32) -> Option<(i32, i32, Vec<u8>)> {
    let wic = wic_factory()?;
    if let Page::Picture(bytes) = page {
        let side = (PICTURE_OUT * scale).round() as u32;
        let (source, natural_w, natural_h) = decode(&wic, bytes, side, side)?;
        let ratio = (side as f32 / natural_w as f32)
            .min(side as f32 / natural_h as f32)
            .min(1.0);
        let width = ((natural_w as f32 * ratio).round() as u32).max(1);
        let height = ((natural_h as f32 * ratio).round() as u32).max(1);
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe { source.CopyPixels(null(), width * 4, &mut pixels) }.ok()?;
        return Some((width as i32, height as i32, pixels));
    }
    let (virtual_w, virtual_h, out_w) = match page {
        Page::Document { .. } | Page::Text { .. } => (DOC_W, DOC_H, DOC_OUT),
        Page::Sheet { .. } => (SHEET_W, SHEET_H, SHEET_OUT),
        Page::Slide { width, height, .. } => {
            (width / EMU_PER_POINT, height / EMU_PER_POINT, SLIDE_OUT)
        }
        Page::Picture(_) => return None,
    };
    let width_px = (out_w * scale).round().max(16.0) as u32;
    let k = width_px as f32 / virtual_w;
    let height_px = (virtual_h * k).round().max(16.0) as u32;
    let bitmap = unsafe {
        wic.CreateBitmap(
            width_px,
            height_px,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnLoad,
        )
    }
    .ok()?;
    let factory = d2d_factory()?;
    let props = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        usage: D2D1_RENDER_TARGET_USAGE_NONE,
        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
    };
    let target = unsafe { factory.CreateWicBitmapRenderTarget(&bitmap, &props) }.ok()?;
    let write: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.ok()?;
    let solid = |rgb| unsafe { target.CreateSolidColorBrush(&color_f(rgb), None) }.ok();
    let painter = Painter {
        brush: solid(0)?,
        link: solid(0x0969DA)?.cast().ok()?,
        code: solid(0x0550AE)?.cast().ok()?,
        target: target.clone(),
        write,
        wic,
        scale: k,
    };
    unsafe {
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        target.BeginDraw();
        target.Clear(Some(&color_f(PAPER)));
        target.SetTransform(&Matrix3x2 {
            M11: k,
            M12: 0.0,
            M21: 0.0,
            M22: k,
            M31: 0.0,
            M32: 0.0,
        });
    }
    match page {
        Page::Document { flavor, blocks } => document(&painter, *flavor, blocks),
        Page::Text { lines, wrap } => text_page(&painter, lines, *wrap),
        Page::Sheet { name, rows, widths } => sheet(&painter, name, rows, widths),
        Page::Slide {
            width,
            height,
            background,
            shapes,
        } => slide(&painter, *width, *height, *background, shapes),
        Page::Picture(_) => {}
    }
    unsafe {
        target.SetTransform(&Matrix3x2 {
            M11: 1.0,
            M12: 0.0,
            M21: 0.0,
            M22: 1.0,
            M31: 0.0,
            M32: 0.0,
        });
    }
    painter.frame(
        area(0.5, 0.5, width_px as f32 - 0.5, height_px as f32 - 0.5),
        EDGE,
        1.0,
    );
    unsafe { target.EndDraw(None, None) }.ok()?;
    drop(painter);
    drop(target);
    let mut pixels = vec![0u8; (width_px * height_px * 4) as usize];
    unsafe { bitmap.CopyPixels(null(), width_px * 4, &mut pixels) }.ok()?;
    Some((width_px as i32, height_px as i32, pixels))
}

fn para_look(style: Style, word: bool) -> (Look, f32, f32) {
    if word {
        let body = Look::new("Calibri", 12.0, 0x000000);
        match style {
            Style::Title => (Look::new("Calibri Light", 28.0, 0x000000), 0.0, 8.0),
            Style::Subtitle => (Look::new("Calibri", 14.0, 0x5A5A5A), 0.0, 8.0),
            Style::Heading(1) => (Look::new("Calibri Light", 17.0, 0x2F5496), 12.0, 4.0),
            Style::Heading(2) => (Look::new("Calibri Light", 14.0, 0x2F5496), 8.0, 3.0),
            Style::Heading(3) => (Look::new("Calibri Light", 12.5, 0x1F3763), 6.0, 2.0),
            Style::Heading(_) => (body.italic(), 6.0, 2.0),
            Style::Body => (body, 0.0, 7.0),
            Style::Quote => (Look::new("Calibri", 12.0, 0x404040).italic(), 4.0, 8.0),
        }
    } else {
        let ink = 0x1F2328;
        match style {
            Style::Title | Style::Heading(1) => {
                (Look::new("Segoe UI", 21.0, ink).semibold(), 4.0, 10.0)
            }
            Style::Subtitle | Style::Heading(2) => {
                (Look::new("Segoe UI", 17.0, ink).semibold(), 10.0, 9.0)
            }
            Style::Heading(3) => (Look::new("Segoe UI", 14.5, ink).semibold(), 8.0, 6.0),
            Style::Heading(4) => (Look::new("Segoe UI", 13.0, ink).semibold(), 6.0, 5.0),
            Style::Heading(_) => (Look::new("Segoe UI", 12.0, 0x59636E).semibold(), 6.0, 5.0),
            Style::Body => (Look::new("Segoe UI", 12.0, ink), 0.0, 9.0),
            Style::Quote => (Look::new("Segoe UI", 12.0, 0x59636E), 0.0, 9.0),
        }
    }
}

fn document(p: &Painter, flavor: Flavor, blocks: &[Block]) {
    let word = flavor == Flavor::Word;
    let left = 36.0;
    let right = DOC_W - 36.0;
    let bottom = DOC_H - 24.0;
    let width = right - left;
    let mono = "Consolas";
    let mut y = if word { 40.0 } else { 30.0 };
    p.clip(area(0.0, 0.0, DOC_W, bottom), || {
        for (index, block) in blocks.iter().enumerate() {
            if y > bottom {
                break;
            }
            match block {
                Block::Para(para) => {
                    let (look, before, after) = para_look(para.style, word);
                    if para.is_blank() {
                        y += look.size * 1.2;
                        continue;
                    }
                    if index > 0 {
                        y += before;
                    }
                    let indent = f32::from(para.indent) * 18.0
                        + if para.marker.is_some() { 18.0 } else { 0.0 }
                        + if para.style == Style::Quote {
                            14.0
                        } else {
                            0.0
                        };
                    let x = left + indent;
                    let Some(layout) = p.styled(&para.spans, look, mono, right - x, para.center)
                    else {
                        continue;
                    };
                    let height = Painter::height(&layout);
                    if let Some(marker) = &para.marker
                        && let Some(mark) = p.layout(
                            marker,
                            Look {
                                weight: DWRITE_FONT_WEIGHT_NORMAL,
                                italic: false,
                                ..look
                            },
                            22.0,
                            false,
                            DWRITE_TEXT_ALIGNMENT_TRAILING,
                        )
                    {
                        p.draw(&mark, x - 26.0, y, look.color);
                    }
                    if para.style == Style::Quote {
                        let bar = if word { 0xBFBFBF } else { 0xD1D9E0 };
                        p.fill(area(x - 14.0, y, x - 11.0, y + height), bar);
                    }
                    p.draw(&layout, x, y, look.color);
                    y += height;
                    if !word && matches!(para.style, Style::Heading(1 | 2) | Style::Title) {
                        y += 4.0;
                        p.line((left, y), (right, y), 0xD8DEE4, 0.8);
                    }
                    y += after;
                }
                Block::Rule => {
                    y += 6.0;
                    p.line((left, y), (right, y), 0xD1D9E0, 1.5);
                    y += 12.0;
                }
                Block::Code(lines) => {
                    let look = Look::new(mono, 10.5, 0x1F2328);
                    let text = lines.join("\n");
                    let Some(layout) = p.layout(
                        &text,
                        look,
                        width - 16.0,
                        false,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    ) else {
                        continue;
                    };
                    let height = Painter::height(&layout).max(look.size * 1.3);
                    p.round(area(left, y, right, y + height + 16.0), 4.0, 0xF6F8FA);
                    p.draw(&layout, left + 8.0, y + 8.0, look.color);
                    y += height + 16.0 + 10.0;
                }
                Block::Table(rows, grid) => {
                    y = table(p, rows, grid, word, left, width, y, bottom) + 10.0;
                }
                Block::Image {
                    bytes,
                    width: wide,
                    height: tall,
                } => {
                    let room = (bottom - y).max(40.0);
                    match p.picture(bytes, width, room) {
                        Some((bitmap, natural_w, natural_h)) => {
                            let (want_w, want_h) = if *wide > 0.0 && *tall > 0.0 {
                                (*wide * 0.75, *tall * 0.75)
                            } else {
                                (natural_w * 0.75, natural_h * 0.75)
                            };
                            let fit = (width / want_w).min(room / want_h).min(1.0);
                            let (w, h) = (want_w * fit, want_h * fit);
                            let x = left + (width - w) / 2.0;
                            p.bitmap(&bitmap, area(x, y, x + w, y + h));
                            y += h + 8.0;
                        }
                        None if *wide > 0.0 && *tall > 0.0 => {
                            let fit = (width / (*wide * 0.75)).min(1.0);
                            let (w, h) = (*wide * 0.75 * fit, (*tall * 0.75 * fit).min(room));
                            let x = left + (width - w) / 2.0;
                            p.fill(area(x, y, x + w, y + h), 0xF2F2F2);
                            p.frame(area(x, y, x + w, y + h), 0xD9D9D9, 0.8);
                            y += h + 8.0;
                        }
                        None => {}
                    }
                }
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn table(
    p: &Painter,
    rows: &[Vec<String>],
    grid: &[f32],
    word: bool,
    left: f32,
    width: f32,
    mut y: f32,
    bottom: f32,
) -> f32 {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 {
        return y;
    }
    let weights: Vec<f32> = (0..cols)
        .map(|col| {
            rows.iter()
                .filter_map(|row| row.get(col))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0)
                .clamp(4, 28) as f32
        })
        .collect();
    let total: f32 = weights.iter().sum();
    let grid_total: f32 = grid.iter().sum();
    let widths: Vec<f32> = if grid.len() == cols && grid_total > 0.0 {
        let fit = (width / 9360.0).min(width / grid_total);
        grid.iter().map(|w| w * fit).collect()
    } else {
        weights.iter().map(|w| width * w / total).collect()
    };
    let width: f32 = widths.iter().sum();
    let border = if word { 0xBFBFBF } else { 0xD1D9E0 };
    let pad = 4.0;
    let base = if word {
        Look::new("Calibri", 11.0, 0x000000)
    } else {
        Look::new("Segoe UI", 10.5, 0x1F2328)
    };
    for (index, row) in rows.iter().enumerate() {
        if y > bottom {
            break;
        }
        let look = if index == 0 && !word {
            base.semibold()
        } else {
            base
        };
        let layouts: Vec<Option<IDWriteTextLayout>> = (0..cols)
            .map(|col| {
                let text = row.get(col).map_or("", String::as_str);
                p.layout(
                    text,
                    look,
                    widths[col] - 2.0 * pad,
                    true,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )
            })
            .collect();
        let height = layouts
            .iter()
            .flatten()
            .map(Painter::height)
            .fold(look.size * 1.25, f32::max)
            .min(80.0)
            + 2.0 * pad;
        if !word && (index == 0 || index % 2 == 0) {
            p.fill(area(left, y, left + width, y + height), 0xF6F8FA);
        }
        let mut x = left;
        for (col, layout) in layouts.iter().enumerate() {
            let cell = area(x, y, x + widths[col], y + height);
            if let Some(layout) = layout {
                p.clip(cell, || p.draw(layout, x + pad, y + pad, look.color));
            }
            p.frame(cell, border, 0.75);
            x += widths[col];
        }
        y += height;
    }
    y
}

fn text_page(p: &Painter, lines: &[String], wrap: bool) {
    let look = Look::new("Consolas", 10.0, 0x1F2328);
    let top = 20.0;
    let bottom = DOC_H - 16.0;
    let mut left = 22.0;
    if !wrap {
        p.fill(area(0.0, 0.0, 34.0, DOC_H), 0xF6F8FA);
    }
    p.clip(area(0.0, 0.0, DOC_W, bottom), || {
        if !wrap {
            let numbers: Vec<String> = (1..=lines.len().max(1)).map(|n| n.to_string()).collect();
            if let Some(gutter) = p.layout(
                &numbers.join("\n"),
                look,
                24.0,
                false,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            ) {
                p.draw(&gutter, 4.0, top, 0x8C959F);
            }
            left = 44.0;
        }
        let text = lines.join("\n").replace('\t', "    ");
        if let Some(layout) = p.layout(
            &text,
            look,
            DOC_W - left - 18.0,
            wrap,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        ) {
            p.draw(&layout, left, top, look.color);
        }
    });
}

fn sheet(p: &Painter, name: &str, rows: &[Vec<Cell>], explicit: &[f32]) {
    let head_w = 30.0;
    let head_h = 18.0;
    let row_h = 18.0;
    let tabs_h = 24.0;
    let grid = 0xE1E1E1;
    let rule = 0xC8C8C8;
    let header_fill = 0xF3F3F3;
    let base = Look::new("Calibri", 11.0, 0x000000);
    let head = Look::new("Calibri", 10.0, 0x616161);
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let header_row = rows.len() > 1
        && rows[0].iter().any(|cell| !cell.text.is_empty())
        && rows[0]
            .iter()
            .all(|cell| !cell.number || cell.text.is_empty());
    let mut widths = Vec::new();
    let mut x = head_w;
    let mut col = 0;
    while x < SHEET_W {
        let chars = rows
            .iter()
            .filter_map(|row| row.get(col))
            .map(|cell| cell.text.chars().count())
            .max()
            .unwrap_or(0);
        let width = match explicit.get(col) {
            Some(&width) if width > 0.0 => width,
            _ if !explicit.is_empty() => 64.0,
            _ if col < cols && chars > 0 => (chars as f32 * 6.0 + 12.0).clamp(40.0, 170.0),
            _ => 62.0,
        };
        widths.push(width);
        x += width;
        col += 1;
    }
    let grid_bottom = SHEET_H - tabs_h;
    p.fill(area(0.0, 0.0, SHEET_W, head_h), header_fill);
    p.fill(area(0.0, 0.0, head_w, grid_bottom), header_fill);
    let mut x = head_w;
    for (col, width) in widths.iter().enumerate() {
        p.text(
            &column_name(col),
            head,
            area(x, 0.0, x + width, head_h),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        p.line((x + width, 0.0), (x + width, head_h), rule, 0.8);
        p.line((x + width, head_h), (x + width, grid_bottom), grid, 0.8);
        x += width;
    }
    let mut y = head_h;
    let mut index = 0;
    while y < grid_bottom {
        p.text(
            &(index + 1).to_string(),
            head,
            area(0.0, y, head_w, y + row_h),
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        p.line((0.0, y + row_h), (head_w, y + row_h), rule, 0.8);
        p.line((head_w, y + row_h), (SHEET_W, y + row_h), grid, 0.8);
        if let Some(row) = rows.get(index) {
            let mut x = head_w;
            for (col, width) in widths.iter().enumerate() {
                if let Some(cell) = row.get(col).filter(|cell| !cell.text.is_empty()) {
                    let look = if index == 0 && header_row {
                        base.bold()
                    } else {
                        base
                    };
                    let align = if cell.number {
                        DWRITE_TEXT_ALIGNMENT_TRAILING
                    } else {
                        DWRITE_TEXT_ALIGNMENT_LEADING
                    };
                    let mut right = x + width;
                    if !cell.number {
                        let mut next = col + 1;
                        while next < widths.len()
                            && row.get(next).is_none_or(|other| other.text.is_empty())
                        {
                            right += widths[next];
                            next += 1;
                        }
                    }
                    p.clip(area(x, y, right, y + row_h), || {
                        p.text(
                            &cell.text,
                            look,
                            area(x + 3.0, y, right - 3.0, y + row_h),
                            align,
                        );
                    });
                }
                x += width;
            }
        }
        y += row_h;
        index += 1;
    }
    p.line((head_w, 0.0), (head_w, grid_bottom), rule, 0.8);
    p.line((0.0, head_h), (SHEET_W, head_h), rule, 0.8);
    p.fill(area(0.0, grid_bottom, SHEET_W, SHEET_H), header_fill);
    p.line((0.0, grid_bottom), (SHEET_W, grid_bottom), rule, 0.8);
    let label = Look::new("Calibri", 11.0, 0x217346).bold();
    let tab_w = p
        .layout(name, label, 300.0, false, DWRITE_TEXT_ALIGNMENT_LEADING)
        .map_or(60.0, |layout| Painter::metrics(&layout).width)
        + 24.0;
    let tab = area(36.0, grid_bottom, 36.0 + tab_w, SHEET_H - 3.0);
    p.fill(tab, PAPER);
    p.fill(
        area(
            tab.left + 8.0,
            tab.bottom - 2.5,
            tab.right - 8.0,
            tab.bottom,
        ),
        0x217346,
    );
    p.text(name, label, tab, DWRITE_TEXT_ALIGNMENT_CENTER);
}

fn default_box(role: Role) -> (f32, f32, f32, f32) {
    match role {
        Role::Title => (0.07, 0.04, 0.86, 0.18),
        Role::CenterTitle => (0.1, 0.27, 0.8, 0.25),
        Role::Subtitle => (0.15, 0.55, 0.7, 0.18),
        Role::Body => (0.07, 0.25, 0.86, 0.68),
        Role::Text => (0.07, 0.25, 0.86, 0.6),
    }
}

fn default_size(role: Role, level: u8) -> f32 {
    match role {
        Role::Title => 40.0,
        Role::CenterTitle => 54.0,
        Role::Subtitle => 24.0,
        Role::Body => [28.0, 24.0, 20.0, 18.0][usize::from(level.min(3))],
        Role::Text => 18.0,
    }
}

fn slide(p: &Painter, width: f32, height: f32, background: Option<u32>, shapes: &[Shape]) {
    let slide_w = width / EMU_PER_POINT;
    let slide_h = height / EMU_PER_POINT;
    let back = background.unwrap_or(PAPER);
    p.fill(area(0.0, 0.0, slide_w, slide_h), back);
    p.clip(area(0.0, 0.0, slide_w, slide_h), || {
        for shape in shapes {
            let (x, y, w, h) = if shape.placed {
                (shape.x, shape.y, shape.w, shape.h)
            } else {
                default_box(shape.role)
            };
            let rect = area(
                x * slide_w,
                y * slide_h,
                (x + w) * slide_w,
                (y + h) * slide_h,
            );
            if let Some(fill) = shape.fill {
                p.fill(rect, fill);
            }
            if let Some(bytes) = &shape.image {
                if let Some((bitmap, _, _)) =
                    p.picture(bytes, rect.right - rect.left, rect.bottom - rect.top)
                {
                    p.bitmap(&bitmap, rect);
                } else {
                    p.fill(rect, 0xEDEDED);
                }
            }
            let ink = if dark(shape.fill.unwrap_or(back)) {
                0xFFFFFF
            } else {
                0x262626
            };
            let inset = 7.2;
            let inner_w = (rect.right - rect.left - 2.0 * inset).max(4.0);
            let title = matches!(shape.role, Role::Title | Role::CenterTitle);
            let measure = |factor: f32| {
                let mut placed = Vec::new();
                let mut total = 0.0;
                for line in &shape.lines {
                    let size = if line.size > 0.0 {
                        line.size
                    } else {
                        default_size(shape.role, line.level)
                    } * shape.scale
                        * factor;
                    let mut look = Look::new(
                        if title { "Calibri Light" } else { "Calibri" },
                        size,
                        line.color.unwrap_or(ink),
                    );
                    if line.bold {
                        look = look.bold();
                    }
                    let indent = f32::from(line.level) * size * 1.1
                        + if line.bullet { size * 0.9 } else { 0.0 };
                    let center =
                        line.center || matches!(shape.role, Role::CenterTitle | Role::Subtitle);
                    let text = if line.text.is_empty() {
                        " "
                    } else {
                        &line.text
                    };
                    let Some(layout) = p.layout(
                        text,
                        look,
                        (inner_w - indent).max(4.0),
                        true,
                        if center {
                            DWRITE_TEXT_ALIGNMENT_CENTER
                        } else {
                            DWRITE_TEXT_ALIGNMENT_LEADING
                        },
                    ) else {
                        continue;
                    };
                    let gap = if placed.is_empty() { 0.0 } else { size * 0.25 };
                    let height = Painter::height(&layout);
                    total += gap + height;
                    placed.push((layout, look, indent, gap, height, line.bullet));
                }
                (placed, total)
            };
            let room = rect.bottom - rect.top - 7.2;
            let (mut placed, mut total) = measure(1.0);
            if total > room && room > 0.0 {
                (placed, total) = measure((room / total).max(0.45) * 0.97);
            }
            let mut cursor = if shape.middle {
                rect.top + ((rect.bottom - rect.top) - total).max(0.0) / 2.0
            } else {
                rect.top + 3.6
            };
            for (layout, look, indent, gap, height, bullet) in placed {
                cursor += gap;
                let left = rect.left + inset + indent;
                if bullet
                    && let Some(mark) =
                        p.layout("•", look, look.size, false, DWRITE_TEXT_ALIGNMENT_LEADING)
                {
                    p.draw(&mark, left - look.size * 0.9, cursor, look.color);
                }
                p.draw(&layout, left, cursor, look.color);
                cursor += height;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut directory = Vec::new();
        for (name, body) in entries {
            let mut encoder =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(body.as_bytes()).unwrap();
            let packed = encoder.finish().unwrap();
            let offset = out.len() as u32;
            out.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&packed);
            directory.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02, 20, 0, 20, 0, 0, 0, 8, 0]);
            directory.extend_from_slice(&[0, 0, 0, 0]);
            directory.extend_from_slice(&0u32.to_le_bytes());
            directory.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            directory.extend_from_slice(&(body.len() as u32).to_le_bytes());
            directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
            directory.extend_from_slice(&[0; 12]);
            directory.extend_from_slice(&offset.to_le_bytes());
            directory.extend_from_slice(name.as_bytes());
        }
        let start = out.len() as u32;
        out.extend_from_slice(&directory);
        out.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06, 0, 0, 0, 0]);
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(directory.len() as u32).to_le_bytes());
        out.extend_from_slice(&start.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn xml_tokens_and_entities() {
        let tokens: Vec<_> =
            Xml::new("<?xml?><a x=\"1\"><!-- c --><b/>t &amp; &#x41;<![CDATA[<z>]]></a>").collect();
        assert_eq!(tokens[0], Tok::Open("a", " x=\"1\"", false));
        assert_eq!(tokens[1], Tok::Open("b", "", true));
        assert_eq!(unescape("t &amp; &#x41;&#66;&bogus; &"), "t & AB&bogus; &");
        assert_eq!(unescape("Tôi & bàn; ở đây"), "Tôi & bàn; ở đây");
        assert_eq!(tokens[3], Tok::Text("<z>"));
        assert_eq!(
            attr(" w:val='Heading1' r:id=\"rId2\"", "r:id").as_deref(),
            Some("rId2")
        );
        assert_eq!(attr(" id=\"2\" r:id=\"rId7\"", "id").as_deref(), Some("2"));
    }

    #[test]
    fn word_document_becomes_styled_blocks() {
        let document = r#"<w:document><w:body>
            <w:p><w:pPr><w:pStyle w:val="Titre1"/><w:jc w:val="center"/></w:pPr><w:r><w:t>Báo cáo</w:t></w:r></w:p>
            <w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Bold </w:t></w:r><w:r><w:rPr><w:i w:val="0"/></w:rPr><w:t>plain &amp; more</w:t></w:r></w:p>
            <w:p><w:pPr><w:numPr><w:ilvl w:val="1"/></w:numPr></w:pPr><w:r><w:t>item</w:t></w:r></w:p>
            <w:p/><w:p/>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B1</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            <mc:AlternateContent><mc:Choice><w:p><w:r><w:t>shown</w:t></w:r></w:p></mc:Choice><mc:Fallback><w:p><w:r><w:t>hidden</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent>
            </w:body></w:document>"#;
        let styles = r#"<w:styles><w:style w:styleId="Titre1"><w:name w:val="heading 1"/></w:style></w:styles>"#;
        let file = zip(&[("word/document.xml", document), ("word/styles.xml", styles)]);
        let Some(Page::Document { flavor, blocks }) = docx(&file) else {
            panic!("no document");
        };
        assert_eq!(flavor, Flavor::Word);
        let Block::Para(title) = &blocks[0] else {
            panic!()
        };
        assert_eq!(title.style, Style::Heading(1));
        assert!(title.center);
        assert_eq!(title.text(), "Báo cáo");
        let Block::Para(mixed) = &blocks[1] else {
            panic!()
        };
        assert_eq!(mixed.spans.len(), 2);
        assert!(mixed.spans[0].bold && !mixed.spans[1].bold && !mixed.spans[1].italic);
        assert_eq!(mixed.spans[1].text, "plain & more");
        let Block::Para(item) = &blocks[2] else {
            panic!()
        };
        assert_eq!((item.marker.as_deref(), item.indent), (Some("•"), 1));
        assert!(matches!(&blocks[3], Block::Para(blank) if blank.is_blank()));
        assert_eq!(
            blocks[4],
            Block::Table(vec![vec!["A1".to_owned(), "B1".to_owned()]], Vec::new())
        );
        let text: Vec<String> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Para(para) => Some(para.text()),
                _ => None,
            })
            .collect();
        assert!(text.contains(&"shown".to_owned()));
        assert!(!text.contains(&"hidden".to_owned()));
    }

    #[test]
    fn workbook_reads_first_visible_sheet_grid() {
        let workbook = r#"<workbook><sheets><sheet name="Hidden" sheetId="1" state="hidden" r:id="rId1"/><sheet name="Doanh thu" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
        let rels = r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="/xl/worksheets/sheet2.xml"/></Relationships>"#;
        let shared = r#"<sst><si><t>Tên</t></si><si><r><t>Giá</t></r><r><t> (đ)</t></r><rPh><t>x</t></rPh></si></sst>"#;
        let sheet = r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>1</v></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>Bút</t></is></c><c r="C2"><v>12500.5</v></c><c r="D2" t="b"><v>1</v></c></row><row><c><v>3</v></c></row></sheetData></worksheet>"#;
        let file = zip(&[
            ("xl/workbook.xml", workbook),
            ("xl/_rels/workbook.xml.rels", rels),
            ("xl/sharedStrings.xml", shared),
            ("xl/worksheets/sheet2.xml", sheet),
        ]);
        let Some(Page::Sheet { name, rows, .. }) = xlsx(&file) else {
            panic!("no sheet");
        };
        assert_eq!(name, "Doanh thu");
        assert_eq!(rows[0][0].text, "Tên");
        assert_eq!(rows[0][2].text, "Giá (đ)");
        assert_eq!(rows[1][0].text, "Bút");
        assert_eq!(rows[1][2].text, "12500.5");
        assert!(rows[1][2].number);
        assert_eq!(rows[1][3].text, "TRUE");
        assert_eq!(rows[2][0].text, "3");
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(27), "AB");
        assert_eq!(column_of("AB12"), Some((27, 11)));
    }

    #[test]
    fn slide_shapes_keep_position_role_and_text() {
        let presentation = r#"<p:presentation><p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst><p:sldSz cx="9144000" cy="6858000"/></p:presentation>"#;
        let rels = r#"<Relationships><Relationship Id="rId2" Target="slides/slide1.xml"/></Relationships>"#;
        let slide = r#"<p:sld><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="1F2937"/></a:solidFill></p:bgPr></p:bg><p:spTree>
            <p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:p><a:r><a:rPr sz="4000" b="1"/><a:t>Kế hoạch</a:t></a:r></a:p></p:txBody></p:sp>
            <p:sp><p:nvSpPr><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="1714500"/><a:ext cx="4572000" cy="3429000"/></a:xfrm><a:solidFill><a:srgbClr val="FFEEDD"/></a:solidFill><a:ln><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></p:spPr>
            <p:txBody><a:bodyPr><a:normAutofit fontScale="62500"/></a:bodyPr><a:p><a:pPr lvl="1"/><a:r><a:t>Một</a:t></a:r></a:p><a:p><a:pPr><a:buNone/></a:pPr><a:r><a:t>Hai</a:t></a:r></a:p></p:txBody></p:sp>
            <p:sp><p:nvSpPr><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>7</a:t></a:r></a:p></p:txBody></p:sp>
            </p:spTree></p:cSld></p:sld>"#;
        let file = zip(&[
            ("ppt/presentation.xml", presentation),
            ("ppt/_rels/presentation.xml.rels", rels),
            ("ppt/slides/slide1.xml", slide),
        ]);
        let Some(Page::Slide {
            width,
            background,
            shapes,
            ..
        }) = pptx(&file)
        else {
            panic!("no slide");
        };
        assert_eq!(width, 9_144_000.0);
        assert_eq!(background, Some(0x1F2937));
        assert_eq!(shapes.len(), 2);
        assert_eq!(shapes[0].role, Role::Title);
        assert!(!shapes[0].placed);
        assert_eq!(shapes[0].lines[0].text, "Kế hoạch");
        assert_eq!(shapes[0].lines[0].size, 40.0);
        assert!(shapes[0].lines[0].bold);
        let body = &shapes[1];
        assert!(body.placed);
        assert!((body.x - 0.1).abs() < 1e-4 && (body.w - 0.5).abs() < 1e-4);
        assert_eq!(body.fill, Some(0xFFEEDD));
        assert!((body.scale - 0.625).abs() < 1e-4);
        assert!(body.lines[0].bullet && body.lines[0].level == 1);
        assert!(!body.lines[1].bullet);
    }

    #[test]
    fn markdown_blocks_and_inline_spans() {
        let text = "Tiêu đề\n=======\n\nĐoạn **đậm** và *nghiêng*\nnối `mã` [link](http://x).\n\n## Mục\n- a\n  - b\n3. ba\n- [x] xong\n> trích\n\n---\n| A | B |\n|---|:-:|\n| 1 | **2** |\n```rs\nfn main() {}\n```\n";
        let blocks = markdown(text);
        let Block::Para(title) = &blocks[0] else {
            panic!()
        };
        assert_eq!(
            (title.style, title.text()),
            (Style::Heading(1), "Tiêu đề".to_owned())
        );
        let Block::Para(body) = &blocks[1] else {
            panic!()
        };
        assert_eq!(body.text(), "Đoạn đậm và nghiêng nối mã link.");
        assert!(body.spans.iter().any(|s| s.bold && s.text == "đậm"));
        assert!(body.spans.iter().any(|s| s.italic && s.text == "nghiêng"));
        assert!(body.spans.iter().any(|s| s.code && s.text == "mã"));
        assert!(body.spans.iter().any(|s| s.link && s.text == "link"));
        assert!(matches!(&blocks[2], Block::Para(p) if p.style == Style::Heading(2)));
        assert!(
            matches!(&blocks[3], Block::Para(p) if p.marker.as_deref() == Some("•") && p.indent == 0)
        );
        assert!(matches!(&blocks[4], Block::Para(p) if p.indent == 1));
        assert!(matches!(&blocks[5], Block::Para(p) if p.marker.as_deref() == Some("3.")));
        assert!(matches!(&blocks[6], Block::Para(p) if p.marker.as_deref() == Some("☑")));
        assert!(matches!(&blocks[7], Block::Para(p) if p.style == Style::Quote));
        assert_eq!(blocks[8], Block::Rule);
        assert_eq!(
            blocks[9],
            Block::Table(
                vec![
                    vec!["A".to_owned(), "B".to_owned()],
                    vec!["1".to_owned(), "2".to_owned()]
                ],
                Vec::new()
            )
        );
        assert_eq!(blocks[10], Block::Code(vec!["fn main() {}".to_owned()]));
        assert_eq!(inline("snake_case_name").len(), 1);
    }

    #[test]
    fn html_in_markdown_keeps_text_and_alignment() {
        let blocks = markdown(
            "<p align=\"center\"><img src=\"a.png\"></p>

<h1 align=\"center\">Gonavo</h1>

<p align=\"center\">
  Fast &amp; small<br>launcher
</p>

Press <kbd>Alt</kbd> now, 2 < 3.
",
        );
        assert_eq!(blocks.len(), 3);
        let Block::Para(title) = &blocks[0] else {
            panic!()
        };
        assert_eq!((title.style, title.center), (Style::Heading(1), true));
        assert_eq!(title.text(), "Gonavo");
        let Block::Para(lead) = &blocks[1] else {
            panic!()
        };
        assert_eq!(lead.text(), "Fast & small launcher");
        let Block::Para(body) = &blocks[2] else {
            panic!()
        };
        assert_eq!(body.text(), "Press Alt now, 2 < 3.");
    }

    #[test]
    fn placeholders_inherit_layout_then_master_frames() {
        let layout = r#"<p:sldLayout><p:cSld><p:spTree>
            <p:sp><p:nvSpPr><p:nvPr><p:ph type="ctrTitle"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="1000"/><a:ext cx="5000" cy="2000"/></a:xfrm></p:spPr></p:sp>
            <p:sp><p:nvSpPr><p:nvPr><p:ph idx="13"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="5000" y="0"/><a:ext cx="5000" cy="5000"/></a:xfrm></p:spPr></p:sp>
            </p:spTree></p:cSld></p:sldLayout>"#;
        let master = r#"<p:sldMaster><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="102030"/></a:solidFill></p:bgPr></p:bg><p:spTree>
            <p:sp><p:nvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="1000" y="3000"/><a:ext cx="8000" cy="6000"/></a:xfrm></p:spPr></p:sp>
            </p:spTree></p:cSld></p:sldMaster>"#;
        let (layout_frames, layout_back) = frames(layout, 10_000.0, 10_000.0);
        let (master_frames, master_back) = frames(master, 10_000.0, 10_000.0);
        assert_eq!((layout_back, master_back), (None, Some(0x102030)));
        assert_eq!(
            inherit(&layout_frames, "title", None, false),
            Some([0.0, 0.1, 0.5, 0.2])
        );
        assert_eq!(
            inherit(&layout_frames, "", Some(13), false),
            Some([0.5, 0.0, 0.5, 0.5])
        );
        assert_eq!(inherit(&layout_frames, "subTitle", Some(1), false), None);
        assert_eq!(
            inherit(&master_frames, "subTitle", Some(1), true),
            Some([0.1, 0.3, 0.8, 0.6])
        );
    }

    #[test]
    fn delimited_rows_handle_quotes_and_separators() {
        let rows = delimited("name;price\n\"Bút; xanh\";1,5\n\"a \"\"b\"\"\";2\n", false);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1][0].text, "Bút; xanh");
        assert!(rows[1][1].number);
        assert_eq!(rows[2][0].text, "a \"b\"");
        let tabs = delimited("a\tb\n1\t2", true);
        assert_eq!(tabs[1][1].text, "2");
    }

    #[test]
    fn relationship_paths_resolve() {
        assert_eq!(resolve("word", "media/image1.png"), "word/media/image1.png");
        assert_eq!(resolve("ppt/slides", "../media/a.png"), "ppt/media/a.png");
        assert_eq!(resolve("xl", "/xl/worksheets/s.xml"), "xl/worksheets/s.xml");
        assert_eq!(number("0.30000000000000004"), "0.3");
        assert_eq!(number("42"), "42");
    }

    fn bmp(width: i32, height: i32, pixels: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let size = 54 + pixels.len() as u32;
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0]);
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&(-height).to_le_bytes());
        out.extend_from_slice(&[1, 0, 32, 0, 0, 0, 0, 0]);
        out.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
        out.extend_from_slice(&[0; 16]);
        out.extend_from_slice(pixels);
        out
    }

    #[test]
    fn every_page_kind_renders_opaque_ink() {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let photo = bmp(
            4,
            2,
            &[
                200, 80, 20, 255, 200, 80, 20, 255, 20, 160, 40, 255, 20, 160, 40, 255, 40, 40,
                200, 255, 40, 40, 200, 255, 90, 90, 90, 255, 90, 90, 90, 255,
            ],
        );
        let mut word_blocks = markdown(
            "# Báo cáo quý

Doanh thu **tăng 12%** so với *cùng kỳ*.

- Một
- Hai

| Tháng | Số |
|---|---|
| 1 | 20 |
",
        );
        word_blocks.push(Block::Image {
            bytes: photo.clone(),
            width: 200.0,
            height: 100.0,
        });
        let pages = [
            (
                "word",
                Page::Document {
                    flavor: Flavor::Word,
                    blocks: word_blocks,
                },
            ),
            (
                "markdown",
                Page::Document {
                    flavor: Flavor::Markdown,
                    blocks: markdown(
                        "# Gonavo

A **fast** launcher with `code` and [links](x).

> quote

```
fn main() {}
```
",
                    ),
                },
            ),
            (
                "code",
                Page::Text {
                    lines: vec![
                        "fn main() {".to_owned(),
                        "	println!(\"hi\");".to_owned(),
                        "}".to_owned(),
                    ],
                    wrap: false,
                },
            ),
            (
                "sheet",
                Page::Sheet {
                    name: "Doanh thu".to_owned(),
                    rows: delimited(
                        "Tên,Giá
Bút,12500
Vở,8000
",
                        false,
                    ),
                    widths: vec![0.0, 90.0],
                },
            ),
            (
                "slide",
                Page::Slide {
                    width: 12_192_000.0,
                    height: 6_858_000.0,
                    background: None,
                    shapes: vec![
                        Shape {
                            role: Role::Title,
                            scale: 1.0,
                            middle: true,
                            lines: vec![Line {
                                text: "Kế hoạch 2027".to_owned(),
                                ..Line::default()
                            }],
                            ..Shape::default()
                        },
                        Shape {
                            role: Role::Body,
                            scale: 1.0,
                            lines: vec![Line {
                                text: "Mở rộng".to_owned(),
                                bullet: true,
                                ..Line::default()
                            }],
                            ..Shape::default()
                        },
                        Shape {
                            placed: true,
                            x: 0.6,
                            y: 0.3,
                            w: 0.3,
                            h: 0.3,
                            image: Some(photo.clone()),
                            ..Shape::default()
                        },
                    ],
                },
            ),
            ("picture", Page::Picture(photo)),
        ];
        let snapshots = std::env::var("GONAVO_PAGE_SNAPSHOT_DIR").ok();
        for (name, page) in &pages {
            let (width, height, pixels) = render(page, 1.5).expect(name);
            assert!(width > 0 && height > 0, "{name}");
            assert_eq!(pixels.len(), (width * height * 4) as usize, "{name}");
            assert!(
                pixels.as_chunks::<4>().0.iter().all(|px| px[3] == 255),
                "{name} is not opaque"
            );
            let ink = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[0].max(px[1]).max(px[2]) < 140)
                .count();
            if *name == "picture" {
                assert_eq!((width, height), (4, 2));
            } else {
                assert!(ink > 40, "{name} has no visible content ({ink})");
            }
            if let Some(dir) = &snapshots {
                std::fs::write(
                    Path::new(dir).join(format!("{name}.bmp")),
                    bmp(width, height, &pixels),
                )
                .unwrap();
            }
        }
        let (width, height, _) = render(&pages[0].1, 1.0).unwrap();
        assert_eq!(
            (width, height),
            (DOC_OUT as i32, (DOC_H * DOC_OUT / DOC_W).round() as i32)
        );
    }

    #[test]
    #[ignore]
    fn real_files_render_with_timing() {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let files = std::env::var("GONAVO_PAGE_FILES").expect("set GONAVO_PAGE_FILES");
        let snapshots = std::env::var("GONAVO_PAGE_SNAPSHOT_DIR").ok();
        let repeat: usize = std::env::var("GONAVO_PAGE_REPEAT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let private = || {
            std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    &format!(
                        "(Get-Process -Id {}).PrivateMemorySize64",
                        std::process::id()
                    ),
                ])
                .output()
                .ok()
                .and_then(|out| {
                    String::from_utf8_lossy(&out.stdout)
                        .trim()
                        .parse::<f64>()
                        .ok()
                })
                .map_or(0.0, |bytes| bytes / (1024.0 * 1024.0))
        };
        if repeat > 0 {
            let list: Vec<&str> = files.split(';').filter(|f| !f.is_empty()).collect();
            let run = |count: usize| {
                for index in 0..count {
                    let page = read(Path::new(list[index % list.len()]), true).unwrap();
                    render(&page, 1.5).unwrap();
                }
            };
            run(list.len() * 3);
            let before = private();
            run(repeat);
            let middle = private();
            run(repeat);
            println!(
                "renders,{repeat}x2,private_mib,{before:.1}->{middle:.1}->{:.1}",
                private()
            );
        }
        println!("file,read_ms,render_ms,width,height");
        for (index, file) in files.split(';').filter(|f| !f.is_empty()).enumerate() {
            let path = Path::new(file);
            let started = std::time::Instant::now();
            let page = read(path, true).expect(file);
            let parsed = started.elapsed();
            let (width, height, pixels) = render(&page, 1.5).expect(file);
            let rendered = started.elapsed() - parsed;
            println!(
                "{},{:.1},{:.1},{width},{height}",
                path.file_name().unwrap().to_string_lossy(),
                parsed.as_secs_f64() * 1000.0,
                rendered.as_secs_f64() * 1000.0
            );
            if let Some(dir) = &snapshots {
                std::fs::write(
                    Path::new(dir).join(format!("real{index}.bmp")),
                    bmp(width, height, &pixels),
                )
                .unwrap();
            }
        }
    }
}

use crate::catalog::{EntryKind, Query, SortBy, fold, name_stem, path_noise};
use crate::i18n::Language;
use crate::settings::Settings;
use crate::{broker, content, fuzzy};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_LIMIT: usize = 20;
const QUERY_LIMIT: usize = 4096;
const NOTHING_FOUND: u8 = 1;
const FAILED: u8 = 2;

const HELP_EN: &str = "Finds apps, files and folders from the keyboard.

Search (no administrator needed):
  gonavo query [words]...   Find files and folders by name, size or date. Short form: gonavo q
    .pdf .docx              Keep only files with these extensions
    in: <text> [.docx]      Look inside documents (Office, text, code). Best effort: scans
                            recently modified candidates in parallel (notes/Office first)
    --in <dir>              Limit search to one local NTFS folder
    --exclude <dir>         Skip a local NTFS folder and everything inside it (repeatable)
    -n, --limit <N>         Print at most N results (default 20, up to 1000 per drive)
    --files, --folders      Print only files, or only folders
    --exact                 Match the full file or folder name exactly
    --no-nested             Skip matches nested inside another matched folder
    --max-depth <N>         Limit folder depth from --in (or drive root); 1 = direct children
    --min-size <size>       Keep only items at least this large (1KB=1024; e.g. 50MB, 1.5GB)
    --max-size <size>       Keep only items at most this large
    --older-than <age|date> Keep only items modified before age/date (e.g. 30d, 6mo, 2026-01-01)
    --newer-than <age|date> Keep only items modified after age/date
    --sort <field>          Sort by name (default), size (largest first) or modified (newest)
    --reverse               Reverse the sort order (smallest or oldest first)
    --json                  Print a JSON array of path, name, type, size (recursive for folders),
                            modified (plus snippet for in:), with non-ASCII written as \\uXXXX
    --                      Treat everything after it as search words

  Search words can be omitted when using --in, --exclude, --files, --folders, --sort, --max-depth,
  size or date filters. Results come from the running Gonavo service, up to 1000 per drive, keeping
  duplicate names. Only items the calling account can open are returned. Drives excluded in Gonavo
  settings are skipped unless --in names a folder on them. Exit status: 0 found, 1 nothing found,
  2 error.

Examples:
  gonavo q report .pdf
  gonavo q --in . main.rs
  gonavo q --in D:\\ --files --sort size -n 50 --json
  gonavo q --in D:\\ --folders --max-depth 1 --sort size --json
  gonavo q --folders --exact node_modules --no-nested --sort size --json
  gonavo q --in D:\\ --files --exclude \"D:\\Games\" --min-size 100MB --older-than 30d --sort size
  gonavo q in: invoice 2026 .docx --json

Other commands:
  gonavo launch [Alt+Space]       Open the search window, optionally with a shortcut for this run
  gonavo update                   Install a newer version from GitHub Releases
  gonavo enable <feature>...      Turn on web-suggestions, dictionary or update-check for this account
  gonavo disable <feature>...     Turn them off
  gonavo install                  Install the service and the search window (administrator)
  gonavo uninstall                Remove the service and the search window (administrator)
  gonavo --version                Print the version

Diagnostics (administrator):
  gonavo index D:                 Build or refresh the index of one drive
  gonavo search D: <name>         Search one drive directly and print up to 20 paths
  gonavo measure D:               Print READY, then time each query read from standard input
  gonavo broker                   Run the indexer in this window";

const HELP_VI: &str = "Tìm và mở ứng dụng, tệp và thư mục bằng bàn phím.

Tìm kiếm (không cần quyền quản trị):
  gonavo query [từ khóa]...   Tìm tệp và thư mục theo tên, dung lượng hoặc ngày sửa. Gõ tắt: gonavo q
    .pdf .docx                Chỉ giữ tệp có các phần mở rộng này
    in: <nội dung> [.docx]    Tìm chữ bên trong tài liệu (Office, văn bản, mã nguồn). Chỉ quét
                              một phần, ưu tiên ghi chú và tệp Office mới sửa, chạy song song
    --in <thư mục>            Giới hạn tìm kiếm trong một thư mục trên ổ NTFS cục bộ
    --exclude <thư mục>       Loại trừ một thư mục trên ổ NTFS và mọi mục bên trong (lặp lại được)
    -n, --limit <N>           In tối đa N kết quả (mặc định 20, tối đa 1000 mỗi ổ)
    --files, --folders        Chỉ in tệp, hoặc chỉ in thư mục
    --exact                   Khớp chính xác trọn tên tệp hoặc thư mục
    --no-nested               Bỏ kết quả nằm lồng bên trong một thư mục khác đã khớp
    --max-depth <N>           Giới hạn độ sâu từ --in (hoặc gốc ổ); 1 = mục con trực tiếp
    --min-size <cỡ>           Chỉ giữ mục lớn hơn hoặc bằng mức này (1KB=1024; vd 50MB, 1.5GB)
    --max-size <cỡ>           Chỉ giữ mục nhỏ hơn hoặc bằng mức này
    --older-than <tuổi|ngày>  Chỉ giữ mục sửa trước mốc này (vd 30d, 6mo, 2026-01-01)
    --newer-than <tuổi|ngày>  Chỉ giữ mục sửa sau mốc này
    --sort <kiểu>             Xếp theo name (mặc định), size (lớn nhất trước) hoặc modified (mới nhất)
    --reverse                 Đảo chiều sắp xếp (nhỏ nhất hoặc cũ nhất trước)
    --json                    In mảng JSON gồm path, name, type, size (tổng đệ quy với thư mục),
                              modified (thêm snippet khi dùng in:), ký tự ngoài ASCII dạng \\uXXXX
    --                        Coi mọi thứ phía sau là từ khóa

  Có thể bỏ trống từ khóa khi dùng --in, --exclude, --files, --folders, --sort, --max-depth hoặc
  bộ lọc dung lượng/ngày sửa. Kết quả lấy từ dịch vụ Gonavo đang chạy, tối đa 1000 mục mỗi ổ, giữ
  đủ bản trùng tên. Chỉ trả về mục mà tài khoản chạy lệnh mở được. Các ổ đã loại trừ trong cài đặt
  Gonavo được bỏ qua trừ khi --in chỉ đích danh thư mục trên ổ đó. Mã thoát: 0 có kết quả, 1 không
  có kết quả, 2 lỗi.

Ví dụ:
  gonavo q báo cáo .pdf
  gonavo q --in . main.rs
  gonavo q --in D:\\ --files --sort size -n 50 --json
  gonavo q --in D:\\ --folders --max-depth 1 --sort size --json
  gonavo q --folders --exact node_modules --no-nested --sort size --json
  gonavo q --in D:\\ --files --exclude \"D:\\Games\" --min-size 100MB --older-than 30d --sort size
  gonavo q in: hóa đơn 2026 .docx --json

Lệnh khác:
  gonavo launch [Alt+Space]       Mở cửa sổ tìm, có thể kèm phím tắt cho lượt chạy đó
  gonavo update                   Cài bản mới hơn từ GitHub Releases
  gonavo enable <tính năng>...    Bật web-suggestions, dictionary hoặc update-check cho tài khoản này
  gonavo disable <tính năng>...   Tắt các tính năng đó
  gonavo install                  Cài dịch vụ và cửa sổ tìm (cần quyền quản trị)
  gonavo uninstall                Gỡ dịch vụ và cửa sổ tìm (cần quyền quản trị)
  gonavo --version                In phiên bản

Chẩn đoán (cần quyền quản trị):
  gonavo index D:                 Tạo hoặc cập nhật chỉ mục một ổ
  gonavo search D: <tên>          Tìm trực tiếp trên một ổ và in tối đa 20 đường dẫn
  gonavo measure D:               In READY, rồi đo thời gian từng truy vấn đọc từ đầu vào chuẩn
  gonavo broker                   Chạy bộ lập chỉ mục trong cửa sổ này";

pub fn vietnamese() -> bool {
    static VIETNAMESE: OnceLock<bool> = OnceLock::new();
    *VIETNAMESE.get_or_init(|| Settings::load().resolved_language() == Language::Vi)
}

pub fn say<'a>(vi: &'a str, en: &'a str) -> &'a str {
    if vietnamese() { vi } else { en }
}

pub fn help() -> String {
    format!(
        "Gonavo {}\n{}",
        env!("CARGO_PKG_VERSION"),
        say(HELP_VI, HELP_EN)
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Only {
    Files,
    Folders,
}

#[derive(PartialEq, Eq, Debug)]
pub struct Search {
    pub query: String,
    pub limit: usize,
    pub only: Option<Only>,
    pub scope: Option<PathBuf>,
    pub exclude: Vec<PathBuf>,
    pub exact: bool,
    pub no_nested: bool,
    pub max_depth: Option<u32>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub modified_after: Option<u32>,
    pub modified_before: Option<u32>,
    pub sort: SortBy,
    pub reverse: bool,
    pub json: bool,
}

#[derive(PartialEq, Eq, Debug)]
pub enum Request {
    Search(Search),
    Help,
}

#[derive(PartialEq, Eq, Debug)]
pub enum ArgError {
    Empty,
    ExactNeedsQuery,
    MissingLimit,
    MissingScope,
    MissingExclude,
    MissingMaxDepth,
    MissingSize(&'static str),
    MissingTime(&'static str),
    MissingSort,
    BadLimit(String),
    BadMaxDepth(String),
    BadSize(String),
    BadTime(String),
    BadSort(String),
    InvalidSizeRange,
    InvalidTimeRange,
    Unknown(String),
    Conflict,
    NotUnicode,
}

impl ArgError {
    fn message(&self) -> String {
        match self {
            Self::Empty => say(
                "Nhập tên tệp/thư mục hoặc bộ lọc cần tìm, ví dụ: gonavo q báo cáo .pdf hoặc gonavo q --files --sort size",
                "Type a file/folder name or filter to search, for example: gonavo q report .pdf or gonavo q --files --sort size",
            )
            .to_owned(),
            Self::ExactNeedsQuery => say(
                "--exact cần một tên tệp hoặc thư mục cụ thể.",
                "--exact requires a file or folder name to match.",
            )
            .to_owned(),
            Self::MissingLimit => say(
                "Sau -n hoặc --limit cần một số nguyên dương.",
                "-n and --limit need a positive whole number.",
            )
            .to_owned(),
            Self::MissingScope => say(
                "Sau --in cần đường dẫn tới một thư mục.",
                "--in needs a folder path.",
            )
            .to_owned(),
            Self::MissingExclude => say(
                "Sau --exclude cần đường dẫn tới một thư mục.",
                "--exclude needs a folder path.",
            )
            .to_owned(),
            Self::MissingMaxDepth => say(
                "Sau --max-depth cần một số nguyên dương (1 = mục con trực tiếp).",
                "--max-depth needs a positive whole number (1 = direct children).",
            )
            .to_owned(),
            Self::MissingSize(flag) => format!(
                "{} {flag} {}",
                say("Sau", "After"),
                say(
                    "cần mức dung lượng, ví dụ 50MB hoặc 1.5GB.",
                    "a size is required, for example 50MB or 1.5GB."
                )
            ),
            Self::MissingTime(flag) => format!(
                "{} {flag} {}",
                say("Sau", "After"),
                say(
                    "cần khoảng thời gian hoặc ngày, ví dụ 30d, 6mo hoặc 2026-01-01.",
                    "an age or date is required, for example 30d, 6mo or 2026-01-01."
                )
            ),
            Self::MissingSort => say(
                "Sau --sort cần một trong các giá trị: name, size, modified.",
                "--sort needs one of: name, size, modified.",
            )
            .to_owned(),
            Self::BadLimit(value) => format!(
                "{} {value}",
                say(
                    "Số kết quả phải là số nguyên dương, không phải",
                    "The result limit must be a positive whole number, not"
                )
            ),
            Self::BadMaxDepth(value) => format!(
                "{} {value}",
                say(
                    "Độ sâu --max-depth phải là số nguyên dương, không phải",
                    "--max-depth must be a positive whole number, not"
                )
            ),
            Self::BadSize(value) => format!(
                "{} {value}. {}",
                say("Dung lượng không hợp lệ:", "Invalid size:"),
                say(
                    "Dùng dạng 1024, 500KB, 50MB, 1.5GB hoặc 2TB.",
                    "Use forms like 1024, 500KB, 50MB, 1.5GB or 2TB."
                )
            ),
            Self::BadTime(value) => format!(
                "{} {value}. {}",
                say("Mốc thời gian không hợp lệ:", "Invalid age or date:"),
                say(
                    "Dùng dạng 12h, 30d, 4w, 6mo, 1y hoặc YYYY-MM-DD.",
                    "Use forms like 12h, 30d, 4w, 6mo, 1y or YYYY-MM-DD."
                )
            ),
            Self::BadSort(value) => format!(
                "{} {value}. {}",
                say("Kiểu sắp xếp không hợp lệ:", "Invalid sort field:"),
                say("Chọn name, size hoặc modified.", "Choose name, size or modified.")
            ),
            Self::InvalidSizeRange => say(
                "--min-size không được lớn hơn --max-size.",
                "--min-size cannot be larger than --max-size.",
            )
            .to_owned(),
            Self::InvalidTimeRange => say(
                "Khoảng ngày sửa trống (--newer-than nằm sau --older-than).",
                "The modified date range is empty (--newer-than is after --older-than).",
            )
            .to_owned(),
            Self::Unknown(option) => format!(
                "{} {option}. {}",
                say("Không có tùy chọn", "Unknown option"),
                say(
                    "Đặt -- trước từ khóa bắt đầu bằng dấu gạch ngang. Xem gonavo --help.",
                    "Put -- before search words that start with a dash. See gonavo --help."
                )
            ),
            Self::Conflict => say(
                "Chỉ chọn một trong --files hoặc --folders.",
                "Choose either --files or --folders, not both.",
            )
            .to_owned(),
            Self::NotUnicode => say(
                "Đối số chứa ký tự không hợp lệ.",
                "An argument is not valid Unicode text.",
            )
            .to_owned(),
        }
    }
}

pub fn parse(args: &[OsString]) -> Result<Request, ArgError> {
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    parse_at(args, now_secs)
}

fn parse_at(args: &[OsString], now_secs: u64) -> Result<Request, ArgError> {
    let mut words = Vec::new();
    let mut limit = DEFAULT_LIMIT;
    let mut only = None;
    let mut scope = None;
    let mut exclude = Vec::new();
    let mut exact = false;
    let mut no_nested = false;
    let mut max_depth = None;
    let mut min_size = None;
    let mut max_size = None;
    let mut modified_after = None;
    let mut modified_before = None;
    let mut sort = SortBy::Name;
    let mut reverse = false;
    let mut json = false;
    let mut literal = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let arg = arg.to_str().ok_or(ArgError::NotUnicode)?;
        if literal || arg == "-" || !arg.starts_with('-') {
            words.push(arg);
            continue;
        }
        match arg {
            "--" => literal = true,
            "-h" | "--help" => return Ok(Request::Help),
            "--json" => json = true,
            "--exact" => exact = true,
            "--no-nested" => no_nested = true,
            "--reverse" => reverse = true,
            "--files" | "--folders" => {
                let wanted = if arg == "--files" {
                    Only::Files
                } else {
                    Only::Folders
                };
                if only.is_some_and(|current| current != wanted) {
                    return Err(ArgError::Conflict);
                }
                only = Some(wanted);
            }
            "--in" => {
                let value = args
                    .next()
                    .ok_or(ArgError::MissingScope)?
                    .to_str()
                    .ok_or(ArgError::NotUnicode)?;
                if value.trim().is_empty() {
                    return Err(ArgError::MissingScope);
                }
                scope = Some(PathBuf::from(value));
            }
            "--exclude" => {
                let value = args
                    .next()
                    .ok_or(ArgError::MissingExclude)?
                    .to_str()
                    .ok_or(ArgError::NotUnicode)?;
                if value.trim().is_empty() {
                    return Err(ArgError::MissingExclude);
                }
                exclude.push(PathBuf::from(value));
            }
            "--max-depth" => {
                let value = args
                    .next()
                    .ok_or(ArgError::MissingMaxDepth)?
                    .to_str()
                    .ok_or(ArgError::NotUnicode)?;
                max_depth = Some(parse_max_depth(value)?);
            }
            "--min-size" => {
                let value = args
                    .next()
                    .ok_or(ArgError::MissingSize("--min-size"))?
                    .to_str()
                    .ok_or(ArgError::NotUnicode)?;
                min_size = Some(parse_size(value)?);
            }
            "--max-size" => {
                let value = args
                    .next()
                    .ok_or(ArgError::MissingSize("--max-size"))?
                    .to_str()
                    .ok_or(ArgError::NotUnicode)?;
                max_size = Some(parse_size(value)?);
            }
            "--older-than" => {
                let value = args
                    .next()
                    .ok_or(ArgError::MissingTime("--older-than"))?
                    .to_str()
                    .ok_or(ArgError::NotUnicode)?;
                modified_before = Some(parse_time_bound(value, now_secs, true)?);
            }
            "--newer-than" => {
                let value = args
                    .next()
                    .ok_or(ArgError::MissingTime("--newer-than"))?
                    .to_str()
                    .ok_or(ArgError::NotUnicode)?;
                modified_after = Some(parse_time_bound(value, now_secs, false)?);
            }
            "--sort" => {
                let value = args
                    .next()
                    .ok_or(ArgError::MissingSort)?
                    .to_str()
                    .ok_or(ArgError::NotUnicode)?;
                sort = parse_sort(value)?;
            }
            "-n" | "--limit" => {
                let value = args.next().ok_or(ArgError::MissingLimit)?;
                limit = parse_limit(value.to_str().ok_or(ArgError::NotUnicode)?)?;
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--in=") {
                    if value.trim().is_empty() {
                        return Err(ArgError::MissingScope);
                    }
                    scope = Some(PathBuf::from(value));
                    continue;
                }
                if let Some(value) = arg.strip_prefix("--exclude=") {
                    if value.trim().is_empty() {
                        return Err(ArgError::MissingExclude);
                    }
                    exclude.push(PathBuf::from(value));
                    continue;
                }
                if let Some(value) = arg.strip_prefix("--max-depth=") {
                    max_depth = Some(parse_max_depth(value)?);
                    continue;
                }
                if let Some(value) = arg.strip_prefix("--min-size=") {
                    min_size = Some(parse_size(value)?);
                    continue;
                }
                if let Some(value) = arg.strip_prefix("--max-size=") {
                    max_size = Some(parse_size(value)?);
                    continue;
                }
                if let Some(value) = arg.strip_prefix("--older-than=") {
                    modified_before = Some(parse_time_bound(value, now_secs, true)?);
                    continue;
                }
                if let Some(value) = arg.strip_prefix("--newer-than=") {
                    modified_after = Some(parse_time_bound(value, now_secs, false)?);
                    continue;
                }
                if let Some(value) = arg.strip_prefix("--sort=") {
                    sort = parse_sort(value)?;
                    continue;
                }
                let joined = arg.strip_prefix("--limit=").or_else(|| {
                    arg.strip_prefix("-n").filter(|digits| {
                        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
                    })
                });
                match joined {
                    Some(value) => limit = parse_limit(value)?,
                    None => return Err(ArgError::Unknown(arg.to_owned())),
                }
            }
        }
    }
    if min_size.is_some() && max_size.is_some() && min_size > max_size {
        return Err(ArgError::InvalidSizeRange);
    }
    if modified_after.is_some() && modified_before.is_some() && modified_after > modified_before {
        return Err(ArgError::InvalidTimeRange);
    }
    let query = words.join(" ");
    if query.trim().is_empty() {
        if exact {
            return Err(ArgError::ExactNeedsQuery);
        }
        let constrained = scope.is_some()
            || !exclude.is_empty()
            || only.is_some()
            || sort != SortBy::Name
            || min_size.is_some()
            || max_size.is_some()
            || modified_after.is_some()
            || modified_before.is_some()
            || max_depth.is_some();
        if !constrained {
            return Err(ArgError::Empty);
        }
    }
    Ok(Request::Search(Search {
        query,
        limit,
        only,
        scope,
        exclude,
        exact,
        no_nested,
        max_depth,
        min_size,
        max_size,
        modified_after,
        modified_before,
        sort,
        reverse,
        json,
    }))
}

fn parse_limit(value: &str) -> Result<usize, ArgError> {
    match value.parse::<usize>() {
        Ok(limit) if limit > 0 => Ok(limit),
        _ => Err(ArgError::BadLimit(value.to_owned())),
    }
}

fn parse_max_depth(value: &str) -> Result<u32, ArgError> {
    match value.parse::<u32>() {
        Ok(depth) if depth > 0 => Ok(depth),
        _ => Err(ArgError::BadMaxDepth(value.to_owned())),
    }
}

fn parse_sort(value: &str) -> Result<SortBy, ArgError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "name" => Ok(SortBy::Name),
        "size" => Ok(SortBy::Size),
        "modified" => Ok(SortBy::Modified),
        _ => Err(ArgError::BadSort(value.to_owned())),
    }
}

pub fn parse_size(raw: &str) -> Result<u64, ArgError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ArgError::BadSize(raw.to_owned()));
    }
    let split_at = trimmed
        .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
        .unwrap_or(trimmed.len());
    let (num_part, unit_part) = trimmed.split_at(split_at);
    if num_part.is_empty() || num_part == "." {
        return Err(ArgError::BadSize(raw.to_owned()));
    }
    let unit = unit_part.trim().to_ascii_lowercase();
    let mult: u64 = match unit.as_str() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1024,
        "m" | "mb" | "mib" => 1024 * 1024,
        "g" | "gb" | "gib" => 1024 * 1024 * 1024,
        "t" | "tb" | "tib" => 1024 * 1024 * 1024 * 1024,
        _ => return Err(ArgError::BadSize(raw.to_owned())),
    };
    let mut parts = num_part.split('.');
    let int_str = parts.next().unwrap_or("");
    let frac_str = parts.next();
    if parts.next().is_some() {
        return Err(ArgError::BadSize(raw.to_owned()));
    }
    let int_val: u64 = if int_str.is_empty() {
        0
    } else {
        int_str
            .parse::<u64>()
            .map_err(|_| ArgError::BadSize(raw.to_owned()))?
    };
    let base = int_val
        .checked_mul(mult)
        .ok_or_else(|| ArgError::BadSize(raw.to_owned()))?;
    let frac_bytes = match frac_str {
        None | Some("") => 0u64,
        Some(frac) => {
            if !frac.bytes().all(|b| b.is_ascii_digit()) {
                return Err(ArgError::BadSize(raw.to_owned()));
            }
            let take = frac.len().min(9);
            let frac_val: u128 = frac[..take]
                .parse::<u128>()
                .map_err(|_| ArgError::BadSize(raw.to_owned()))?;
            let scale = 10u128.pow(take as u32);
            ((frac_val * u128::from(mult)) / scale) as u64
        }
    };
    base.checked_add(frac_bytes)
        .ok_or_else(|| ArgError::BadSize(raw.to_owned()))
}

fn parse_time_bound(raw: &str, now_secs: u64, older: bool) -> Result<u32, ArgError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ArgError::BadTime(raw.to_owned()));
    }
    if trimmed.contains('-') {
        let secs = parse_iso_utc(trimmed).ok_or_else(|| ArgError::BadTime(raw.to_owned()))?;
        let adjusted = if older && trimmed.len() == 10 {
            secs.saturating_sub(1)
        } else {
            secs
        };
        return u32::try_from(adjusted).map_err(|_| ArgError::BadTime(raw.to_owned()));
    }
    let split_at = trimmed
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let (num_part, unit_part) = trimmed.split_at(split_at);
    if num_part.is_empty() || unit_part.is_empty() {
        return Err(ArgError::BadTime(raw.to_owned()));
    }
    let amount = num_part
        .parse::<u64>()
        .map_err(|_| ArgError::BadTime(raw.to_owned()))?;
    let unit_secs: u64 = match unit_part.to_ascii_lowercase().as_str() {
        "s" => 1,
        "m" | "min" => 60,
        "h" => 3_600,
        "d" => 86_400,
        "w" => 7 * 86_400,
        "mo" => 30 * 86_400,
        "y" => 365 * 86_400,
        _ => return Err(ArgError::BadTime(raw.to_owned())),
    };
    let delta = amount
        .checked_mul(unit_secs)
        .ok_or_else(|| ArgError::BadTime(raw.to_owned()))?;
    let bound = now_secs.saturating_sub(delta).min(u64::from(u32::MAX)) as u32;
    Ok(bound)
}

fn parse_iso_utc(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    let (date_part, h, m, s) = if bytes.len() == 10 {
        (text, 0u64, 0u64, 0u64)
    } else if bytes.len() == 20
        && (bytes[10] == b'T' || bytes[10] == b't')
        && bytes[13] == b':'
        && bytes[16] == b':'
        && (bytes[19] == b'Z' || bytes[19] == b'z')
    {
        let h = text[11..13].parse::<u64>().ok()?;
        let m = text[14..16].parse::<u64>().ok()?;
        let s = text[17..19].parse::<u64>().ok()?;
        if h >= 24 || m >= 60 || s >= 60 {
            return None;
        }
        (&text[..10], h, m, s)
    } else {
        return None;
    };
    let d = date_part.as_bytes();
    if d[4] != b'-' || d[7] != b'-' {
        return None;
    }
    let year = date_part[0..4].parse::<i64>().ok()?;
    let month = date_part[5..7].parse::<i64>().ok()?;
    let day = date_part[8..10].parse::<i64>().ok()?;
    if !(1970..=2105).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => return None,
    };
    if day > max_day {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if days < 0 {
        return None;
    }
    Some((days as u64) * 86_400 + h * 3_600 + m * 60 + s)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * shifted_month + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn query(args: &[OsString]) -> ExitCode {
    match parse(args) {
        Ok(Request::Help) => {
            println!("{}", help());
            ExitCode::SUCCESS
        }
        Ok(Request::Search(search)) => run(&search),
        Err(error) => {
            eprintln!("{}", error.message());
            ExitCode::from(FAILED)
        }
    }
}

struct Hit {
    path: PathBuf,
    folder: bool,
    size: Option<u64>,
    modified: Option<u32>,
    snippet: Option<String>,
}

fn run(search: &Search) -> ExitCode {
    if search.query.len() > QUERY_LIMIT {
        eprintln!(
            "{}",
            say("Nội dung tìm quá dài.", "The search text is too long.")
        );
        return ExitCode::from(FAILED);
    }
    let settings = Settings::load();
    let resolved_scope = match search.scope.as_deref() {
        Some(raw) => match resolve_dir(raw, "--in") {
            Ok(path) => Some(path),
            Err(error) => {
                eprintln!("{}", describe(&error));
                return ExitCode::from(FAILED);
            }
        },
        None => None,
    };
    let mut resolved_excludes = Vec::with_capacity(search.exclude.len());
    for raw in &search.exclude {
        match resolve_dir(raw, "--exclude") {
            Ok(path) => resolved_excludes.push(path),
            Err(error) => {
                eprintln!("{}", describe(&error));
                return ExitCode::from(FAILED);
            }
        }
    }
    let found = if content::is_content_query(&search.query) {
        if search.exact
            || search.no_nested
            || search.max_depth.is_some()
            || search.min_size.is_some()
            || search.max_size.is_some()
            || search.modified_after.is_some()
            || search.modified_before.is_some()
            || search.sort != SortBy::Name
            || search.reverse
            || search.only == Some(Only::Folders)
        {
            eprintln!(
                "{}",
                say(
                    "Tìm nội dung (in:) chỉ kết hợp được với --in, --exclude, -n, --files và --json.",
                    "Content search (in:) only supports --in, --exclude, -n, --files and --json."
                )
            );
            return ExitCode::from(FAILED);
        }
        documents(
            &search.query,
            resolved_scope.as_deref(),
            &resolved_excludes,
            &settings,
        )
    } else {
        names(
            search,
            resolved_scope.as_deref(),
            &resolved_excludes,
            &settings,
        )
    };
    let hits: Vec<Hit> = match found {
        Ok(hits) => hits
            .into_iter()
            .filter(|hit| {
                search
                    .only
                    .is_none_or(|only| (only == Only::Folders) == hit.folder)
            })
            .take(search.limit)
            .collect(),
        Err(error) => {
            eprintln!("{}", describe(&error));
            return ExitCode::from(FAILED);
        }
    };
    let written = if search.json {
        write_json(&hits)
    } else {
        write_lines(&hits)
    };
    match written {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            eprintln!("{error}");
            ExitCode::from(FAILED)
        }
        _ if hits.is_empty() => ExitCode::from(NOTHING_FOUND),
        _ => ExitCode::SUCCESS,
    }
}

fn resolve_dir(raw: &Path, flag: &str) -> io::Result<PathBuf> {
    let canonical = fs::canonicalize(raw).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{} {flag}: {}",
                say("Không mở được thư mục sau", "Cannot open folder after"),
                raw.display()
            ),
        )
    })?;
    if !canonical.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{} {flag} {}",
                say("Đường dẫn sau", "The path after"),
                say("phải là một thư mục.", "must be a folder.")
            ),
        ));
    }
    let text = canonical.to_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{} {flag} {}",
                say("Đường dẫn sau", "The path after"),
                say("chứa ký tự không hợp lệ.", "is not valid Unicode text.")
            ),
        )
    })?;
    if text.starts_with(r"\\?\UNC\") || (text.starts_with(r"\\") && !text.starts_with(r"\\?\")) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{flag} {}",
                say(
                    "chỉ hỗ trợ thư mục trên ổ đĩa NTFS cục bộ.",
                    "only supports folders on local NTFS drives."
                )
            ),
        ));
    }
    let stripped = text.strip_prefix(r"\\?\").unwrap_or(text);
    let bytes = stripped.as_bytes();
    if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{flag} {}",
                say(
                    "chỉ hỗ trợ thư mục trên ổ đĩa NTFS cục bộ.",
                    "only supports folders on local NTFS drives."
                )
            ),
        ));
    }
    Ok(PathBuf::from(stripped))
}

#[cfg(test)]
fn resolve_scope(raw: &Path) -> io::Result<PathBuf> {
    resolve_dir(raw, "--in")
}

fn names(
    search: &Search,
    scope: Option<&Path>,
    exclude: &[PathBuf],
    settings: &Settings,
) -> io::Result<Vec<Hit>> {
    let kind = match search.only {
        None => EntryKind::Any,
        Some(Only::Files) => EntryKind::Files,
        Some(Only::Folders) => EntryKind::Folders,
    };
    let want_meta = search.json
        || search.sort != SortBy::Name
        || search.min_size.is_some()
        || search.max_size.is_some()
        || search.modified_after.is_some()
        || search.modified_before.is_some();
    let hits: Vec<Hit> = broker::query_cli(&broker::CliQuery {
        query: &search.query,
        limit: search.limit,
        kind,
        scope,
        exclude,
        exact: search.exact,
        no_nested: search.no_nested,
        max_depth: search.max_depth,
        min_size: search.min_size,
        max_size: search.max_size,
        modified_after: search.modified_after,
        modified_before: search.modified_before,
        sort: search.sort,
        reverse: search.reverse,
        want_meta,
    })?
    .into_iter()
    .filter(|hit| scope.is_some() || settings.searches(&hit.path))
    .filter_map(|hit| {
        hit.path.file_name()?;
        Some(Hit {
            path: hit.path,
            folder: hit.folder,
            size: hit.size,
            modified: hit.modified,
            snippet: None,
        })
    })
    .collect();
    Ok(order_hits(search, hits))
}

fn order_hits(search: &Search, items: Vec<Hit>) -> Vec<Hit> {
    match search.sort {
        SortBy::Size => {
            let mut list: Vec<Hit> = items;
            list.sort_by(|a, b| {
                let sa = a.size.unwrap_or(0);
                let sb = b.size.unwrap_or(0);
                let cmp = if search.reverse {
                    sa.cmp(&sb)
                } else {
                    sb.cmp(&sa)
                };
                cmp.then_with(|| a.path.cmp(&b.path))
            });
            dedup_hits(list)
        }
        SortBy::Modified => {
            let mut list: Vec<Hit> = items;
            list.sort_by(|a, b| {
                let ma = a.modified.unwrap_or(0);
                let mb = b.modified.unwrap_or(0);
                let ka = (ma == 0, if search.reverse { ma } else { u32::MAX - ma });
                let kb = (mb == 0, if search.reverse { mb } else { u32::MAX - mb });
                ka.cmp(&kb).then_with(|| a.path.cmp(&b.path))
            });
            dedup_hits(list)
        }
        SortBy::Name => {
            if search.exact {
                let target = fold(search.query.trim());
                let mut exact: Vec<_> = items
                    .into_iter()
                    .filter_map(|hit| {
                        let raw_name = hit.path.file_name()?.to_string_lossy();
                        let name = fold(&raw_name);
                        (name == target).then(|| (path_noise(&hit.path), name, hit))
                    })
                    .collect();
                if search.reverse {
                    exact.sort_by(|a, b| b.2.path.cmp(&a.2.path));
                } else {
                    exact.sort_by(|a, b| (&a.0, &a.2.path).cmp(&(&b.0, &b.2.path)));
                }
                return dedup_hits(exact.into_iter().map(|(_, _, hit)| hit).collect());
            }
            if search.query.trim().is_empty() {
                let mut list: Vec<_> = items
                    .into_iter()
                    .filter_map(|hit| {
                        let raw_name = hit.path.file_name()?.to_string_lossy();
                        let name = fold(&raw_name);
                        Some((path_noise(&hit.path), name, hit))
                    })
                    .collect();
                if search.reverse {
                    list.sort_by(|a, b| {
                        (Reverse(&a.1), &a.2.path).cmp(&(Reverse(&b.1), &b.2.path))
                    });
                } else {
                    list.sort_by(|a, b| (&a.0, &a.1, &a.2.path).cmp(&(&b.0, &b.1, &b.2.path)));
                }
                return dedup_hits(list.into_iter().map(|(_, _, hit)| hit).collect());
            }
            if search.reverse {
                let mut list: Vec<_> = items
                    .into_iter()
                    .filter_map(|hit| {
                        let raw_name = hit.path.file_name()?.to_string_lossy();
                        let name = fold(&raw_name);
                        Some((name, hit))
                    })
                    .collect();
                list.sort_by(|a, b| (Reverse(&a.0), &a.1.path).cmp(&(Reverse(&b.0), &b.1.path)));
                return dedup_hits(list.into_iter().map(|(_, hit)| hit).collect());
            }
            rank_hits(&search.query, items)
        }
    }
}

fn dedup_hits(items: Vec<Hit>) -> Vec<Hit> {
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|hit| seen.insert(hit.path.clone()))
        .collect()
}

fn rank_hits(query: &str, items: Vec<Hit>) -> Vec<Hit> {
    let parsed = Query::parse(query.trim());
    let normalized = parsed.text.trim();
    if normalized.is_empty() && parsed.extensions.is_empty() {
        return Vec::new();
    }
    let tokens: Vec<&[u8]> = normalized
        .split_whitespace()
        .filter(|word| !word.is_empty())
        .map(str::as_bytes)
        .collect();
    let is_single_word = !normalized.is_empty() && !normalized.contains(char::is_whitespace);
    let allow_fuzzy = is_single_word && tokens.len() == 1 && tokens[0].len() >= 2;
    let mut ranked: Vec<_> = items
        .into_iter()
        .filter_map(|hit| {
            let raw_name = hit.path.file_name()?.to_string_lossy();
            let name = fold(&raw_name);
            if !parsed.extensions.is_empty() && !parsed.accepts(name.as_bytes()) {
                return None;
            }
            let noise = path_noise(&hit.path);
            let (quality, fuzzy_rank) = if normalized.is_empty() {
                (1u8, 0i32)
            } else if name == normalized || (!hit.folder && name_stem(&name) == normalized) {
                (0, 0)
            } else if name.starts_with(normalized) {
                (1, 0)
            } else if name.contains(normalized) {
                (2, 0)
            } else if normalized
                .split_whitespace()
                .all(|word| name.contains(word))
            {
                (3, 0)
            } else if allow_fuzzy && let Some(score) = fuzzy::score_tokens(&tokens, name.as_bytes())
            {
                (4, -score)
            } else {
                return None;
            };
            Some((noise, quality, fuzzy_rank, name.len(), name, hit))
        })
        .collect();
    ranked.sort_by(|a, b| {
        (&a.0, &a.1, &a.2, &a.3, &a.4, &a.5.path).cmp(&(&b.0, &b.1, &b.2, &b.3, &b.4, &b.5.path))
    });
    dedup_hits(ranked.into_iter().map(|(_, _, _, _, _, hit)| hit).collect())
}

fn documents(
    query: &str,
    scope: Option<&Path>,
    exclude: &[PathBuf],
    settings: &Settings,
) -> io::Result<Vec<Hit>> {
    let Some(parsed) = content::ContentQuery::parse(query) else {
        return Ok(Vec::new());
    };
    if !parsed.ready() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            say(
                "Gõ ít nhất 2 ký tự sau in:, ví dụ: gonavo q in: báo cáo .docx",
                "Type at least 2 characters after in:, for example: gonavo q in: report .docx",
            ),
        ));
    }
    let exclude_prefixes: Vec<String> = exclude
        .iter()
        .map(|p| {
            let mut s = p
                .to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_ascii_lowercase();
            s.push('\\');
            s
        })
        .collect();
    let is_excluded = |path: &Path| {
        if exclude_prefixes.is_empty() {
            return false;
        }
        let lower = path.to_string_lossy().to_ascii_lowercase();
        exclude_prefixes
            .iter()
            .any(|prefix| lower.starts_with(prefix) || lower == prefix.trim_end_matches('\\'))
    };
    let candidates: Vec<PathBuf> = match scope {
        Some(dir) => content::files_in_excluding(dir, &parsed.extensions, exclude),
        None => match broker::content_candidates(&parsed.extensions) {
            Ok(paths) if !paths.is_empty() => paths,
            _ => content::fallback_user_files(&parsed.extensions),
        }
        .into_iter()
        .filter(|path| settings.searches(path) && !is_excluded(path))
        .collect(),
    };
    Ok(content::matching_files(&candidates, &parsed, || true)
        .into_iter()
        .map(|(path, snippet)| Hit {
            path,
            folder: false,
            size: None,
            modified: None,
            snippet: Some(snippet),
        })
        .collect())
}

fn describe(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => say(
            "Dịch vụ Gonavo chưa chạy. Mở PowerShell bằng quyền quản trị rồi chạy Start-Service Gonavo, hoặc cài lại Gonavo.",
            "The Gonavo service is not running. Run Start-Service Gonavo in an administrator PowerShell, or reinstall Gonavo.",
        )
        .to_owned(),
        io::ErrorKind::TimedOut => {
            say("Dịch vụ Gonavo đang bận. Hãy thử lại.", "The Gonavo service is busy. Try again.").to_owned()
        }
        io::ErrorKind::Unsupported => say(
            "Dịch vụ Gonavo đang chạy là phiên bản cũ và chưa hỗ trợ tùy chọn tìm kiếm này. Hãy cài lại bản Gonavo mới hơn.",
            "The running Gonavo service is an older version and does not support this search option yet. Reinstall the newer Gonavo build.",
        )
        .to_owned(),
        io::ErrorKind::InvalidInput => error.to_string(),
        _ => format!(
            "{} {error}",
            say("Không tìm được qua dịch vụ Gonavo.", "Searching through the Gonavo service failed.")
        ),
    }
}

fn write_lines(hits: &[Hit]) -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for hit in hits {
        writeln!(out, "{}", hit.path.display())?;
    }
    out.flush()
}

fn write_json(hits: &[Hit]) -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    if hits.is_empty() {
        writeln!(out, "[]")?;
        return out.flush();
    }
    writeln!(out, "[")?;
    for (index, hit) in hits.iter().enumerate() {
        let separator = if index + 1 < hits.len() { "," } else { "" };
        writeln!(out, "{}{separator}", entry(hit))?;
    }
    writeln!(out, "]")?;
    out.flush()
}

fn entry(hit: &Hit) -> String {
    let need_fs = (hit.size.is_none() && !hit.folder) || hit.modified.is_none();
    let metadata = if need_fs {
        fs::metadata(&hit.path).ok()
    } else {
        None
    };
    let mut line = String::from("{\"path\":");
    quote(&mut line, hit.path.as_os_str());
    line.push_str(",\"name\":");
    quote(&mut line, hit.path.file_name().unwrap_or_default());
    line.push_str(if hit.folder {
        ",\"type\":\"folder\""
    } else {
        ",\"type\":\"file\""
    });
    line.push_str(",\"size\":");
    let size = hit.size.or_else(|| {
        metadata
            .as_ref()
            .filter(|data| data.is_file())
            .map(|data| data.len())
    });
    match size {
        Some(bytes) => {
            let _ = write!(line, "{bytes}");
        }
        None => line.push_str("null"),
    }
    line.push_str(",\"modified\":");
    let modified = hit
        .modified
        .map(|secs| utc_secs(i64::from(secs)))
        .or_else(|| metadata.and_then(|data| data.modified().ok()).and_then(utc));
    match modified {
        Some(time) => {
            let _ = write!(line, "\"{time}\"");
        }
        None => line.push_str("null"),
    }
    if let Some(snippet) = &hit.snippet {
        line.push_str(",\"snippet\":");
        quote(&mut line, OsStr::new(snippet));
    }
    line.push('}');
    line
}

pub fn quote(out: &mut String, text: &OsStr) {
    out.push('"');
    for unit in text.encode_wide() {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x20..=0x7E => out.push(char::from(unit as u8)),
            _ => {
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out.push('"');
}

pub fn utc(time: SystemTime) -> Option<String> {
    let seconds = i64::try_from(time.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()?;
    Some(utc_secs(seconds))
}

fn utc_secs(seconds: i64) -> String {
    let (year, month, day) = civil(seconds.div_euclid(86_400));
    let clock = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        clock / 3600,
        clock % 3600 / 60,
        clock % 60
    )
}

fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    fn search(list: &[&str]) -> Search {
        match parse(&args(list)) {
            Ok(Request::Search(search)) => search,
            other => panic!("expected a search, got {other:?}"),
        }
    }

    #[test]
    fn joins_words_without_quotes() {
        let parsed = search(&["đồ", "án", ".docx"]);
        assert_eq!(parsed.query, "đồ án .docx");
        assert_eq!(parsed.limit, DEFAULT_LIMIT);
        assert_eq!(parsed.only, None);
        assert!(!parsed.json);
    }

    #[test]
    fn reads_options_anywhere() {
        let parsed = search(&["-n", "3", "report", "--json", "--folders"]);
        assert_eq!(parsed.query, "report");
        assert_eq!(parsed.limit, 3);
        assert_eq!(parsed.only, Some(Only::Folders));
        assert!(parsed.json);
        assert_eq!(search(&["--limit=5", "x"]).limit, 5);
        assert_eq!(search(&["-n7", "x"]).limit, 7);
    }

    #[test]
    fn treats_words_after_double_dash_literally() {
        assert_eq!(search(&["--", "-draft", "--json"]).query, "-draft --json");
        assert_eq!(search(&["-", "x"]).query, "- x");
    }

    #[test]
    fn rejects_bad_arguments() {
        assert_eq!(parse(&args(&[])), Err(ArgError::Empty));
        assert_eq!(parse(&args(&["  "])), Err(ArgError::Empty));
        assert_eq!(parse(&args(&["-n"])), Err(ArgError::MissingLimit));
        assert_eq!(
            parse(&args(&["-n", "0", "x"])),
            Err(ArgError::BadLimit("0".into()))
        );
        assert_eq!(
            parse(&args(&["-note"])),
            Err(ArgError::Unknown("-note".into()))
        );
        assert_eq!(
            parse(&args(&["--files", "--folders", "x"])),
            Err(ArgError::Conflict)
        );
        assert_eq!(parse(&args(&["x", "--help"])), Ok(Request::Help));
    }

    #[test]
    fn quotes_json_as_ascii() {
        let mut out = String::new();
        quote(&mut out, OsStr::new("C:\\a \"b\"\tđồ 😀"));
        assert_eq!(
            out,
            "\"C:\\\\a \\\"b\\\"\\u0009\\u0111\\u1ed3 \\ud83d\\ude00\""
        );
    }

    #[test]
    fn formats_utc_timestamps() {
        assert_eq!(utc(UNIX_EPOCH).as_deref(), Some("1970-01-01T00:00:00Z"));
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(951_782_400)).as_deref(),
            Some("2000-02-29T00:00:00Z")
        );
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(1_796_688_000 + 3661)).as_deref(),
            Some("2026-12-08T01:01:01Z")
        );
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(1_798_761_599)).as_deref(),
            Some("2026-12-31T23:59:59Z")
        );
    }

    #[test]
    fn parses_in_scope_flag_before_after_or_joined() {
        let first = search(&["--in", r"D:\Projects\gonavo", "main.rs"]);
        assert_eq!(first.query, "main.rs");
        assert_eq!(first.scope, Some(PathBuf::from(r"D:\Projects\gonavo")));

        let joined = search(&["main.rs", r"--in=D:\Projects\gonavo"]);
        assert_eq!(joined.query, "main.rs");
        assert_eq!(joined.scope, Some(PathBuf::from(r"D:\Projects\gonavo")));

        assert_eq!(parse(&args(&["--in"])), Err(ArgError::MissingScope));
        assert_eq!(parse(&args(&["--in=", "x"])), Err(ArgError::MissingScope));
    }

    #[test]
    fn rank_hits_keeps_duplicates_above_two_above_twenty_and_noisy_paths() {
        let copies = vec![
            Hit {
                path: PathBuf::from(r"C:\Users\me\.kiro\snapshots\b\operator-contract.md"),
                folder: false,
                size: None,
                modified: None,
                snippet: None,
            },
            Hit {
                path: PathBuf::from(r"D:\AgentConfig\machine\operator-contract.md"),
                folder: false,
                size: None,
                modified: None,
                snippet: None,
            },
            Hit {
                path: PathBuf::from(r"C:\Users\me\.kiro\snapshots\a\operator-contract.md"),
                folder: false,
                size: None,
                modified: None,
                snippet: None,
            },
            Hit {
                path: PathBuf::from(r"D:\AgentConfig\machine\operator-contract.md"),
                folder: false,
                size: None,
                modified: None,
                snippet: None,
            },
        ];
        let ranked = rank_hits("operator-contract.md", copies);
        let paths: Vec<PathBuf> = ranked.into_iter().map(|hit| hit.path).collect();
        assert_eq!(
            paths,
            [
                PathBuf::from(r"D:\AgentConfig\machine\operator-contract.md"),
                PathBuf::from(r"C:\Users\me\.kiro\snapshots\a\operator-contract.md"),
                PathBuf::from(r"C:\Users\me\.kiro\snapshots\b\operator-contract.md"),
            ]
        );

        let many: Vec<Hit> = (0..35)
            .map(|i| Hit {
                path: PathBuf::from(format!(r"D:\videos\clip_{i:02}.mp4")),
                folder: false,
                size: None,
                modified: None,
                snippet: None,
            })
            .collect();
        assert_eq!(rank_hits(".mp4", many).len(), 35);

        let noisy = vec![
            Hit {
                path: PathBuf::from(r"D:\Projects\gonavo\.git\HEAD"),
                folder: false,
                size: None,
                modified: None,
                snippet: None,
            },
            Hit {
                path: PathBuf::from(r"D:\art\head.png"),
                folder: false,
                size: None,
                modified: None,
                snippet: None,
            },
        ];
        let ordered: Vec<PathBuf> = rank_hits("HEAD", noisy)
            .into_iter()
            .map(|hit| hit.path)
            .collect();
        assert_eq!(
            ordered,
            [
                PathBuf::from(r"D:\art\head.png"),
                PathBuf::from(r"D:\Projects\gonavo\.git\HEAD"),
            ]
        );
    }

    #[test]
    fn parses_new_cleanup_flags_sizes_and_dates() {
        let now = 1_796_688_000u64; // 2026-12-08T00:00:00Z
        let parsed = match parse_at(
            &args(&[
                "--in",
                r"D:\",
                "--exclude",
                r"D:\Games\Genshin Impact",
                r"--exclude=D:\Backup",
                "--files",
                "--min-size",
                "1.5GB",
                "--max-size=10GB",
                "--older-than",
                "30d",
                "--newer-than=2026-01-01",
                "--max-depth",
                "2",
                "--sort",
                "size",
                "--reverse",
                "-n",
                "50",
                "--json",
            ]),
            now,
        ) {
            Ok(Request::Search(search)) => search,
            other => panic!("expected search, got {other:?}"),
        };
        assert_eq!(parsed.query, "");
        assert_eq!(parsed.limit, 50);
        assert_eq!(parsed.only, Some(Only::Files));
        assert_eq!(parsed.scope, Some(PathBuf::from(r"D:\")));
        assert_eq!(
            parsed.exclude,
            vec![
                PathBuf::from(r"D:\Games\Genshin Impact"),
                PathBuf::from(r"D:\Backup"),
            ]
        );
        assert_eq!(parsed.max_depth, Some(2));
        assert_eq!(parsed.min_size, Some(1_610_612_736));
        assert_eq!(parsed.max_size, Some(10 * 1024 * 1024 * 1024));
        assert_eq!(parsed.modified_before, Some((now - 30 * 86_400) as u32));
        assert_eq!(parsed.modified_after, Some(1_767_225_600)); // 2026-01-01T00:00:00Z
        assert_eq!(parsed.sort, SortBy::Size);
        assert!(parsed.reverse);
        assert!(parsed.json);

        // Date partition: older-than 2026-01-01 is 2025-12-31T23:59:59Z
        let older_date = match parse_at(&args(&["--older-than", "2026-01-01"]), now) {
            Ok(Request::Search(s)) => s,
            other => panic!("expected search, got {other:?}"),
        };
        assert_eq!(older_date.modified_before, Some(1_767_225_599));

        // Exact + no-nested
        let exact = search(&["--folders", "--exact", "node_modules", "--no-nested"]);
        assert!(exact.exact);
        assert!(exact.no_nested);
        assert_eq!(exact.query, "node_modules");

        // Rejects invalid inputs
        assert_eq!(
            parse_at(&args(&["--exact", "--folders"]), now),
            Err(ArgError::ExactNeedsQuery)
        );
        assert_eq!(
            parse_at(&args(&["--min-size", "20MB", "--max-size", "10MB"]), now),
            Err(ArgError::InvalidSizeRange)
        );
        assert_eq!(
            parse_at(
                &args(&["--newer-than", "2026-06-01", "--older-than", "2026-01-01"]),
                now
            ),
            Err(ArgError::InvalidTimeRange)
        );
        assert_eq!(
            parse_at(&args(&["--max-depth", "0"]), now),
            Err(ArgError::BadMaxDepth("0".into()))
        );
        assert_eq!(
            parse_at(&args(&["--sort", "bogus"]), now),
            Err(ArgError::BadSort("bogus".into()))
        );
        assert!(parse_size("500XB").is_err());
        assert!(parse_size("1.2.3MB").is_err());
        assert_eq!(parse_size("0").unwrap(), 0);
        assert_eq!(parse_size("512B").unwrap(), 512);
        assert_eq!(parse_size("2KB").unwrap(), 2048);
        assert_eq!(parse_size("2.5MB").unwrap(), 2_621_440);
        assert!(parse_time_bound("2026-02-29", now, true).is_err()); // 2026 is not leap year
        assert!(parse_time_bound("2024-02-29", now, false).is_ok()); // 2024 is leap year
    }

    #[test]
    fn order_hits_and_json_preserve_folder_sizes_and_cross_drive_sort() {
        let hits = vec![
            Hit {
                path: PathBuf::from(r"C:\Temp\small.tmp"),
                folder: false,
                size: Some(1_000),
                modified: Some(1_796_688_000),
                snippet: None,
            },
            Hit {
                path: PathBuf::from(r"D:\Projects\gonavo\target"),
                folder: true,
                size: Some(19_756_849_561),
                modified: Some(1_796_600_000),
                snippet: None,
            },
            Hit {
                path: PathBuf::from(r"D:\win11.iso"),
                folder: false,
                size: Some(8_589_934_592),
                modified: Some(1_790_000_000),
                snippet: None,
            },
        ];
        let s = search(&["--sort", "size", "--json"]);
        let ordered = order_hits(&s, hits);
        let paths: Vec<PathBuf> = ordered.iter().map(|h| h.path.clone()).collect();
        assert_eq!(
            paths,
            [
                PathBuf::from(r"D:\Projects\gonavo\target"),
                PathBuf::from(r"D:\win11.iso"),
                PathBuf::from(r"C:\Temp\small.tmp"),
            ]
        );
        let json_folder = entry(&ordered[0]);
        assert!(json_folder.contains("\"type\":\"folder\""));
        assert!(json_folder.contains("\"size\":19756849561"));
        assert!(json_folder.contains("\"modified\":\"2026-12-06T"));
    }

    #[test]
    fn resolve_scope_validates_local_directories() {
        let dir = std::env::temp_dir().join(format!("gonavo-scope-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("note.txt");
        fs::write(&file, "x").unwrap();

        let resolved = resolve_scope(&dir).unwrap();
        assert!(resolved.is_dir());
        assert!(!resolved.to_string_lossy().starts_with(r"\\?\"));
        assert!(resolve_scope(&file).is_err());
        assert!(resolve_scope(&dir.join("missing")).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}

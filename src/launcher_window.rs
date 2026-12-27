use crate::broker;
use crate::calc;
use crate::catalog::{SortBy, fold};
use crate::content;
use crate::dialog::{self, DialogKind, FileDialog};
use crate::dict;
use crate::drag::{self, PendingDrag};
use crate::filters;
use crate::fuzzy;
use crate::glass::{Scene, Shape};
use crate::i18n::{
    Language, format_content_action, format_hotkey_busy_keep, format_hotkey_busy_start,
    format_tray_update, format_update_available, format_update_done_notice, format_update_notice,
    strings,
};
use crate::icons::{self, Image, Request, Source};
use crate::launcher::{self, Candidate, Hotkey, Kind};
use crate::lens::{self, Pane};
use crate::motion::{
    ARRIVE, ARRIVE_MS, BOUNCE, FrameClock, GLIDE, GROW, HOVER, PILL, PINCH, PRESS_SCALE, SCROLL,
    SETTLE, Spring, ease, out_expo, reduced_motion, stretch,
};
use crate::pipe::wide;
use crate::preview;
use crate::settings::{GlassStyle, Settings};
use crate::settings_window;
use crate::symbols::{self, Symbol};
use crate::update::{self, Release};
use crate::usage::{self, Learned, Usage};
use crate::walk;
use crate::web;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{OsString, c_void};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::mem::{ManuallyDrop, size_of};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use unicode_normalization::UnicodeNormalization;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BITMAP_PROPERTIES1, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
    ID2D1Bitmap1, ID2D1Brush, ID2D1DeviceContext, ID2D1GradientStopCollection,
    ID2D1LinearGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_HIT_TEST_METRICS, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory,
    IDWriteFactory, IDWriteFontCollection, IDWriteInlineObject, IDWriteTextFormat,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Variant::{
    VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_BSTR, VariantClear,
};
use windows::Win32::UI::Shell::{
    AO_NONE, ApplicationActivationManager, IApplicationActivationManager, IShellDispatch, Shell,
};
use windows::core::{BOOL, BSTR, Interface, PCWSTR};
use windows_numerics::{Matrix3x2, Vector2};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, GlobalFree};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT, DROPEFFECT_COPY};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::Controls::{
    EM_GETSEL, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETSEL, WM_MOUSELEAVE,
};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::Ime::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{
    DROPFILES, ILCreateFromPathW, ILFree, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP,
    NIIF_LARGE_ICON, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK,
    NOTIFYICONDATAW, SEE_MASK_INVOKEIDLIST, SHELLEXECUTEINFOW, SHOpenFolderAndSelectItems,
    Shell_NotifyIconW, ShellExecuteExW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const EDIT_ID: i32 = 1001;
const ID_HOTKEY: i32 = 1;
const SEARCH_STATUS_TIMER: usize = 2;
const CARET_TIMER: usize = 3;
const CLIPBOARD_TIMER: usize = 5;
const WEB_DEBOUNCE_TIMER: usize = 6;
const IDLE_TRIM_TIMER: usize = 7;
const LIVE_RETRY_TIMER: usize = 8;
const SCENE_RETRY_TIMER: usize = 9;
const MEDIA_TIMER: usize = 10;
const LIVE_INTERVAL: Duration = Duration::from_micros(16_667);
const LIVE_MIN_INTERVAL: Duration = Duration::from_micros(14_500);
const LIVE_RETRIES: u32 = 5;
const WEB_DEBOUNCE_MS: u32 = 140;
const IDLE_TRIM_MS: u32 = 15_000;
const WORK_DONE: u32 = WM_APP + 1;
const ICON_DONE: u32 = WM_APP + 2;
const TRAY_EVENT: u32 = WM_APP + 3;
const SHOW_LAUNCHER: u32 = WM_APP + 5;
const OPEN_SETTINGS: u32 = WM_APP + 6;
const SETTINGS_CHANGED: u32 = WM_APP + 9;
const LIVE_TICK: u32 = WM_APP + 10;
const FRAME_TICK: u32 = WM_APP + 11;
static SETTINGS_AT_START: AtomicBool = AtomicBool::new(false);
static UPDATED_AT_START: AtomicBool = AtomicBool::new(false);
const MENU_OPEN: usize = 1;
const MENU_SETTINGS: usize = 2;
const MENU_EXIT: usize = 3;
const MENU_UPDATE: usize = 4;
const ITEM_OPEN: usize = 10;
const ITEM_REVEAL: usize = 11;
const ITEM_COPY_PATH: usize = 12;
const ITEM_ADMIN: usize = 13;
const ITEM_PIN_QUICK_ACCESS: usize = 14;
const ITEM_PROPERTIES: usize = 15;
const ITEM_COPY: usize = 16;
const CLASS: &str = "GonavoLauncherWindow";
const USE_HOST_BACKDROP: u32 = 17;
const EDIT_OFFSET: i32 = -32_000;
const WIDTH: f32 = 520.0;
const BAR: f32 = 85.0;
const GAP: f32 = 11.0;
const PANEL_TOP: f32 = BAR + GAP;
const LIST_MAX: f32 = 470.0;
const HEIGHT: f32 = BAR + 1.0 + GAP + LIST_MAX;
const SHADOW_PAD: f32 = 24.0;
const WINDOW_WIDTH: f32 = WIDTH + SHADOW_PAD * 2.0;
const WINDOW_HEIGHT: f32 = HEIGHT + SHADOW_PAD * 2.0;
const LIST_PAD_TOP: f32 = 7.5;
const LIST_PAD_BOTTOM: f32 = 6.0;
const ROW: f32 = 63.5;
const PAD: f32 = 12.0;
const PANEL_RADIUS: f32 = 30.0;
const FIELD_X: f32 = 38.0;
const FIELD_SIZE: f32 = 22.0;
const DIALOG_PILL_X: f32 = 24.0;
const DIALOG_PILL_H: f32 = 30.0;
const DIALOG_ICON: f32 = 14.0;
const CARET_HALF: f32 = 16.0;
const ICON: f32 = 36.0;
const CHIP_CENTER: f32 = PANEL_TOP + 33.0;
const CHIP_HALF: f32 = 13.0;
const EDGE_FADE: f32 = 26.0;
const PANEL_FADE: f32 = 0.140;
const MODE_ROW: f32 = 47.0;
const HEAD: f32 = 28.0;
const COLUMNS: usize = 4;
const GRID_PAD: f32 = 18.5;
const CELL_W: f32 = (WIDTH - GRID_PAD * 2.0) / COLUMNS as f32;
const CELL_H: f32 = 102.0;
const APP_ICON: f32 = 64.0;
const RULE_GAP: f32 = 15.0;
const LIGHT_FROST: f32 = 4.0;
const MELT: f32 = 12.0;
const BUD: f32 = 26.0;
const BUD_MELT: f32 = 48.0;
const ARRIVE_ZOOM: f32 = 0.97;
const RECENT_LIMIT: usize = 40;
const EXTRA_CONTENT_LIMIT: usize = 1024;
const EXTRA_IDLE_CHECK: Duration = Duration::from_secs(60);
const EXTRA_IDLE: Duration = Duration::from_secs(600);
const RECENT_TTL: Duration = Duration::from_secs(5);
const APPS_TTL: Duration = Duration::from_secs(60);
const BOOKMARKS_TTL: Duration = Duration::from_secs(60);
const MODE_SHORTCUTS: [(&str, &str); 4] =
    [("Ctrl", "1"), ("Ctrl", "2"), ("Ctrl", "3"), ("Ctrl", "4")];
const MODE_TILES: [(Symbol, u32); 4] = [
    (Symbol::Apps, 0x5E5CE6),
    (Symbol::Folder, 0x0A84FF),
    (Symbol::Bolt, 0xAF52DE),
    (Symbol::Clipboard, 0x30B0C7),
];
const MODE_TILE: f32 = 28.0;
const GEAR_SIZE: f32 = 22.0;
const CHIPS: [Category; 5] = [
    Category::Document,
    Category::Folder,
    Category::Image,
    Category::Media,
    Category::Other,
];
const GROUPS: [(Category, usize); 9] = [
    (Category::Dict, 6),
    (Category::Application, 5),
    (Category::Action, 4),
    (Category::Bookmark, 3),
    (Category::Document, 4),
    (Category::Folder, 4),
    (Category::Image, 14),
    (Category::Media, 4),
    (Category::Other, 4),
];
const FAMILIES: [&str; 4] = [
    "SF Pro",
    "SF Pro Display",
    "Segoe UI Variable Display",
    "Segoe UI",
];

#[derive(Clone, Copy, PartialEq)]
enum Category {
    Application,
    Action,
    Bookmark,
    Document,
    Folder,
    Image,
    Media,
    Other,
    Web,
    Calc,
    Dict,
}

impl Category {
    fn of(item: &Candidate) -> Self {
        match item.kind {
            Kind::Application => Self::Application,
            Kind::Action => Self::Action,
            Kind::Web => Self::Web,
            Kind::Bookmark => Self::Bookmark,
            Kind::Calc => Self::Calc,
            Kind::Dict => Self::Dict,
            Kind::Directory => Self::Folder,
            Kind::File => {
                let extension = Path::new(&item.target)
                    .extension()
                    .map(|extension| extension.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                match extension.as_str() {
                    "pdf" | "doc" | "docx" | "txt" | "rtf" | "odt" | "xls" | "xlsx" | "csv"
                    | "ppt" | "pptx" | "md" | "odp" | "ods" | "epub" => Self::Document,
                    "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "heic" | "tif" | "tiff"
                    | "svg" | "psd" | "ico" | "avif" => Self::Image,
                    "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "mp4" | "mov" | "mkv"
                    | "avi" | "webm" | "wmv" => Self::Media,
                    _ => Self::Other,
                }
            }
        }
    }

    fn chip(self, lang: Language) -> &'static str {
        let text = strings(lang);
        match self {
            Self::Application => text.chip_app,
            Self::Action => text.chip_action,
            Self::Bookmark => text.chip_bookmark,
            Self::Document => text.chip_document,
            Self::Folder => text.chip_folder,
            Self::Image => text.chip_image,
            Self::Media => text.chip_media,
            Self::Other => text.chip_other,
            Self::Web => text.chip_web,
            Self::Calc => text.chip_calc,
            Self::Dict => text.search_dict_toggle,
        }
    }

    fn noun(self, lang: Language) -> &'static str {
        let text = strings(lang);
        match self {
            Self::Application => text.chip_app,
            Self::Document => text.chip_document,
            Self::Folder => text.chip_folder,
            Self::Image => text.chip_image,
            Self::Bookmark => text.chip_bookmark,
            Self::Action | Self::Media | Self::Other | Self::Web | Self::Calc | Self::Dict => "",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Search,
    Apps,
    Files,
    Actions,
}

#[derive(Clone, Copy, PartialEq)]
enum Press {
    Slot(usize),
    Chip(usize),
    Gear,
}

#[derive(Clone, Copy)]
struct Morph {
    left: Spring,
    right: Spring,
    alpha: Spring,
}

#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Mode(usize),
    Head,
    OpenHead,
    Row(usize),
    Cell(usize),
    Rule,
    Note,
}

impl Slot {
    fn selectable(self) -> bool {
        matches!(self, Self::Mode(_) | Self::Row(_) | Self::Cell(_))
    }

    fn highlight(self, area: D2D_RECT_F) -> D2D_RECT_F {
        match self {
            Self::Cell(_) => D2D_RECT_F {
                left: area.left + 6.0,
                top: area.top + 4.0,
                right: area.right - 6.0,
                bottom: area.bottom - 4.0,
            },
            _ => area,
        }
    }

    fn radius(self, area: D2D_RECT_F) -> f32 {
        match self {
            Self::Mode(_) => 14.0,
            Self::Cell(_) => 16.0,
            _ => 22.0f32.min((area.bottom - area.top) / 2.0),
        }
    }
}

struct Work {
    generation: u64,
    query: String,
    start: Instant,
    recent: bool,
}

struct MediaWork {
    generation: u64,
    query: String,
    learned: Vec<String>,
}

enum WebJob {
    Suggest(u64, String, Language),
    Dict(u64, String, dict::DictQuery, Language, bool),
}

enum Update {
    Apps(Vec<Candidate>),
    Bookmarks(Vec<Candidate>),
    Recent(Vec<Candidate>),
    Results(Work, Duration, io::Result<Vec<Candidate>>),
    Media(u64, Vec<Candidate>),
    Network(u8),
    Web(u64, String, Vec<String>),
    Dict(u64, String, Vec<Candidate>),
    ReleaseStatus,
}

enum Icon {
    Loading,
    Raw(Image),
    Ready(ID2D1Bitmap1),
    Missing,
}

#[derive(Clone, Copy, Default)]
struct Optics {
    refract: f32,
    band: f32,
    bar_frost: f32,
    panel_frost: f32,
    magnify: f32,
    split: f32,
    sheen: f32,
    tint: f32,
}

#[derive(Clone, Copy)]
struct Theme {
    glass: bool,
    dark: bool,
    liquid: bool,
    high_contrast: bool,
    glass_tint: f32,
    blur: f32,
    vibrance: f32,
    rim_strength: f32,
    bar_top: D2D1_COLOR_F,
    bar_bottom: D2D1_COLOR_F,
    panel: D2D1_COLOR_F,
    text: D2D1_COLOR_F,
    field_text: D2D1_COLOR_F,
    muted: D2D1_COLOR_F,
    placeholder: D2D1_COLOR_F,
    selection: D2D1_COLOR_F,
    selected_text: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
    chip: D2D1_COLOR_F,
    tile: D2D1_COLOR_F,
    optics: Optics,
}

#[derive(Clone, Default, PartialEq)]
struct Field {
    text: Vec<u16>,
    start: usize,
    end: usize,
    composition: Vec<u16>,
}

#[derive(Clone, Copy, PartialEq)]
enum Presence {
    Hidden,
    Opening(Instant),
    Open,
    Closing(Instant),
}

struct RowLayouts {
    title: IDWriteTextLayout,
    subtitle: Option<IDWriteTextLayout>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dirty {
    Full,
    Caret,
    Gear,
    List { pill_only: bool },
}

struct StepResult {
    moving: bool,
    dirty: Option<Dirty>,
}

struct PaintCache {
    brush: ID2D1SolidColorBrush,
    rim_lit: ID2D1LinearGradientBrush,
    rim_back: ID2D1LinearGradientBrush,
    edge_mask: ID2D1LinearGradientBrush,
    symbols: Rc<RefCell<symbols::Cache>>,
}

impl PaintCache {
    fn new(context: &ID2D1DeviceContext, theme: Theme) -> windows::core::Result<Self> {
        let brush = unsafe { context.CreateSolidColorBrush(&theme.text, None) }?;
        let white = |a| D2D1_COLOR_F {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a,
        };
        let glints = stops(
            context,
            &[(0.0, white(1.0)), (0.45, white(0.28)), (1.0, white(0.0))],
        )?;
        let make_linear = |collection: &ID2D1GradientStopCollection| unsafe {
            context.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2 { X: 0.0, Y: 0.0 },
                    endPoint: Vector2 { X: 1.0, Y: 1.0 },
                },
                None,
                collection,
            )
        };
        let rim_lit = make_linear(&glints)?;
        let rim_back = make_linear(&glints)?;
        let edge_stops = stops(
            context,
            &[
                (0.0, color(0.0, 0.0, 0.0, 0.0)),
                (1.0, color(0.0, 0.0, 0.0, 1.0)),
            ],
        )?;
        let edge_mask = make_linear(&edge_stops)?;
        let symbols = Rc::new(RefCell::new(symbols::Cache::new(context)?));
        Ok(Self {
            brush,
            rim_lit,
            rim_back,
            edge_mask,
            symbols,
        })
    }
}

struct FieldCache {
    text: Vec<u16>,
    composition: Vec<u16>,
    caret: usize,
    layout: IDWriteTextLayout,
    caret_x: f32,
    text_width: f32,
    completion_text: Option<String>,
    completion_layout: Option<IDWriteTextLayout>,
}

struct Fonts {
    factory: IDWriteFactory,
    field: IDWriteTextFormat,
    title: IDWriteTextFormat,
    subtitle: IDWriteTextFormat,
    subtitle_sign: IDWriteInlineObject,
    #[cfg(test)]
    chip: IDWriteTextFormat,
    cell: IDWriteTextFormat,
    head: IDWriteTextFormat,
    initial: IDWriteTextFormat,
    keycap: IDWriteTextFormat,
    arrow: IDWriteTextLayout,
    chip_areas: Vec<D2D_RECT_F>,
    chip_layouts: Vec<IDWriteTextLayout>,
    placeholders: [IDWriteTextLayout; 4],
    dialog_placeholder: IDWriteTextLayout,
    dialog_badges: [(IDWriteTextLayout, f32); 3],
    mode_titles: [IDWriteTextLayout; 4],
    keycaps: HashMap<&'static str, (IDWriteTextLayout, f32)>,
    head_web: IDWriteTextLayout,
    head_recent: IDWriteTextLayout,
    head_open_folders: IDWriteTextLayout,
    family: Vec<u16>,
}

struct Ui {
    hotkey: RefCell<Hotkey>,
    fixed_hotkey: bool,
    registered: Cell<bool>,
    settings: RefCell<Settings>,
    lang: Cell<Language>,
    taskbar_created: u32,
    hwnd: Cell<HWND>,
    edit: Cell<HWND>,
    edit_font: Cell<HFONT>,
    scene: RefCell<Option<Scene>>,
    scene_retries: Cell<u8>,
    fonts: RefCell<Fonts>,
    theme: Cell<Theme>,
    luminance: Cell<f32>,
    cursor: Cell<Option<(f32, f32)>>,
    settings_hover: Cell<bool>,
    gear: Cell<Spring>,
    held: Cell<Option<Press>>,
    pressed: RefCell<Vec<(Press, Spring)>>,
    lens_alpha: Cell<Spring>,
    morph: Cell<Morph>,
    scroll_speed: Cell<f32>,
    dpi: Cell<u32>,
    generation: Cell<u64>,
    latest_generation: Arc<AtomicU64>,
    searching: Cell<bool>,
    message: RefCell<String>,
    chip: Cell<Option<usize>>,
    chip_rects: RefCell<Vec<D2D_RECT_F>>,
    selected: Cell<usize>,
    highlight: Cell<Option<D2D_RECT_F>>,
    highlight_speed: Cell<[f32; 4]>,
    sheet: Cell<Option<Spring>>,
    melt: Cell<Spring>,
    still: Cell<bool>,
    mode: Cell<Mode>,
    slots: RefCell<Vec<(Slot, D2D_RECT_F)>>,
    content: Cell<f32>,
    pointing: Cell<bool>,
    clipboard_wait: Cell<u32>,
    recent: RefCell<Option<(Instant, Vec<Candidate>)>>,
    usage: RefCell<Usage>,
    learned: RefCell<Learned>,
    scroll: Cell<f32>,
    scroll_now: Cell<f32>,
    last_frame: Cell<Instant>,
    animating: Cell<bool>,
    clock: RefCell<Option<FrameClock>>,
    presence: Cell<Presence>,
    panel_in: Cell<Option<Instant>>,
    last_panel_alpha: Cell<f32>,
    field: RefCell<Field>,
    auto_selected: Cell<bool>,
    field_scroll: Cell<f32>,
    caret_on: Cell<bool>,
    menu_open: Cell<bool>,
    mouse: Cell<(i32, i32)>,
    apps: RefCell<Vec<Candidate>>,
    apps_at: Cell<Option<Instant>>,
    apps_refreshing: Cell<bool>,
    bookmarks: RefCell<Vec<Candidate>>,
    bookmarks_at: Cell<Option<Instant>>,
    bookmarks_loading: Cell<bool>,
    actions: RefCell<Vec<Candidate>>,
    found: RefCell<Vec<Candidate>>,
    file_matches: RefCell<Vec<Candidate>>,
    attached_matches: RefCell<Vec<Candidate>>,
    network_ready: Cell<u32>,
    items: RefCell<Vec<Candidate>>,
    items_query: RefCell<String>,
    row_cache: RefCell<HashMap<(usize, i32), RowLayouts>>,
    cell_cache: RefCell<HashMap<usize, IDWriteTextLayout>>,
    head_cache: RefCell<HashMap<String, IDWriteTextLayout>>,
    note_cache: RefCell<Option<(String, IDWriteTextLayout)>>,
    field_cache: RefCell<Option<FieldCache>>,
    last_ime: Cell<Option<(i32, u32)>>,
    paint_cache: RefCell<Option<PaintCache>>,
    slot_icons: RefCell<Vec<Option<String>>>,
    needs_full: Cell<bool>,
    last_pill_rect: Cell<Option<D2D_RECT_F>>,
    last_selected: Cell<Option<usize>>,
    last_pressed_slots: RefCell<Vec<usize>>,
    icons: RefCell<HashMap<String, Icon>>,
    icon_channel: RefCell<Option<(Sender<Request>, Receiver<Image>)>>,
    outgoing: Sender<Work>,
    media_outgoing: Sender<MediaWork>,
    incoming: Receiver<Update>,
    updates: Sender<Update>,
    web_outgoing: Sender<WebJob>,
    web_pending: RefCell<Option<WebJob>>,
    live_running: Arc<AtomicBool>,
    live_pending: Arc<AtomicBool>,
    live_wake: Sender<()>,
    excluded: Cell<bool>,
    live_failures: Cell<u32>,
    web_query: RefCell<String>,
    web_suggestions: RefCell<Vec<String>>,
    web_cache: RefCell<HashMap<String, Vec<String>>>,
    custom_sites: RefCell<Vec<web::CustomSite>>,
    dict_cache: RefCell<HashMap<String, Vec<Candidate>>>,
    dict_loading: Cell<bool>,
    unavailable: Cell<bool>,
    pending_drag: RefCell<Option<PendingDrag>>,
    dragging: Cell<bool>,
    active_dialog: RefCell<Option<FileDialog>>,
    explorer_folders: RefCell<Vec<Candidate>>,
    trace: RefCell<Option<File>>,
}

impl Drop for Ui {
    fn drop(&mut self) {
        let font = self.edit_font.get();
        if !font.is_null() {
            unsafe { DeleteObject(font) };
        }
    }
}

pub fn alert(text: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide("Gonavo").as_ptr(),
            MB_OK | MB_ICONWARNING | MB_SETFOREGROUND,
        )
    };
}

pub fn start(background: bool, settings: bool) -> io::Result<()> {
    let name = wide(r"Local\GonavoLauncher");
    let mutex = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if mutex.is_null() {
        return Err(io::Error::last_os_error());
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if background && !settings {
            return Ok(());
        }
        let class = wide(CLASS);
        let existing = unsafe { FindWindowW(class.as_ptr(), null()) };
        if !existing.is_null() {
            let message = if settings {
                OPEN_SETTINGS
            } else {
                SHOW_LAUNCHER
            };
            unsafe { PostMessageW(existing, message, 0, 0) };
        }
        return Ok(());
    }
    SETTINGS_AT_START.store(settings, Ordering::Relaxed);
    UPDATED_AT_START.store(update::record_launch(), Ordering::Relaxed);
    run(None, !background && !settings)
}

pub fn notify_settings_changed() {
    let class = wide(CLASS);
    let existing = unsafe { FindWindowW(class.as_ptr(), null()) };
    if !existing.is_null() {
        unsafe { PostMessageW(existing, SETTINGS_CHANGED, crate::settings::path_key(), 0) };
    }
}

pub fn run(hotkey: Option<Hotkey>, visible: bool) -> io::Result<()> {
    unsafe { OleInitialize(None).map_err(io::Error::other)? };
    let result = run_window(hotkey, visible);
    unsafe { OleUninitialize() };
    result
}

fn run_window(hotkey: Option<Hotkey>, visible: bool) -> io::Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let settings = Settings::load();
    let lang = settings.resolved_language();
    let fixed_hotkey = hotkey.is_some();
    let hotkey = hotkey
        .or_else(|| Hotkey::parse(&settings.hotkey))
        .or_else(|| Hotkey::parse(crate::settings::DEFAULT_HOTKEY))
        .ok_or_else(|| io::Error::other("Invalid default hotkey"))?;
    let (outgoing, work) = mpsc::channel();
    let (media_outgoing, media_work) = mpsc::channel();
    let (updates, incoming) = mpsc::channel();
    let (web_outgoing, web_work) = mpsc::channel::<WebJob>();
    let (live_wake, live_woken) = mpsc::channel::<()>();
    let live_running = Arc::new(AtomicBool::new(false));
    let live_pending = Arc::new(AtomicBool::new(false));
    let trace = std::env::var_os("GONAVO_UI_TIMING_FILE")
        .map(|path| OpenOptions::new().append(true).create(true).open(path))
        .transpose()?;
    let initial_theme = theme(
        settings.glass_style,
        settings.resolved_dark(crate::menu::system_dark()),
        settings.glass_tint,
    );
    let latest_generation = Arc::new(AtomicU64::new(0));
    let worker_generation = latest_generation.clone();
    let ui = Box::new(Ui {
        hotkey: RefCell::new(hotkey),
        fixed_hotkey,
        registered: Cell::new(false),
        settings: RefCell::new(settings),
        lang: Cell::new(lang),
        taskbar_created: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
        hwnd: Cell::new(null_mut()),
        edit: Cell::new(null_mut()),
        edit_font: Cell::new(null_mut()),
        scene: RefCell::new(None),
        scene_retries: Cell::new(0),
        fonts: RefCell::new(Fonts::new(lang).map_err(io::Error::other)?),
        theme: Cell::new(initial_theme),
        luminance: Cell::new(0.35),
        cursor: Cell::new(None),
        settings_hover: Cell::new(false),
        gear: Cell::new(Spring::at(0.0)),
        held: Cell::new(None),
        pressed: RefCell::new(Vec::new()),
        lens_alpha: Cell::new(Spring::at(0.0)),
        morph: Cell::new(Morph {
            left: Spring::at(0.0),
            right: Spring::at(0.0),
            alpha: Spring::at(0.0),
        }),
        scroll_speed: Cell::new(0.0),
        dpi: Cell::new(96),
        generation: Cell::new(0),
        latest_generation,
        searching: Cell::new(false),
        message: RefCell::new(String::new()),
        chip: Cell::new(None),
        chip_rects: RefCell::new(Vec::new()),
        selected: Cell::new(0),
        highlight: Cell::new(None),
        highlight_speed: Cell::new([0.0; 4]),
        sheet: Cell::new(None),
        melt: Cell::new(Spring::at(MELT)),
        still: Cell::new(reduced_motion()),
        mode: Cell::new(Mode::Search),
        slots: RefCell::new(Vec::new()),
        content: Cell::new(0.0),
        pointing: Cell::new(false),
        clipboard_wait: Cell::new(0),
        recent: RefCell::new(None),
        usage: RefCell::new(Usage::load()),
        learned: RefCell::new(Learned::load()),
        scroll: Cell::new(0.0),
        scroll_now: Cell::new(0.0),
        last_frame: Cell::new(Instant::now()),
        animating: Cell::new(false),
        clock: RefCell::new(None),
        presence: Cell::new(Presence::Hidden),
        panel_in: Cell::new(None),
        last_panel_alpha: Cell::new(0.0),
        field: RefCell::new(Field::default()),
        auto_selected: Cell::new(false),
        field_scroll: Cell::new(0.0),
        caret_on: Cell::new(true),
        menu_open: Cell::new(false),
        mouse: Cell::new((i32::MIN, i32::MIN)),
        apps: RefCell::new(Vec::new()),
        apps_at: Cell::new(None),
        apps_refreshing: Cell::new(false),
        bookmarks: RefCell::new(Vec::new()),
        bookmarks_at: Cell::new(None),
        bookmarks_loading: Cell::new(false),
        actions: RefCell::new(crate::actions::candidates(lang)),
        found: RefCell::new(Vec::new()),
        file_matches: RefCell::new(Vec::new()),
        attached_matches: RefCell::new(Vec::new()),
        network_ready: Cell::new(0),
        items: RefCell::new(Vec::new()),
        items_query: RefCell::new(String::new()),
        row_cache: RefCell::new(HashMap::new()),
        cell_cache: RefCell::new(HashMap::new()),
        head_cache: RefCell::new(HashMap::new()),
        note_cache: RefCell::new(None),
        field_cache: RefCell::new(None),
        last_ime: Cell::new(None),
        paint_cache: RefCell::new(None),
        slot_icons: RefCell::new(Vec::new()),
        needs_full: Cell::new(true),
        last_pill_rect: Cell::new(None),
        last_selected: Cell::new(None),
        last_pressed_slots: RefCell::new(Vec::new()),
        icons: RefCell::new(HashMap::new()),
        icon_channel: RefCell::new(None),
        outgoing,
        media_outgoing,
        incoming,
        updates: updates.clone(),
        web_outgoing,
        web_pending: RefCell::new(None),
        live_running: live_running.clone(),
        live_pending: live_pending.clone(),
        live_wake,
        excluded: Cell::new(false),
        live_failures: Cell::new(0),
        web_query: RefCell::new(String::new()),
        web_suggestions: RefCell::new(Vec::new()),
        web_cache: RefCell::new(HashMap::new()),
        custom_sites: RefCell::new(web::load_custom_sites()),
        dict_cache: RefCell::new(HashMap::new()),
        dict_loading: Cell::new(false),
        unavailable: Cell::new(false),
        pending_drag: RefCell::new(None),
        dragging: Cell::new(false),
        active_dialog: RefCell::new(None),
        explorer_folders: RefCell::new(Vec::new()),
        trace: RefCell::new(trace),
    });
    let class = wide(CLASS);
    let instance = unsafe { GetModuleHandleW(null()) };
    let registration = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    if unsafe { RegisterClassW(&registration) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            class.as_ptr(),
            wide("Gonavo").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            WINDOW_WIDTH as i32,
            WINDOW_HEIGHT as i32,
            null_mut(),
            null_mut(),
            instance,
            (&*ui as *const Ui).cast::<c_void>(),
        )
    };
    if hwnd.is_null() {
        return Err(io::Error::last_os_error());
    }
    let registered = ui.register_hotkey();
    ui.maybe_refresh_apps();
    let enable: BOOL = true.into();
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            USE_HOST_BACKDROP,
            (&enable as *const BOOL).cast(),
            size_of::<BOOL>() as u32,
        )
    };
    ui.add_tray();
    let handle = hwnd as usize;
    thread::spawn(move || {
        while live_woken.recv().is_ok() {
            let mut last = Instant::now()
                .checked_sub(LIVE_MIN_INTERVAL)
                .unwrap_or_else(Instant::now);
            while live_running.load(Ordering::Acquire) {
                if unsafe { DwmFlush() } < 0 {
                    thread::sleep(LIVE_INTERVAL);
                } else if last.elapsed() < LIVE_MIN_INTERVAL {
                    continue;
                }
                last = Instant::now();
                if !live_running.load(Ordering::Acquire) {
                    break;
                }
                if !live_pending.swap(true, Ordering::AcqRel) {
                    unsafe { PostMessageW(handle as HWND, LIVE_TICK, 0, 0) };
                }
            }
        }
    });
    let media_updates = updates.clone();
    let media_generation = worker_generation.clone();
    thread::spawn(move || media_worker(media_work, media_updates, media_generation, handle));
    let web_updates = updates.clone();
    thread::spawn(move || {
        while let Ok(job) = web_work.recv() {
            let job = web_work.try_iter().last().unwrap_or(job);
            let update = match job {
                WebJob::Suggest(generation, query, lang) => {
                    Update::Web(generation, query.clone(), web::suggest(&query, lang))
                }
                WebJob::Dict(generation, raw_query, dq, lang, online) => {
                    Update::Dict(generation, raw_query, dict::lookup(&dq, lang, online))
                }
            };
            if web_updates.send(update).is_err() {
                return;
            }
            unsafe { PostMessageW(handle as HWND, WORK_DONE, 0, 0) };
        }
    });
    if ui.trace.borrow().is_none() {
        let update_sender = updates.clone();
        thread::spawn(move || {
            update::watch(|| {
                let sent = update_sender.send(Update::ReleaseStatus).is_ok();
                if sent {
                    unsafe { PostMessageW(handle as HWND, WORK_DONE, 0, 0) };
                }
                sent
            })
        });
        ui.sync_update();
    }
    thread::spawn(move || {
        let mut local_index: Option<broker::LocalIndex> = None;
        let network_updates = updates.clone();
        let mut extra = walk::ExtraDrives::new(move |letter| {
            if network_updates.send(Update::Network(letter)).is_ok() {
                unsafe { PostMessageW(handle as HWND, WORK_DONE, 0, 0) };
            }
        });
        loop {
            let job = match work.recv_timeout(EXTRA_IDLE_CHECK) {
                Ok(job) => job,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if extra.trim_idle(EXTRA_IDLE) > 0 {
                        broker::compact_heap();
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            let job = work.try_iter().last().unwrap_or(job);
            if job.recent {
                if updates
                    .send(Update::Recent(launcher::recent(RECENT_LIMIT)))
                    .is_err()
                {
                    return;
                }
                unsafe { PostMessageW(handle as HWND, WORK_DONE, 0, 0) };
                continue;
            }
            let start = Instant::now();
            let response = if let Some(content_query) = content::ContentQuery::parse(&job.query) {
                if !content_query.ready() {
                    Ok(Vec::new())
                } else {
                    let active = || worker_generation.load(Ordering::Relaxed) == job.generation;
                    let candidates =
                        content_files(&content_query, &mut local_index, &mut extra, active);
                    Ok(content::search_paths(
                        &candidates,
                        &content_query,
                        &worker_generation,
                        job.generation,
                    ))
                }
            } else {
                let raw = match query_files(
                    &job,
                    &worker_generation,
                    |query| file_request(query, broker::query_launcher_with),
                    crate::service::running,
                ) {
                    _ if worker_generation.load(Ordering::Relaxed) != job.generation => continue,
                    Ok(items) => Ok(items),
                    Err(error) if crate::pipe::process_elevated().unwrap_or(false) => {
                        let index = local_index.get_or_insert_with(broker::LocalIndex::new);
                        if filters::has_filter(&job.query) {
                            file_request(&job.query, |req| index.query_with(req))
                        } else {
                            index.query_typed(&job.query)
                        }
                        .or(Err(error))
                    }
                    Err(error) => Err(error),
                };
                let network = file_request(&job.query, |req| Ok(extra.search(req)));
                let raw = with_extra(raw, network.unwrap_or_default());
                raw.map(|items| {
                    items
                        .into_iter()
                        .filter_map(|(path, directory)| launcher::from_path_kind(path, directory))
                        .collect()
                })
            };
            if updates
                .send(Update::Results(job, start.elapsed(), response))
                .is_err()
            {
                return;
            }
            unsafe { PostMessageW(handle as HWND, WORK_DONE, 0, 0) };
        }
    });
    let open_settings = SETTINGS_AT_START.swap(false, Ordering::Relaxed);
    let updated = UPDATED_AT_START.swap(false, Ordering::Relaxed);
    if !registered {
        alert(&format_hotkey_busy_start(
            ui.lang.get(),
            &ui.hotkey.borrow().label,
        ));
        settings_window::open(hwnd);
    } else if updated && (visible || open_settings) {
        settings_window::open_updates(hwnd);
    } else if open_settings {
        settings_window::open(hwnd);
    } else if visible {
        ui.show(false);
    } else {
        if updated {
            ui.notify_updated();
        }
        unsafe { SetTimer(hwnd, IDLE_TRIM_TIMER, IDLE_TRIM_MS, None) };
    }
    let mut message = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } {
            -1 => {
                unsafe { DestroyWindow(hwnd) };
                return Err(io::Error::last_os_error());
            }
            0 => return Ok(()),
            _ => {}
        }
        let dialog = settings_window::current();
        if !dialog.is_null() && unsafe { IsDialogMessageW(dialog, &message) } != 0 {
            continue;
        }
        if ui.handle_key(&message) {
            continue;
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        if message.hwnd == ui.edit.get() {
            ui.sync_field();
        }
    }
}

fn media_worker(
    work: Receiver<MediaWork>,
    updates: Sender<Update>,
    latest: Arc<AtomicU64>,
    hwnd: usize,
) {
    crate::pool::isolate_worker();
    let mut local = None;
    let mut pending = None;
    let mut displayed = None;
    while let Some(job) = pending.take().or_else(|| work.recv().ok()) {
        let MediaWork {
            generation,
            query,
            learned,
        } = work.try_iter().last().unwrap_or(job);
        let mut previous = None;
        let started = Instant::now();
        while latest.load(Ordering::Relaxed) == generation {
            let mut retry = false;
            let revision = match broker::media_revision() {
                Ok(value) => {
                    local = None;
                    value
                }
                Err(_)
                    if crate::pipe::process_elevated().unwrap_or(false)
                        && crate::service::running() != Some(true) =>
                {
                    if local.is_none() {
                        local = crate::media::Media::start(crate::media::internal_mask()).ok();
                    }
                    let Some(registry) = &local else {
                        break;
                    };
                    registry.revision()
                }
                Err(error) => {
                    retry = started.elapsed() < Duration::from_secs(90)
                        && matches!(
                            error.kind(),
                            io::ErrorKind::NotFound | io::ErrorKind::TimedOut
                        )
                        && crate::service::running() == Some(true);
                    0
                }
            };
            if previous != Some(revision) {
                let paths = if revision == 0 {
                    Ok(Vec::new())
                } else {
                    file_request(&query, |req| broker::attached_files(req, local.as_ref()))
                };
                if let Ok(paths) = paths {
                    if latest.load(Ordering::Relaxed) != generation {
                        break;
                    }
                    let mut files: Vec<_> = paths
                        .into_iter()
                        .filter_map(|(path, folder)| launcher::from_path_kind(path, folder))
                        .collect();
                    for target in &learned {
                        if latest.load(Ordering::Relaxed) != generation {
                            break;
                        }
                        let path = Path::new(target);
                        if !files.iter().any(|file| file.target == target.as_str())
                            && let Ok(meta) = std::fs::metadata(path)
                            && let Some(item) =
                                launcher::from_path_kind(path.to_owned(), meta.is_dir())
                        {
                            files.push(item);
                        }
                    }
                    if !files.is_empty() || displayed == Some(generation) {
                        displayed = (!files.is_empty()).then_some(generation);
                        if updates.send(Update::Media(generation, files)).is_err() {
                            return;
                        }
                        unsafe { PostMessageW(hwnd as HWND, WORK_DONE, 0, 0) };
                    }
                    previous = Some(revision);
                }
            }
            if revision == 0 && !retry {
                break;
            }
            match work.recv_timeout(Duration::from_millis(900)) {
                Ok(next) => {
                    pending = Some(next);
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
        }
    }
}

fn can_retry_file_query(error: &io::Error, elapsed: Duration) -> bool {
    if error.kind() == io::ErrorKind::NotFound {
        return elapsed < Duration::from_secs(2);
    }
    elapsed < Duration::from_secs(90)
        && (error.kind() == io::ErrorKind::TimedOut
            || error.raw_os_error()
                == Some(windows_sys::Win32::Foundation::ERROR_SEM_TIMEOUT as i32))
}

fn query_files<T>(
    job: &Work,
    latest: &AtomicU64,
    mut query: impl FnMut(&str) -> io::Result<T>,
    running: impl Fn() -> Option<bool>,
) -> io::Result<T> {
    while latest.load(Ordering::Relaxed) == job.generation {
        let attempt = Instant::now();
        let error = match query(&job.query) {
            Ok(items) => return Ok(items),
            Err(error) => error,
        };
        if !can_retry_file_query(&error, job.start.elapsed())
            || latest.load(Ordering::Relaxed) != job.generation
            || running() != Some(true)
        {
            return Err(error);
        }
        if let Some(delay) = Duration::from_millis(50).checked_sub(attempt.elapsed()) {
            thread::sleep(delay);
        }
    }
    Err(io::ErrorKind::Interrupted.into())
}

fn word_start(text: &[u16], caret: usize) -> usize {
    let chars: Vec<(usize, char)> =
        char::decode_utf16(text[..caret.min(text.len())].iter().copied())
            .scan(0, |offset, unit| {
                let unit = unit.unwrap_or(char::REPLACEMENT_CHARACTER);
                let at = *offset;
                *offset += unit.len_utf16();
                Some((at, unit))
            })
            .collect();
    let mut index = chars.len();
    while index > 0 && chars[index - 1].1.is_whitespace() {
        index -= 1;
    }
    let word = index > 0 && chars[index - 1].1.is_alphanumeric();
    while index > 0 {
        let letter = chars[index - 1].1;
        if letter.is_whitespace() || letter.is_alphanumeric() != word {
            break;
        }
        index -= 1;
    }
    chars
        .get(index)
        .map_or(caret.min(text.len()), |(at, _)| *at)
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        let create = unsafe { &*(l as *const CREATESTRUCTW) };
        let ui = unsafe { &*create.lpCreateParams.cast::<Ui>() };
        ui.hwnd.set(hwnd);
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize) };
        return unsafe { DefWindowProcW(hwnd, message, w, l) };
    }
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Ui;
    let Some(ui) = (unsafe { pointer.as_ref() }) else {
        return unsafe { DefWindowProcW(hwnd, message, w, l) };
    };
    match message {
        WM_CREATE => return if ui.create_edit() { 0 } else { -1 },
        WM_DPICHANGED => {
            if ui.dragging.get() {
                return 0;
            }
            let bounds = unsafe { &*(l as *const RECT) };
            unsafe {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    bounds.left,
                    bounds.top,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
            ui.fit();
        }
        WM_PAINT => {
            unsafe { ValidateRect(hwnd, null()) };
            ui.render();
        }
        WM_ERASEBKGND => return 1,
        WM_COMMAND => {
            let code = (w >> 16) as u32 & 0xffff;
            if w as u16 as i32 == EDIT_ID && code == EN_CHANGE {
                ui.changed();
            }
        }
        WM_ACTIVATE => {
            if w & 0xffff == WA_INACTIVE as usize
                && !ui.menu_open.get()
                && !ui.dragging.get()
                && ui.trace.borrow().is_none()
            {
                ui.hide();
            }
        }
        WM_MOUSEMOVE => ui.hover(point(l)),
        WM_MOUSELEAVE => preview::hide(),
        WM_SETCURSOR => {
            if (l & 0xffff) as u32 == HTCLIENT {
                let cursor = if ui.settings_hover.get() {
                    IDC_HAND
                } else {
                    IDC_ARROW
                };
                unsafe { SetCursor(LoadCursorW(null_mut(), cursor)) };
                return 1;
            }
            return unsafe { DefWindowProcW(hwnd, message, w, l) };
        }
        WM_LBUTTONDOWN => ui.click(point(l)),
        WM_LBUTTONUP => ui.release(point(l)),
        WM_CAPTURECHANGED => {
            if capture_lost(hwnd, l) {
                ui.cancel_pending_drag();
                ui.drop_press();
            }
        }
        WM_CANCELMODE => {
            ui.cancel_pending_drag();
            ui.drop_press();
        }
        WM_RBUTTONDOWN => {
            ui.cancel_pending_drag();
            ui.right_press(point(l));
        }
        WM_RBUTTONUP => ui.right_click(point(l)),
        WM_MOUSEWHEEL => {
            ui.cancel_pending_drag();
            ui.wheel((w >> 16) as u16 as i16);
        }
        WM_HOTKEY if w == ID_HOTKEY as usize => {
            if ui.dragging.get() {
                return 0;
            }
            if matches!(ui.presence.get(), Presence::Open | Presence::Opening(_)) {
                let dlg = ui.current_dialog();
                ui.hide();
                if let Some(dlg) = dlg {
                    dialog::focus_dialog(&dlg);
                }
            } else {
                ui.show(true);
            }
        }
        WORK_DONE => ui.receive(),
        LIVE_TICK => {
            ui.live_pending.store(false, Ordering::Release);
            let open = matches!(ui.presence.get(), Presence::Open | Presence::Opening(_));
            if open && !ui.dragging.get() {
                ui.poll_live();
            } else {
                ui.stop_live();
            }
        }
        FRAME_TICK => {
            if let Some(clock) = ui.clock.borrow().as_ref() {
                clock.ack();
            }
            let step = ui.step();
            if !step.moving {
                ui.stop_animation();
            }
            if let Some(dirty) = step.dirty {
                ui.render_region(dirty);
            } else if step.moving || ui.presence.get() != Presence::Hidden {
                ui.update_presence();
            }
        }
        ICON_DONE => ui.receive_icons(),
        SHOW_LAUNCHER => {
            if !ui.dragging.get() {
                ui.show(true);
            }
        }
        OPEN_SETTINGS => ui.open_settings(false),
        settings_window::APPLY => ui.apply_settings(),
        SETTINGS_CHANGED if w == crate::settings::path_key() => ui.apply_settings(),
        settings_window::UPDATE_CHANGED => ui.sync_update(),
        TRAY_EVENT => match (l & 0xffff) as u32 {
            WM_LBUTTONUP => {
                if !ui.dragging.get() {
                    ui.show(true);
                }
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => ui.tray_menu(),
            NIN_BALLOONUSERCLICK => ui.open_settings(true),
            _ => {}
        },
        _ if message == ui.taskbar_created && message != 0 => ui.add_tray(),
        WM_DEVICECHANGE => {
            unsafe { SetTimer(hwnd, MEDIA_TIMER, 1100, None) };
        }
        WM_TIMER => match w {
            MEDIA_TIMER => {
                unsafe { KillTimer(hwnd, MEDIA_TIMER) };
                if !matches!(ui.presence.get(), Presence::Hidden | Presence::Closing(_)) {
                    ui.search_media(ui.generation.get(), ui.query().trim());
                }
            }
            SEARCH_STATUS_TIMER => {
                unsafe { KillTimer(hwnd, SEARCH_STATUS_TIMER) };
                if ui.searching.get() && !ui.refresh_local_results() && !ui.panel_visible() {
                    ui.message
                        .replace(strings(ui.lang.get()).searching.to_owned());
                    ui.panel_opened();
                    ui.invalidate();
                }
            }
            SCENE_RETRY_TIMER => {
                unsafe { KillTimer(hwnd, SCENE_RETRY_TIMER) };
                ui.show(true);
            }
            CARET_TIMER => {
                ui.caret_on.set(!ui.caret_on.get());
                if ui.caret_visible_now() {
                    if ui.needs_full.get() {
                        ui.invalidate();
                    } else if matches!(ui.presence.get(), Presence::Open | Presence::Opening(_)) {
                        ui.render_region(Dirty::Caret);
                    }
                }
            }
            CLIPBOARD_TIMER => {
                let held = [
                    VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, 0x31, 0x32, 0x33, 0x34,
                ]
                .iter()
                .any(|&key| unsafe { GetAsyncKeyState(key as i32) } < 0);
                let waited = ui.clipboard_wait.get() + 1;
                ui.clipboard_wait.set(waited);
                let ready = !held && waited >= 4 && unsafe { GetForegroundWindow() } != hwnd;
                if ready || waited > 100 {
                    unsafe { KillTimer(hwnd, CLIPBOARD_TIMER) };
                    if ready {
                        clipboard_history();
                    }
                }
            }
            WEB_DEBOUNCE_TIMER => {
                unsafe { KillTimer(hwnd, WEB_DEBOUNCE_TIMER) };
                if let Some(job) = ui.web_pending.borrow_mut().take() {
                    let _ = ui.web_outgoing.send(job);
                }
            }
            IDLE_TRIM_TIMER => {
                unsafe { KillTimer(hwnd, IDLE_TRIM_TIMER) };
                ui.trim_idle_memory();
            }
            LIVE_RETRY_TIMER => {
                unsafe { KillTimer(hwnd, LIVE_RETRY_TIMER) };
                if !ui.start_live() {
                    ui.retry_live();
                }
            }
            _ => {}
        },
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            let next_theme = {
                let settings = ui.settings.borrow();
                theme(
                    settings.glass_style,
                    settings.resolved_dark(crate::menu::system_dark()),
                    settings.glass_tint,
                )
            };
            ui.theme.set(next_theme);
            ui.still.set(reduced_motion());
            if !uses_lens(next_theme) {
                ui.forget_backdrop();
            }
            ui.invalidate();
        }
        WM_DESTROY => unsafe {
            ui.clock.borrow_mut().take();
            ui.forget_backdrop();
            ui.paint_cache.borrow_mut().take();
            ui.icons.borrow_mut().clear();
            crate::glass::release_shared();
            UnregisterHotKey(hwnd, ID_HOTKEY);
            ui.remove_tray();
            PostQuitMessage(0);
        },
        WM_NCDESTROY => unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            return DefWindowProcW(hwnd, message, w, l);
        },
        _ => return unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
    0
}

impl Fonts {
    fn new(lang: Language) -> windows::core::Result<Self> {
        let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }?;
        let mut collection: Option<IDWriteFontCollection> = None;
        unsafe { factory.GetSystemFontCollection(&mut collection, false) }?;
        let family = FAMILIES
            .iter()
            .find(|name| {
                let name = wide(name);
                let (mut index, mut exists) = (0, BOOL::default());
                collection.as_ref().is_some_and(|collection| {
                    unsafe {
                        collection.FindFamilyName(PCWSTR(name.as_ptr()), &mut index, &mut exists)
                    }
                    .is_ok()
                        && exists.as_bool()
                })
            })
            .map_or_else(|| wide("Segoe UI"), |name| wide(name));
        let locale = wide(lang.locale());
        let make = |size, trim: bool| -> windows::core::Result<IDWriteTextFormat> {
            let format = unsafe {
                factory.CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT_REGULAR,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale.as_ptr()),
                )
            }?;
            unsafe {
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                if trim {
                    let sign = factory.CreateEllipsisTrimmingSign(&format)?;
                    format.SetTrimming(
                        &DWRITE_TRIMMING {
                            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                            ..Default::default()
                        },
                        &sign,
                    )?;
                }
            }
            Ok(format)
        };
        let chip = make(15.0, false)?;
        unsafe { chip.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER) }?;
        let cell = make(13.0, true)?;
        unsafe { cell.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER) }?;
        let head = make(12.0, false)?;
        let initial = make(ICON * 30.0 / 64.0, false)?;
        unsafe { initial.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER) }?;
        let keycap = unsafe {
            factory.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                PCWSTR(locale.as_ptr()),
            )
        }?;
        unsafe {
            keycap.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            keycap.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            keycap.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        }
        let field = make(FIELD_SIZE, false)?;
        let title = make(17.0, true)?;
        let subtitle = make(15.0, true)?;
        let subtitle_sign = unsafe { factory.CreateEllipsisTrimmingSign(&subtitle) }?;
        let arrow = unsafe { factory.CreateTextLayout(&utf16("\u{2197}"), &title, 24.0, ROW) }?;
        unsafe { arrow.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING) }?;
        let text = strings(lang);
        let chip_areas = compute_chip_rects(&factory, &chip, lang)?;
        let mut chip_layouts = Vec::with_capacity(chip_areas.len());
        for (category, area) in CHIPS.iter().zip(&chip_areas) {
            let label = utf16(category.chip(lang));
            let layout = unsafe {
                factory.CreateTextLayout(&label, &chip, area.right - area.left, CHIP_HALF * 2.0)
            }?;
            chip_layouts.push(layout);
        }
        let field_width = WIDTH - FIELD_X * 2.0 - 36.0;
        let placeholder_texts = [
            text.placeholder,
            text.mode_apps,
            text.mode_files,
            text.mode_actions,
        ];
        let placeholders = [
            unsafe {
                factory.CreateTextLayout(&utf16(placeholder_texts[0]), &field, field_width, BAR)
            }?,
            unsafe {
                factory.CreateTextLayout(&utf16(placeholder_texts[1]), &field, field_width, BAR)
            }?,
            unsafe {
                factory.CreateTextLayout(&utf16(placeholder_texts[2]), &field, field_width, BAR)
            }?,
            unsafe {
                factory.CreateTextLayout(&utf16(placeholder_texts[3]), &field, field_width, BAR)
            }?,
        ];
        let mode_width = WIDTH - PAD * 2.0 - 110.0 - 58.0;
        let mode_names = [
            text.mode_apps,
            text.mode_files,
            text.mode_actions,
            text.mode_clipboard,
        ];
        let mode_titles = [
            unsafe {
                factory.CreateTextLayout(&utf16(mode_names[0]), &title, mode_width, MODE_ROW)
            }?,
            unsafe {
                factory.CreateTextLayout(&utf16(mode_names[1]), &title, mode_width, MODE_ROW)
            }?,
            unsafe {
                factory.CreateTextLayout(&utf16(mode_names[2]), &title, mode_width, MODE_ROW)
            }?,
            unsafe {
                factory.CreateTextLayout(&utf16(mode_names[3]), &title, mode_width, MODE_ROW)
            }?,
        ];
        let mut keycaps = HashMap::new();
        for label in ["Ctrl", "1", "2", "3", "4", "\u{21B5}"] {
            let units = utf16(label);
            let measure = unsafe { factory.CreateTextLayout(&units, &keycap, 120.0, 20.0) }?;
            let content_w = text_width(&measure)?.max(10.0);
            let width = (content_w + 11.0).max(21.0);
            let centered = unsafe { factory.CreateTextLayout(&units, &keycap, width, 20.0) }?;
            keycaps.insert(label, (centered, width));
        }
        let dialog_badge_format = unsafe {
            factory.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                13.5,
                PCWSTR(locale.as_ptr()),
            )
        }?;
        unsafe {
            dialog_badge_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            dialog_badge_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        }
        let make_badge = |label: &str| -> windows::core::Result<(IDWriteTextLayout, f32)> {
            let units = utf16(label);
            let measure = unsafe {
                factory.CreateTextLayout(&units, &dialog_badge_format, 240.0, DIALOG_PILL_H)
            }?;
            let tw = text_width(&measure)?;
            let layout = unsafe {
                factory.CreateTextLayout(&units, &dialog_badge_format, tw + 4.0, DIALOG_PILL_H)
            }?;
            Ok((layout, 10.0 + DIALOG_ICON + 6.0 + tw + 11.0))
        };
        let dialog_badges = [
            make_badge(text.dialog_open)?,
            make_badge(text.dialog_save)?,
            make_badge(text.dialog_folder)?,
        ];
        let dialog_placeholder = unsafe {
            factory.CreateTextLayout(&utf16(text.dialog_placeholder), &field, field_width, BAR)
        }?;
        let head_width = WIDTH - PAD * 2.0 - 20.0;
        let head_web = unsafe {
            factory.CreateTextLayout(&utf16(text.head_web), &head, head_width, HEAD - 8.0)
        }?;
        let head_recent = unsafe {
            factory.CreateTextLayout(&utf16(text.head_recent), &head, head_width, HEAD - 8.0)
        }?;
        let head_open_folders = unsafe {
            factory.CreateTextLayout(
                &utf16(text.head_open_folders),
                &head,
                head_width,
                HEAD - 8.0,
            )
        }?;
        Ok(Self {
            field,
            title,
            subtitle,
            subtitle_sign,
            #[cfg(test)]
            chip,
            cell,
            head,
            initial,
            keycap,
            arrow,
            chip_areas,
            chip_layouts,
            placeholders,
            dialog_placeholder,
            dialog_badges,
            mode_titles,
            keycaps,
            head_web,
            head_recent,
            head_open_folders,
            factory,
            family,
        })
    }

    fn layout(
        &self,
        text: &[u16],
        format: &IDWriteTextFormat,
        width: f32,
        height: f32,
    ) -> windows::core::Result<IDWriteTextLayout> {
        unsafe { self.factory.CreateTextLayout(text, format, width, height) }
    }

    fn subtitle_layout(&self, text: &str, width: f32) -> windows::core::Result<IDWriteTextLayout> {
        let layout = self.layout(&utf16(text), &self.subtitle, width, 20.0)?;
        if text.contains('\\') {
            unsafe {
                layout.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: u32::from('\\'),
                        delimiterCount: 2,
                    },
                    &self.subtitle_sign,
                )?;
            }
        }
        Ok(layout)
    }
}

impl Ui {
    fn create_edit(&self) -> bool {
        let edit = unsafe {
            CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                null(),
                WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
                0,
                0,
                0,
                0,
                self.hwnd.get(),
                EDIT_ID as isize as _,
                GetModuleHandleW(null()),
                null(),
            )
        };
        if edit.is_null() {
            return false;
        }
        self.edit.set(edit);
        unsafe { SendMessageW(edit, EM_SETLIMITTEXT, 240, 0) };
        true
    }

    fn scale(&self) -> f32 {
        self.dpi.get() as f32 / 96.0
    }

    fn px(&self, value: f32) -> i32 {
        (value * self.scale()).round() as i32
    }

    fn dip(&self, (x, y): (i32, i32)) -> (f32, f32) {
        (
            x as f32 / self.scale() - SHADOW_PAD,
            y as f32 / self.scale() - SHADOW_PAD,
        )
    }

    fn place(&self) {
        let monitor = if let Some(dlg) = self.current_dialog() {
            unsafe { MonitorFromWindow(dlg.hwnd as HWND, MONITOR_DEFAULTTONEAREST) }
        } else {
            let mut cursor = POINT::default();
            unsafe { GetCursorPos(&mut cursor) };
            unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY) }
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return;
        }
        let (mut dpi_x, mut dpi_y) = (96, 96);
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
        self.dpi.set(dpi_x.max(96));
        let pad = self.px(SHADOW_PAD);
        let (width, height) = (self.px(WINDOW_WIDTH), self.px(WINDOW_HEIGHT));
        let (screen, work) = (info.rcMonitor, info.rcWork);
        let x = screen.left + (screen.right - screen.left - width) / 2;
        let min_y = work.top + self.px(12.0) - pad;
        let max_y = (work.bottom - self.px(12.0) - self.px(HEIGHT) - pad).max(min_y);
        let y = (screen.top + ((screen.bottom - screen.top) as f32 * 0.30) as i32 - pad)
            .clamp(min_y, max_y);
        unsafe {
            SetWindowPos(
                self.hwnd.get(),
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE,
            )
        };
        self.fit();
    }

    fn fit(&self) {
        let hwnd = self.hwnd.get();
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let changed = dpi != self.dpi.get() || self.edit_font.get().is_null();
        self.dpi.set(dpi);
        let (width, height) = client_size(hwnd);
        if let Some(scene) = self.scene.borrow_mut().as_mut() {
            let _ = scene.resize(width, height);
        }
        if changed {
            self.icons.borrow_mut().clear();
            self.slot_icons.borrow_mut().clear();
            self.row_cache.borrow_mut().clear();
            self.cell_cache.borrow_mut().clear();
            self.last_ime.set(None);
            let font = unsafe {
                CreateFontW(
                    -self.px(FIELD_SIZE),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    OUT_DEFAULT_PRECIS as u32,
                    CLIP_DEFAULT_PRECIS as u32,
                    CLEARTYPE_QUALITY as u32,
                    DEFAULT_PITCH as u32,
                    self.fonts.borrow().family.as_ptr(),
                )
            };
            unsafe { SendMessageW(self.edit.get(), WM_SETFONT, font as WPARAM, 0) };
            let previous = self.edit_font.replace(font);
            if !previous.is_null() {
                unsafe { DeleteObject(previous) };
            }
        }
        unsafe {
            MoveWindow(
                self.edit.get(),
                EDIT_OFFSET,
                self.px(BAR / 2.0 - 17.0),
                self.px(WIDTH - FIELD_X * 2.0),
                self.px(34.0),
                0,
            )
        };
        self.invalidate();
    }

    fn suspend_backdrop(&self) {
        self.stop_live();
        if let Some(scene) = self.scene.borrow().as_ref() {
            scene.suspend_lens();
        }
    }

    fn forget_backdrop(&self) {
        self.stop_live();
        if let Some(scene) = self.scene.borrow().as_ref() {
            scene.release_backdrop();
        }
    }

    fn start_live(&self) -> bool {
        let wanted = self.settings.borrow().live_glass && uses_lens(self.theme.get());
        let open = matches!(self.presence.get(), Presence::Open | Presence::Opening(_));
        if !wanted || !open || self.scene.borrow().as_ref().is_some_and(Scene::is_live) {
            return true;
        }
        if !self.scene.borrow().as_ref().is_some_and(Scene::enable_lens) {
            return true;
        }
        let hwnd = self.hwnd.get();
        if !self.exclude(true) {
            return false;
        }
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let live = self.scene.borrow().as_ref().is_some_and(|scene| {
            scene.start_live(windows::Win32::Graphics::Gdi::HMONITOR(monitor))
        });
        if !live {
            self.exclude(false);
            return false;
        }
        self.live_running.store(true, Ordering::Release);
        let _ = self.live_wake.send(());
        true
    }

    fn exclude(&self, on: bool) -> bool {
        if self.excluded.get() == on {
            return true;
        }
        let affinity = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        let done = unsafe { SetWindowDisplayAffinity(self.hwnd.get(), affinity) } != 0;
        if done {
            self.excluded.set(on);
        }
        done
    }

    fn stop_live(&self) {
        self.live_running.store(false, Ordering::Release);
        unsafe { KillTimer(self.hwnd.get(), LIVE_RETRY_TIMER) };
        if let Some(scene) = self.scene.borrow().as_ref() {
            scene.stop_live();
        }
        self.exclude(false);
    }

    fn retry_live(&self) {
        let failures = self.live_failures.get() + 1;
        self.live_failures.set(failures);
        if failures > LIVE_RETRIES {
            return;
        }
        let delay = 500u32 << (failures - 1);
        unsafe { SetTimer(self.hwnd.get(), LIVE_RETRY_TIMER, delay, None) };
    }

    fn poll_live(&self) {
        let mut window = RECT::default();
        unsafe { GetWindowRect(self.hwnd.get(), &mut window) };
        let area = (
            window.left,
            window.top,
            window.right - window.left,
            window.bottom - window.top,
        );
        let scale = self.scale();
        let heavy = self.theme.get().blur * scale;
        let polled = match self.scene.borrow().as_ref() {
            Some(scene) => scene.poll_live(area, LIGHT_FROST * scale, heavy),
            None => return,
        };
        match polled {
            Ok(false) => {}
            Ok(true) => {
                self.live_failures.set(0);
                self.redraw_live_lens();
            }
            Err(_) => {
                self.stop_live();
                self.retry_live();
            }
        }
    }

    fn redraw_live_lens(&self) {
        if self.scene.borrow().is_none() || self.dragging.get() {
            return;
        }
        let theme = self.theme.get();
        let alpha = self.panel_alpha();
        let bottom = self.sheet_bottom();
        let tint = self.glass_tint(theme);
        let pointer = if theme.liquid {
            self.cursor.get()
        } else {
            None
        };
        let frame = self.glass_frame(theme, tint, bottom, alpha, pointer);
        let drawn = self
            .scene
            .borrow()
            .as_ref()
            .map(|scene| scene.redraw_lens(&frame));
        match drawn {
            Some(Ok(true)) => {}
            _ => self.render(),
        }
    }

    fn glass_tint(&self, theme: Theme) -> D2D1_COLOR_F {
        adaptive_tint(theme, self.luminance.get())
    }

    fn capture_backdrop(&self) -> bool {
        let theme = self.theme.get();
        if !uses_lens(theme) {
            return false;
        }
        let enabled = self.scene.borrow().as_ref().is_some_and(Scene::enable_lens);
        if !enabled {
            return false;
        }
        let mut window = RECT::default();
        unsafe { GetWindowRect(self.hwnd.get(), &mut window) };
        let (left, top, width, height) = (
            window.left,
            window.top,
            window.right - window.left,
            window.bottom - window.top,
        );
        let scale = self.scale();
        let heavy = theme.blur * scale;
        let captured = self.scene.borrow().as_ref().and_then(|scene| {
            scene.capture_backdrop(left, top, width, height, LIGHT_FROST * scale, heavy)
        });
        if let Some(luminance) = captured {
            self.luminance.set(luminance);
            true
        } else {
            false
        }
    }

    fn glass_frame(
        &self,
        theme: Theme,
        tint: D2D1_COLOR_F,
        bottom: f32,
        alpha: f32,
        pointer: Option<(f32, f32)>,
    ) -> lens::Frame {
        let scale = self.scale();
        let optics = theme.optics;
        let mix = |a: f32, b: f32| (a + b) * 0.5;
        let pad = SHADOW_PAD * scale;
        let bar = Pane {
            left: pad,
            top: pad,
            width: WIDTH * scale,
            height: BAR * scale,
            radius: BAR / 2.0 * scale,
            melt: 0.0,
            opacity: 1.0,
            band: optics.band * scale,
            refract: optics.refract * scale,
            frost: optics.bar_frost,
            magnify: optics.magnify,
            rim: theme.rim_strength,
            tint: D2D1_COLOR_F {
                r: mix(theme.bar_top.r, theme.bar_bottom.r),
                g: mix(theme.bar_top.g, theme.bar_bottom.g),
                b: mix(theme.bar_top.b, theme.bar_bottom.b),
                a: tint.a * optics.tint,
            },
        };
        let mut panes = vec![bar];
        if self.panel_visible() && alpha > 0.0 {
            panes.push(Pane {
                top: pad + PANEL_TOP * scale,
                height: (bottom - PANEL_TOP).max(0.0) * scale,
                radius: PANEL_RADIUS.min((bottom - PANEL_TOP).max(0.0) / 2.0) * scale,
                melt: self.melt.get().x.max(0.0) * scale,
                opacity: alpha,
                refract: optics.refract * 1.1 * scale,
                frost: optics.panel_frost,
                magnify: optics.magnify * 0.5,
                tint: D2D1_COLOR_F {
                    a: tint.a * optics.tint,
                    ..tint
                },
                ..bar
            });
        }
        lens::Frame {
            panes,
            pointer: pointer.map(|(x, y)| ((x + SHADOW_PAD) * scale, (y + SHADOW_PAD) * scale)),
            dark: theme.dark,
            scale,
            split: optics.split,
            vibrance: theme.vibrance.min(1.45),
            sheen: optics.sheen,
            rim_width: 1.4,
        }
    }

    fn measure_backdrop(&self) {
        if !self.theme.get().glass {
            return;
        }
        let mut window = RECT::default();
        unsafe { GetWindowRect(self.hwnd.get(), &mut window) };
        let left = window.left + self.px(SHADOW_PAD);
        let top = window.top + self.px(SHADOW_PAD + PANEL_TOP);
        let (width, height) = (self.px(WIDTH), self.px(HEIGHT - PANEL_TOP));
        if width <= 0 || height <= 0 {
            return;
        }
        const SAMPLE_W: i32 = 12;
        const SAMPLE_H: i32 = 8;
        let mut luminance = None;
        unsafe {
            let screen = GetDC(null_mut());
            let memory = CreateCompatibleDC(screen);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: SAMPLE_W,
                    biHeight: -SAMPLE_H,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !bitmap.is_null() && !bits.is_null() {
                let previous = SelectObject(memory, bitmap);
                SetStretchBltMode(memory, COLORONCOLOR);
                StretchBlt(
                    memory, 0, 0, SAMPLE_W, SAMPLE_H, screen, left, top, width, height, SRCCOPY,
                );
                let pixels = std::slice::from_raw_parts(
                    bits as *const u8,
                    (SAMPLE_W * SAMPLE_H * 4) as usize,
                );
                let sum: f32 = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| {
                        (0.0722 * pixel[0] as f32
                            + 0.7152 * pixel[1] as f32
                            + 0.2126 * pixel[2] as f32)
                            / 255.0
                    })
                    .sum();
                luminance = Some(sum / (SAMPLE_W * SAMPLE_H) as f32);
                SelectObject(memory, previous);
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(memory);
            ReleaseDC(null_mut(), screen);
        }
        if let Some(luminance) = luminance {
            self.luminance.set(luminance);
        }
    }

    fn tray_data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd.get(),
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY_EVENT,
            hIcon: crate::logo::hicon(unsafe { GetSystemMetrics(SM_CXSMICON) } as u32),
            ..Default::default()
        };
        let mut tip = format!("Gonavo ({})", self.hotkey.borrow().label);
        if let Some(release) = update::status().release {
            tip.push('\n');
            tip.push_str(&format_update_available(self.lang.get(), &release.version));
        }
        for (slot, unit) in data.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
            *slot = unit;
        }
        data
    }

    fn add_tray(&self) {
        let data = self.tray_data();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &data);
            Shell_NotifyIconW(NIM_ADD, &data);
            DestroyIcon(data.hIcon);
        }
    }

    fn refresh_tray(&self) {
        let data = self.tray_data();
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
            DestroyIcon(data.hIcon);
        }
    }

    fn balloon(&self, title: &str, body: &str) -> bool {
        let size = unsafe { GetSystemMetrics(SM_CXICON) } as u32;
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd.get(),
            uID: 1,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_USER | NIIF_LARGE_ICON,
            hBalloonIcon: crate::logo::hicon(size),
            ..Default::default()
        };
        for (slot, unit) in data
            .szInfoTitle
            .iter_mut()
            .zip(title.encode_utf16().take(63))
        {
            *slot = unit;
        }
        for (slot, unit) in data.szInfo.iter_mut().zip(body.encode_utf16().take(255)) {
            *slot = unit;
        }
        let shown = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } != 0;
        if !data.hBalloonIcon.is_null() {
            unsafe { DestroyIcon(data.hBalloonIcon) };
        }
        shown
    }

    fn notify_update(&self, release: &Release) -> bool {
        let lang = self.lang.get();
        let summary = crate::notes::for_language(&release.notes, lang).summary;
        let body = notice_with_summary(&summary, &format_update_notice(lang, &release.version));
        self.balloon(strings(lang).update_notice_title, &body)
    }

    fn notify_updated(&self) {
        let lang = self.lang.get();
        let summary = crate::notes::current(lang).summary;
        let body = notice_with_summary(
            &summary,
            &format_update_done_notice(lang, update::CURRENT_VERSION),
        );
        self.balloon(strings(lang).update_done_title, &body);
    }

    fn sync_update(&self) {
        let status = update::status();
        self.refresh_tray();
        if let Some(release) = status.pending_notice()
            && self.notify_update(release)
        {
            update::mark_notified(&release.version);
        }
        settings_window::refresh_update();
    }

    fn remove_tray(&self) {
        let data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd.get(),
            uID: 1,
            ..Default::default()
        };
        unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
    }

    fn tray_menu(&self) {
        let hwnd = self.hwnd.get();
        let lang = self.lang.get();
        let text = strings(lang);
        let update_release = update::status().release;
        let mut entries = vec![crate::menu::Entry::item(
            MENU_OPEN,
            &format!("{}\t{}", text.tray_open, self.hotkey.borrow().label),
        )];
        if let Some(release) = &update_release {
            entries.push(crate::menu::Entry::item(
                MENU_UPDATE,
                &format_tray_update(lang, &release.version),
            ));
        }
        entries.push(crate::menu::Entry::item(MENU_SETTINGS, text.tray_settings));
        entries.push(crate::menu::Entry::separator());
        entries.push(crate::menu::Entry::item(MENU_EXIT, text.tray_exit));
        let mut cursor = POINT::default();
        unsafe { GetCursorPos(&mut cursor) };
        let chosen = crate::menu::show(
            hwnd,
            entries,
            crate::menu::Options {
                x: cursor.x,
                y: cursor.y,
                right_align: false,
                dark: Some(
                    self.settings
                        .borrow()
                        .resolved_dark(crate::menu::system_dark()),
                ),
                initial_hover: false,
                anchor: None,
            },
        );
        match chosen {
            MENU_OPEN => self.show(true),
            MENU_UPDATE => self.open_settings(true),
            MENU_SETTINGS => self.open_settings(false),
            MENU_EXIT => unsafe {
                DestroyWindow(hwnd);
            },
            _ => {}
        }
    }

    fn register_hotkey(&self) -> bool {
        let hotkey = self.hotkey.borrow();
        let registered = unsafe {
            RegisterHotKey(
                self.hwnd.get(),
                ID_HOTKEY,
                hotkey.modifiers | MOD_NOREPEAT,
                hotkey.key,
            ) != 0
        };
        self.registered.set(registered);
        registered
    }

    fn apply_settings(&self) {
        let settings = Settings::load();
        let next_lang = settings.resolved_language();
        let lang_changed = next_lang != self.lang.get();
        let style = settings.glass_style;
        let dark = settings.resolved_dark(crate::menu::system_dark());
        let tint_level = settings.glass_tint;
        let wanted = if self.fixed_hotkey {
            None
        } else {
            Hotkey::parse(&settings.hotkey)
        };
        self.settings.replace(settings);
        self.custom_sites.replace(web::load_custom_sites());
        let next_theme = theme(style, dark, tint_level);
        self.theme.set(next_theme);
        self.still.set(reduced_motion());
        if !next_theme.liquid {
            self.cursor.set(None);
        }
        if !uses_lens(next_theme) {
            self.forget_backdrop();
        }
        let live = self.settings.borrow().live_glass;
        if !live || !uses_lens(next_theme) {
            self.stop_live();
        } else if !self.start_live() {
            self.retry_live();
        }
        if lang_changed {
            self.lang.set(next_lang);
            if let Ok(fonts) = Fonts::new(next_lang) {
                self.fonts.replace(fonts);
            }
            self.row_cache.borrow_mut().clear();
            self.cell_cache.borrow_mut().clear();
            self.head_cache.borrow_mut().clear();
            self.note_cache.borrow_mut().take();
            self.field_cache.borrow_mut().take();
            self.actions.replace(crate::actions::candidates(next_lang));
            self.web_cache.borrow_mut().clear();
            self.dict_cache.borrow_mut().clear();
            self.dict_loading.set(false);
            self.refresh_tray();
        }
        if let Some(wanted) = wanted
            && (wanted.label != self.hotkey.borrow().label || !self.registered.get())
        {
            let previous = self.hotkey.replace(wanted);
            unsafe { UnregisterHotKey(self.hwnd.get(), ID_HOTKEY) };
            if !self.register_hotkey() {
                let failed = self.hotkey.replace(previous);
                self.register_hotkey();
                alert(&format_hotkey_busy_keep(
                    self.lang.get(),
                    &failed.label,
                    &self.hotkey.borrow().label,
                ));
            }
            self.add_tray();
        }
        self.next_generation();
        if self.mode.get() == Mode::Search && !self.field.borrow().text.is_empty() {
            self.changed();
        } else if lang_changed {
            self.arrange(self.unavailable.get());
        } else {
            self.invalidate();
        }
    }

    fn maybe_refresh_apps(&self) {
        if self.apps_refreshing.get()
            || self.apps_at.get().is_some_and(|at| at.elapsed() < APPS_TTL)
        {
            return;
        }
        self.apps_refreshing.set(true);
        let updates = self.updates.clone();
        let handle = self.hwnd.get() as usize;
        thread::spawn(move || {
            let mut apps = launcher::applications();
            apps.sort_by_cached_key(|item| fold(&item.name));
            apps.shrink_to_fit();
            if updates.send(Update::Apps(apps)).is_ok() {
                unsafe { PostMessageW(handle as HWND, WORK_DONE, 0, 0) };
            }
        });
    }

    fn maybe_refresh_bookmarks(&self) {
        let fresh = self
            .bookmarks_at
            .get()
            .is_some_and(|at| at.elapsed() < BOOKMARKS_TTL);
        if self.bookmarks_loading.get() || fresh {
            return;
        }
        self.bookmarks_loading.set(true);
        let updates = self.updates.clone();
        let handle = self.hwnd.get() as usize;
        thread::spawn(move || {
            if updates
                .send(Update::Bookmarks(crate::bookmarks::load()))
                .is_ok()
            {
                unsafe { PostMessageW(handle as HWND, WORK_DONE, 0, 0) };
            }
        });
    }

    fn current_dialog(&self) -> Option<FileDialog> {
        self.active_dialog.borrow().clone()
    }

    fn has_dialog(&self) -> bool {
        self.active_dialog.borrow().is_some()
    }

    fn dialog_kind(&self) -> Option<DialogKind> {
        self.active_dialog.borrow().as_ref().map(|d| d.kind)
    }

    fn dialog_pill_rect(&self) -> Option<D2D_RECT_F> {
        let kind = self.dialog_kind()?;
        let width = self.fonts.borrow().dialog_badges[dialog_badge_index(kind)].1;
        Some(rect(
            DIALOG_PILL_X,
            (BAR - DIALOG_PILL_H) / 2.0,
            width,
            DIALOG_PILL_H,
        ))
    }

    fn field_left(&self) -> f32 {
        self.dialog_pill_rect()
            .map_or(FIELD_X, |pill| pill.right + 12.0)
    }

    fn leave_dialog(&self) {
        if self.active_dialog.borrow_mut().take().is_some() {
            self.explorer_folders.borrow_mut().clear();
            self.needs_full.set(true);
            self.enter(Mode::Search);
        }
    }

    fn ensure_scene(&self) -> bool {
        if self.scene.borrow().is_some() {
            return true;
        }
        let hwnd = self.hwnd.get();
        let (width, height) = client_size(hwnd);
        match Scene::new(windows::Win32::Foundation::HWND(hwnd), width, height, 2) {
            Ok(scene) => {
                self.scene.replace(Some(scene));
                self.clock.replace(Some(FrameClock::new(hwnd, FRAME_TICK)));
                self.icon_channel
                    .replace(Some(icons::spawn(hwnd, ICON_DONE)));
                self.scene_retries.set(0);
                true
            }
            Err(error) => {
                let retries = self.scene_retries.get();
                if retries < 5 && unsafe { SetTimer(hwnd, SCENE_RETRY_TIMER, 250, None) } != 0 {
                    self.scene_retries.set(retries + 1);
                } else {
                    self.scene_retries.set(0);
                    alert(&error.to_string());
                }
                false
            }
        }
    }

    fn focus_input(&self) {
        unsafe {
            ShowWindow(self.hwnd.get(), SW_SHOW);
            SetForegroundWindow(self.hwnd.get());
            SetFocus(self.edit.get());
        }
    }

    fn show(&self, select: bool) {
        let hwnd = self.hwnd.get();
        unsafe {
            KillTimer(hwnd, IDLE_TRIM_TIMER);
            KillTimer(hwnd, SCENE_RETRY_TIMER);
        }
        let was_hidden = unsafe { IsWindowVisible(hwnd) } == 0;
        if was_hidden {
            let detected = if self.settings.borrow().dialog_switch {
                dialog::detect_foreground()
            } else {
                None
            };
            if let Some(dlg) = detected {
                let folders: Vec<Candidate> = dialog::open_explorer_folders()
                    .into_iter()
                    .filter_map(|path| launcher::from_path_kind(path, true))
                    .collect();
                self.active_dialog.replace(Some(dlg));
                self.explorer_folders.replace(folders);
            } else {
                self.active_dialog.borrow_mut().take();
                self.explorer_folders.borrow_mut().clear();
            }
        }
        self.maybe_refresh_apps();
        self.maybe_refresh_bookmarks();
        self.custom_sites.replace(web::load_custom_sites());
        let next_theme = {
            let settings = self.settings.borrow();
            theme(
                settings.glass_style,
                settings.resolved_dark(crate::menu::system_dark()),
                settings.glass_tint,
            )
        };
        self.theme.set(next_theme);
        self.still.set(reduced_motion());
        let mut before = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut before) };
        self.place();
        let first_show = self.scene.borrow().is_none();
        if first_show {
            self.focus_input();
        }
        if !self.ensure_scene() {
            unsafe { ShowWindow(hwnd, SW_HIDE) };
            return;
        }
        let mut after = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut after) };
        if was_hidden {
            self.sheet.set(None);
            if uses_lens(next_theme) {
                if !self.capture_backdrop() {
                    self.forget_backdrop();
                    self.measure_backdrop();
                }
            } else {
                self.forget_backdrop();
                self.measure_backdrop();
            }
        } else if !uses_lens(next_theme)
            || (before.left, before.top, before.right, before.bottom)
                != (after.left, after.top, after.right, after.bottom)
        {
            self.forget_backdrop();
        }
        self.last_ime.set(None);
        self.needs_full.set(true);
        self.presence.set(Presence::Opening(Instant::now()));
        let in_dialog = self.active_dialog.borrow().is_some();
        if !first_show {
            self.focus_input();
        }
        unsafe {
            if in_dialog {
                SetWindowTextW(self.edit.get(), wide("").as_ptr());
            } else if select {
                SendMessageW(self.edit.get(), EM_SETSEL, 0, -1);
            }
            SetTimer(hwnd, CARET_TIMER, 530, None);
        }
        self.caret_on.set(true);
        self.sync_field();
        if in_dialog {
            self.enter(Mode::Files);
        } else if self.mode.get() != Mode::Search || self.slots.borrow().is_empty() {
            self.enter(Mode::Search);
        } else if was_hidden {
            self.refresh_local_results();
            self.search_media(self.generation.get(), self.query().trim());
            self.refresh_network_results();
        }
        self.auto_selected
            .set(!in_dialog && select && self.field_has_selection());
        self.live_failures.set(0);
        if !self.start_live() {
            self.retry_live();
        }
        self.animate();
        self.render();
    }

    fn open_settings(&self, updates: bool) {
        self.hide();
        if updates {
            settings_window::open_updates(self.hwnd.get());
        } else {
            settings_window::open(self.hwnd.get());
        }
    }

    fn hide(&self) {
        preview::hide();
        self.cancel_pending_drag();
        if matches!(self.presence.get(), Presence::Hidden | Presence::Closing(_)) {
            return;
        }
        if self.active_dialog.borrow_mut().take().is_some() {
            self.explorer_folders.borrow_mut().clear();
            self.mode.set(Mode::Search);
        }
        unsafe {
            KillTimer(self.hwnd.get(), CARET_TIMER);
            KillTimer(self.hwnd.get(), WEB_DEBOUNCE_TIMER);
        }
        self.stop_live();
        self.web_pending.borrow_mut().take();
        self.cursor.set(None);
        self.settings_hover.set(false);
        self.clear_touch();
        self.presence.set(Presence::Closing(Instant::now()));
        unsafe { SetTimer(self.hwnd.get(), IDLE_TRIM_TIMER, IDLE_TRIM_MS, None) };
        self.animate();
    }

    fn conceal_for_drag(&self) {
        preview::hide();
        self.cancel_pending_drag();
        self.stop_animation();
        let hwnd = self.hwnd.get();
        unsafe {
            KillTimer(hwnd, CARET_TIMER);
            KillTimer(hwnd, WEB_DEBOUNCE_TIMER);
        }
        self.suspend_backdrop();
        self.web_pending.borrow_mut().take();
        self.cursor.set(None);
        self.settings_hover.set(false);
        self.clear_touch();
        if let Some(scene) = self.scene.borrow().as_ref() {
            let _ = scene.set_presence(0.0, 1.0, Vector2 { X: 0.0, Y: 0.0 });
        }
        unsafe {
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    fn hide_immediately(&self) {
        preview::hide();
        self.cancel_pending_drag();
        self.stop_animation();
        self.presence.set(Presence::Hidden);
        if self.active_dialog.borrow_mut().take().is_some() {
            self.explorer_folders.borrow_mut().clear();
            self.mode.set(Mode::Search);
        }
        let hwnd = self.hwnd.get();
        unsafe {
            KillTimer(hwnd, CARET_TIMER);
            KillTimer(hwnd, WEB_DEBOUNCE_TIMER);
            ShowWindow(hwnd, SW_HIDE);
        }
        self.suspend_backdrop();
        unsafe {
            SetTimer(hwnd, IDLE_TRIM_TIMER, IDLE_TRIM_MS, None);
        }
        self.web_pending.borrow_mut().take();
        self.cursor.set(None);
        self.settings_hover.set(false);
        self.clear_touch();
    }

    fn trim_idle_memory(&self) {
        if self.presence.get() != Presence::Hidden || self.dragging.get() {
            return;
        }
        self.next_generation();
        self.finish_search();
        self.file_matches.take();
        self.attached_matches.take();
        {
            let mut found = self.found.borrow_mut();
            found.clear();
            found.shrink_to_fit();
        }
        {
            let mut items = self.items.borrow_mut();
            items.clear();
            items.shrink_to_fit();
        }
        {
            let mut slots = self.slots.borrow_mut();
            slots.clear();
            slots.shrink_to_fit();
        }
        {
            let mut web = self.web_suggestions.borrow_mut();
            web.clear();
            web.shrink_to_fit();
        }
        self.web_cache.borrow_mut().clear();
        self.custom_sites.borrow_mut().clear();
        self.dict_cache.borrow_mut().clear();
        self.dict_loading.set(false);
        self.row_cache.borrow_mut().clear();
        self.cell_cache.borrow_mut().clear();
        self.head_cache.borrow_mut().clear();
        self.note_cache.borrow_mut().take();
        self.field_cache.borrow_mut().take();
        self.slot_icons.borrow_mut().clear();
        self.last_pill_rect.set(None);
        self.last_selected.set(None);
        self.last_pressed_slots.borrow_mut().clear();
        self.recent.borrow_mut().take();
        self.active_dialog.borrow_mut().take();
        {
            let mut folders = self.explorer_folders.borrow_mut();
            folders.clear();
            folders.shrink_to_fit();
        }
        {
            let mut bookmarks = self.bookmarks.borrow_mut();
            bookmarks.clear();
            bookmarks.shrink_to_fit();
        }
        self.bookmarks_at.set(None);
        self.paint_cache.borrow_mut().take();
        {
            let mut icons = self.icons.borrow_mut();
            icons.clear();
            icons.shrink_to_fit();
        }
        if let Some(scene) = self.scene.borrow().as_ref() {
            scene.release_idle();
        }
        broker::compact_heap();
    }

    fn animate(&self) {
        let clock = self.clock.borrow();
        let Some(clock) = clock.as_ref() else { return };
        if self.animating.replace(true) {
            return;
        }
        self.last_frame.set(Instant::now());
        clock.start();
    }

    fn stop_animation(&self) {
        self.animating.set(false);
        if let Some(clock) = self.clock.borrow().as_ref() {
            clock.stop();
        }
    }

    fn invalidate(&self) {
        self.needs_full.set(true);
        unsafe { InvalidateRect(self.hwnd.get(), null(), 0) };
    }

    fn caret_visible_now(&self) -> bool {
        if unsafe { GetFocus() } != self.edit.get() {
            return false;
        }
        let field = self.field.borrow();
        if field.text.is_empty() && field.composition.is_empty() {
            return true;
        }
        if field.start != field.end {
            return false;
        }
        drop(field);
        self.completion().is_none()
    }

    fn sync_field(&self) {
        let edit = self.edit.get();
        let count = unsafe { GetWindowTextLengthW(edit) }.max(0);
        let mut text = vec![0; count as usize + 1];
        let used = unsafe { GetWindowTextW(edit, text.as_mut_ptr(), text.len() as i32) }.max(0);
        text.truncate(used as usize);
        let (mut start, mut end) = (0u32, 0u32);
        unsafe {
            SendMessageW(
                edit,
                EM_GETSEL,
                (&mut start as *mut u32) as WPARAM,
                (&mut end as *mut u32) as LPARAM,
            )
        };
        let next = Field {
            start: (start as usize).min(text.len()),
            end: (end as usize).min(text.len()),
            composition: composition(edit),
            text,
        };
        if *self.field.borrow() != next {
            self.field.replace(next);
            self.auto_selected.set(false);
            self.caret_on.set(true);
            unsafe { SetTimer(self.hwnd.get(), CARET_TIMER, 530, None) };
            self.invalidate();
        }
    }

    fn query(&self) -> String {
        String::from_utf16_lossy(&self.field.borrow().text)
    }

    fn web_eligible(&self, query: &str) -> bool {
        let query = query.trim();
        self.mode.get() == Mode::Search
            && self.settings.borrow().web_suggestions
            && self.chip.get().is_none()
            && !query.is_empty()
            && !content::is_content_query(query)
            && !dict::is_dict_query(query)
            && !filters::has_filter(query)
            && crate::catalog::Query::parse(query).extensions.is_empty()
            && calc::evaluate(query).is_none()
            && direct_path_candidate(query).is_none()
            && web::site_search_with(query, &self.custom_sites.borrow()).is_none()
    }

    fn cancel_web(&self) {
        unsafe { KillTimer(self.hwnd.get(), WEB_DEBOUNCE_TIMER) };
        self.web_pending.borrow_mut().take();
    }

    fn schedule_web(&self, generation: u64, query: &str) {
        self.cancel_web();
        if !self.web_eligible(query) {
            self.web_query.borrow_mut().clear();
            self.web_suggestions.borrow_mut().clear();
            return;
        }
        let key = fold(query);
        let cached = self.web_cache.borrow().get(&key).cloned();
        if let Some(cached) = cached {
            self.web_query.replace(query.to_owned());
            self.web_suggestions.replace(cached);
            return;
        }
        self.web_query.replace(query.to_owned());
        self.web_suggestions.borrow_mut().clear();
        if self.trace.borrow().is_none() {
            self.web_pending.replace(Some(WebJob::Suggest(
                generation,
                query.to_owned(),
                self.lang.get(),
            )));
            unsafe { SetTimer(self.hwnd.get(), WEB_DEBOUNCE_TIMER, WEB_DEBOUNCE_MS, None) };
        }
    }

    fn next_generation(&self) -> u64 {
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        self.latest_generation.store(generation, Ordering::Relaxed);
        generation
    }

    fn changed(&self) {
        preview::hide();
        self.cancel_pending_drag();
        self.file_matches.borrow_mut().clear();
        self.attached_matches.borrow_mut().clear();
        let start = Instant::now();
        self.sync_field();
        let generation = self.next_generation();
        let raw_query = self.query();
        let query = raw_query.trim();
        self.dict_loading.set(false);
        if query.is_empty() {
            self.cancel_web();
            self.web_query.borrow_mut().clear();
            self.web_suggestions.borrow_mut().clear();
            self.finish_search();
            self.found.borrow_mut().clear();
            self.items_query.borrow_mut().clear();
            self.message.borrow_mut().clear();
            self.highlight.set(None);
            self.pointing.set(false);
            match self.mode.get() {
                Mode::Search => self.chip.set(None),
                Mode::Files => self.request_recent(generation),
                Mode::Apps | Mode::Actions => {}
            }
            self.arrange(false);
        } else if self.mode.get() == Mode::Search
            && let Some(dq) = dict::DictQuery::parse(&raw_query)
        {
            self.cancel_web();
            self.web_query.borrow_mut().clear();
            self.web_suggestions.borrow_mut().clear();
            self.finish_search();
            let display_query = raw_query.trim_start().to_owned();
            self.items_query.replace(display_query.clone());
            self.unavailable.set(false);
            self.chip.set(None);
            if !dq.ready() {
                self.found.borrow_mut().clear();
                self.arrange(false);
            } else {
                let online = self.settings.borrow().dictionary;
                let lang = self.lang.get();
                let cache_key = format!(
                    "{:?}:{}:{}:{}",
                    dq.direction,
                    fold(&dq.term),
                    lang.code(),
                    online
                );
                let cached = self.dict_cache.borrow().get(&cache_key).cloned();
                if let Some(cached) = cached {
                    self.found.replace(cached);
                    self.arrange(false);
                } else {
                    self.found.borrow_mut().clear();
                    self.dict_loading.set(true);
                    self.arrange(false);
                    if self.trace.borrow().is_none() {
                        self.web_pending.replace(Some(WebJob::Dict(
                            generation,
                            display_query,
                            dq,
                            lang,
                            online,
                        )));
                        unsafe {
                            SetTimer(self.hwnd.get(), WEB_DEBOUNCE_TIMER, WEB_DEBOUNCE_MS, None)
                        };
                    }
                }
            }
        } else if matches!(self.mode.get(), Mode::Apps | Mode::Actions) {
            self.cancel_web();
            self.web_query.borrow_mut().clear();
            self.web_suggestions.borrow_mut().clear();
            self.finish_search();
            let learned = self.learned.borrow();
            let usage = self.usage.borrow();
            let found = if self.mode.get() == Mode::Apps {
                launcher::ranked_with(query, self.apps.borrow().iter(), &learned, &usage)
            } else {
                launcher::ranked_with(query, self.actions.borrow().iter(), &learned, &usage)
            };
            drop(usage);
            drop(learned);
            self.found.replace(found);
            self.items_query.replace(query.to_owned());
            self.arrange(false);
        } else {
            self.schedule_web(generation, query);
            self.search_media(generation, query);
            self.searching.set(true);
            unsafe { SetTimer(self.hwnd.get(), SEARCH_STATUS_TIMER, 50, None) };
            let _ = self.outgoing.send(Work {
                generation,
                query: query.to_owned(),
                start,
                recent: false,
            });
        }
    }

    fn search_media(&self, generation: u64, query: &str) {
        if matches!(self.mode.get(), Mode::Files | Mode::Search)
            && !query.is_empty()
            && !content::is_content_query(query)
            && !dict::is_dict_query(query)
        {
            let mut learned = if filters::has_filter(query) {
                Vec::new()
            } else {
                self.learned.borrow().targets_for(query)
            };
            let settings = self.settings.borrow();
            learned.retain(|target| {
                let path = Path::new(target);
                path.is_absolute() && settings.searches(path)
            });
            let _ = self.media_outgoing.send(MediaWork {
                generation,
                query: query.to_owned(),
                learned,
            });
        }
    }

    fn refresh_network_results(&self) {
        if matches!(self.presence.get(), Presence::Hidden | Presence::Closing(_)) {
            return;
        }
        let letters = self.network_ready.take();
        let raw = self.query();
        let query = raw.trim();
        let mode = self.mode.get();
        if letters == 0
            || query.is_empty()
            || !matches!(mode, Mode::Search | Mode::Files)
            || (mode == Mode::Search && dict::is_dict_query(&raw))
            || !uses_network_drives(query, letters)
        {
            return;
        }
        let _ = self.outgoing.send(Work {
            generation: self.generation.get(),
            query: query.to_owned(),
            start: Instant::now(),
            recent: false,
        });
    }

    fn request_recent(&self, generation: u64) {
        let fresh = self
            .recent
            .borrow()
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() < RECENT_TTL);
        if !fresh {
            let _ = self.outgoing.send(Work {
                generation,
                query: String::new(),
                start: Instant::now(),
                recent: true,
            });
        }
    }

    fn set_mode(&self, index: usize) {
        if self.active_dialog.borrow_mut().take().is_some() {
            self.explorer_folders.borrow_mut().clear();
            self.needs_full.set(true);
        }
        let mode = match index {
            0 => Mode::Apps,
            1 => Mode::Files,
            2 => Mode::Actions,
            _ => {
                let hwnd = self.hwnd.get();
                self.stop_animation();
                unsafe {
                    KillTimer(hwnd, CARET_TIMER);
                    ShowWindow(hwnd, SW_HIDE);
                    SetTimer(hwnd, CLIPBOARD_TIMER, 30, None);
                }
                self.suspend_backdrop();
                self.presence.set(Presence::Hidden);
                self.clipboard_wait.set(0);
                return;
            }
        };
        self.enter(mode);
    }

    fn enter(&self, mode: Mode) {
        if mode == Mode::Apps {
            self.usage.replace(Usage::load());
        }
        self.mode.set(mode);
        self.chip.set(None);
        self.scroll.set(0.0);
        self.scroll_now.set(0.0);
        self.scroll_speed.set(0.0);
        self.highlight.set(None);
        self.pointing.set(false);
        self.changed();
    }

    fn finish_search(&self) {
        if self.searching.replace(false) {
            unsafe { KillTimer(self.hwnd.get(), SEARCH_STATUS_TIMER) };
        }
    }

    fn panel_visible(&self) -> bool {
        self.panel_in.get().is_some()
    }

    fn panel_opened(&self) {
        if self.panel_in.get().is_none() {
            self.panel_in.set(Some(Instant::now()));
            self.animate();
        }
    }

    fn panel_alpha(&self) -> f32 {
        let Some(start) = self.panel_in.get() else {
            return 0.0;
        };
        let now = Instant::now();
        if now < start {
            return 0.0;
        }
        ease((now - start).as_secs_f32() / PANEL_FADE)
    }

    fn combined_matches(&self, query: &str) -> Vec<Candidate> {
        if filters::has_filter(query) {
            return self.ranked_files(query);
        }
        launcher::ranked_with(
            query,
            self.apps
                .borrow()
                .iter()
                .chain(self.actions.borrow().iter())
                .chain(self.bookmarks.borrow().iter())
                .chain(self.file_matches.borrow().iter())
                .chain(self.attached_matches.borrow().iter()),
            &self.learned.borrow(),
            &self.usage.borrow(),
        )
    }

    fn ranked_files(&self, query: &str) -> Vec<Candidate> {
        rank_files(
            query,
            self.file_matches
                .borrow()
                .iter()
                .chain(self.attached_matches.borrow().iter()),
            &self.learned.borrow(),
            &self.usage.borrow(),
        )
    }

    fn refresh_local_results(&self) -> bool {
        if self.mode.get() != Mode::Search
            || matches!(self.presence.get(), Presence::Hidden | Presence::Closing(_))
        {
            return false;
        }
        let raw = self.query();
        let query = raw.trim();
        if query.is_empty() || content::is_content_query(query) || dict::is_dict_query(query) {
            return false;
        }
        let pending = self.searching.get();
        let found = self.combined_matches(query);
        if pending && found.is_empty() && calc::evaluate(query).is_none() {
            return false;
        }
        self.finish_search();
        if *self.found.borrow() == found && self.items_query.borrow().as_str() == query {
            return true;
        }
        self.found.replace(found);
        self.items_query.replace(query.to_owned());
        self.arrange(!pending && self.unavailable.get());
        true
    }

    fn receive(&self) {
        for update in self.incoming.try_iter() {
            match update {
                Update::Apps(apps) => {
                    let different = *self.apps.borrow() != apps;
                    self.apps.replace(apps);
                    self.apps_at.set(Some(Instant::now()));
                    self.apps_refreshing.set(false);
                    if self.mode.get() == Mode::Apps {
                        self.changed();
                    } else if different {
                        self.refresh_local_results();
                    }
                }
                Update::Bookmarks(mut bookmarks) => {
                    bookmarks.shrink_to_fit();
                    let different = *self.bookmarks.borrow() != bookmarks;
                    self.bookmarks.replace(bookmarks);
                    self.bookmarks_at.set(Some(Instant::now()));
                    self.bookmarks_loading.set(false);
                    if different {
                        self.refresh_local_results();
                    }
                }
                Update::Recent(items) => {
                    self.recent.replace(Some((Instant::now(), items)));
                    if self.mode.get() == Mode::Files && self.items_query.borrow().is_empty() {
                        self.arrange(false);
                    }
                }
                Update::Media(generation, mut files) if generation == self.generation.get() => {
                    files.retain(|file| self.settings.borrow().searches(Path::new(&file.target)));
                    if *self.attached_matches.borrow() == files {
                        continue;
                    }
                    self.attached_matches.replace(files);
                    if self.mode.get() == Mode::Files {
                        let raw = self.query();
                        let query = raw.trim();
                        self.found.replace(self.ranked_files(query));
                        self.items_query.replace(query.to_owned());
                        self.arrange(false);
                    } else {
                        self.refresh_local_results();
                    }
                }
                Update::Network(letter) => {
                    self.network_ready
                        .set(self.network_ready.get() | 1 << (letter - b'A'));
                    self.refresh_network_results();
                }
                Update::Results(job, worker, result) if job.generation == self.generation.get() => {
                    let paint_start = Instant::now();
                    let (files, unavailable) = match result {
                        Ok(files) => (files, false),
                        Err(_) => (Vec::new(), true),
                    };
                    let settings = self.settings.borrow();
                    let mut files: Vec<Candidate> = files
                        .into_iter()
                        .filter(|file| settings.searches(Path::new(&file.target)))
                        .collect();
                    drop(settings);
                    let found = if content::is_content_query(&job.query) {
                        files
                    } else {
                        if self.mode.get() == Mode::Files {
                            if self.active_dialog.borrow().is_some()
                                && !filters::has_filter(&job.query)
                            {
                                for folder in self.explorer_folders.borrow().iter() {
                                    let key = folder.target.to_string_lossy().to_lowercase();
                                    if !files
                                        .iter()
                                        .any(|f| f.target.to_string_lossy().to_lowercase() == key)
                                    {
                                        files.push(folder.clone());
                                    }
                                }
                            }
                            self.file_matches.replace(files);
                            self.ranked_files(&job.query)
                        } else {
                            self.file_matches.replace(files);
                            self.combined_matches(&job.query)
                        }
                    };
                    let count = found.len();
                    self.found.replace(found);
                    self.items_query.replace(job.query.clone());
                    self.unavailable.set(unavailable);
                    self.arrange(unavailable);
                    self.finish_search();
                    if let Some(trace) = self.trace.borrow_mut().as_mut()
                        && unsafe { IsWindowVisible(self.hwnd.get()) } != 0
                    {
                        unsafe { ValidateRect(self.hwnd.get(), null()) };
                        self.render();
                        let _ = writeln!(
                            trace,
                            "{},{},{},{},{},{}",
                            job.generation,
                            job.start.elapsed().as_micros(),
                            count,
                            !unavailable,
                            worker.as_micros(),
                            paint_start.elapsed().as_micros()
                        );
                    }
                }
                Update::Web(generation, query, suggestions) => {
                    if !suggestions.is_empty() {
                        let mut cache = self.web_cache.borrow_mut();
                        if cache.len() >= 64 {
                            cache.clear();
                        }
                        cache.insert(fold(&query), suggestions.clone());
                    }
                    if generation == self.generation.get()
                        && *self.items_query.borrow() == query
                        && self.web_eligible(&query)
                    {
                        self.web_query.replace(query);
                        self.web_suggestions.replace(suggestions);
                        self.arrange(self.unavailable.get());
                    }
                }
                Update::Dict(generation, raw_query, items) => {
                    if !items.is_empty()
                        && let Some(dq) = dict::DictQuery::parse(&raw_query)
                    {
                        let online = self.settings.borrow().dictionary;
                        let key = format!(
                            "{:?}:{}:{}:{}",
                            dq.direction,
                            fold(&dq.term),
                            self.lang.get().code(),
                            online
                        );
                        let mut cache = self.dict_cache.borrow_mut();
                        if cache.len() >= 64 {
                            cache.clear();
                        }
                        cache.insert(key, items.clone());
                    }
                    if generation == self.generation.get() {
                        self.dict_loading.set(false);
                        self.found.replace(items);
                        self.items_query.replace(raw_query);
                        self.arrange(false);
                    }
                }
                Update::ReleaseStatus => self.sync_update(),
                _ => {}
            }
        }
    }

    fn arrange(&self, unavailable: bool) {
        self.row_cache.borrow_mut().clear();
        self.cell_cache.borrow_mut().clear();
        self.slot_icons.borrow_mut().clear();
        self.last_pill_rect.set(None);
        self.last_selected.set(None);
        self.last_pressed_slots.borrow_mut().clear();
        let lang = self.lang.get();
        let text = strings(lang);
        let previous = self.item_at(self.selected.get()).map(|item| item.target);
        let mode = self.mode.get();
        let empty = self.items_query.borrow().is_empty();
        let chip = self.chip.get().map(|index| CHIPS[index]);
        let allowed = |item: &Candidate| chip.is_none_or(|chip| Category::of(item) == chip);
        let width = WIDTH - PAD * 2.0;
        let mut slots = Vec::new();
        let mut items: Vec<Candidate> = Vec::new();
        let mut message = String::new();
        let mut y = LIST_PAD_TOP;
        match (mode, empty) {
            (Mode::Search, true) => {
                y = 8.0;
                for index in 0..MODE_SHORTCUTS.len() {
                    slots.push((Slot::Mode(index), rect(PAD, y, width, MODE_ROW)));
                    y += MODE_ROW;
                }
            }
            (Mode::Apps, _) => {
                let mut top = 0;
                if empty {
                    let apps = self.apps.borrow();
                    if apps.len() > COLUMNS * 2 {
                        items = self.usage.borrow().most_used(&apps, COLUMNS);
                        if items.len() < COLUMNS {
                            items.clear();
                        }
                        top = items.len();
                    }
                    items.extend(apps.iter().cloned());
                } else {
                    items = self.found.borrow().clone();
                }
                y = 17.5;
                if top > 0 {
                    slots.push((
                        Slot::Rule,
                        rect(
                            GRID_PAD,
                            y + CELL_H + RULE_GAP / 2.0 - 0.5,
                            width + PAD * 2.0 - GRID_PAD * 2.0,
                            1.0,
                        ),
                    ));
                }
                for index in 0..items.len() {
                    let (line, column) = (index / COLUMNS, index % COLUMNS);
                    let gap = if top > 0 && index >= top {
                        RULE_GAP
                    } else {
                        0.0
                    };
                    let area = rect(
                        GRID_PAD + column as f32 * CELL_W,
                        y + line as f32 * CELL_H + gap,
                        CELL_W,
                        CELL_H,
                    );
                    slots.push((Slot::Cell(index), area));
                }
                y += items.len().div_ceil(COLUMNS) as f32 * CELL_H;
                if top > 0 {
                    y += RULE_GAP;
                }
                if items.is_empty() {
                    message = if empty {
                        text.loading_apps
                    } else {
                        text.no_apps
                    }
                    .to_owned();
                }
            }
            (Mode::Actions, _) => {
                items = if empty {
                    self.actions.borrow().clone()
                } else {
                    self.found.borrow().clone()
                };
                for index in 0..items.len() {
                    if empty && (index == 0 || items[index].detail != items[index - 1].detail) {
                        slots.push((Slot::Head, rect(PAD, y, width, HEAD)));
                        y += HEAD;
                    }
                    slots.push((Slot::Row(index), rect(PAD, y, width, ROW)));
                    y += ROW;
                }
                if items.is_empty() {
                    message = text.no_actions.to_owned();
                }
            }
            (Mode::Files, true) => {
                let in_dialog = self.active_dialog.borrow().is_some();
                let mut open_seen = std::collections::HashSet::new();
                if in_dialog {
                    let open_folders: Vec<Candidate> = self
                        .explorer_folders
                        .borrow()
                        .iter()
                        .filter(|item| allowed(item))
                        .cloned()
                        .collect();
                    if !open_folders.is_empty() {
                        slots.push((Slot::OpenHead, rect(PAD, y, width, HEAD)));
                        y += HEAD;
                        for folder in open_folders {
                            open_seen.insert(folder.target.to_string_lossy().to_lowercase());
                            let index = items.len();
                            items.push(folder);
                            slots.push((Slot::Row(index), rect(PAD, y, width, ROW)));
                            y += ROW;
                        }
                    }
                }
                let mut recent_items = Vec::new();
                match self.recent.borrow().as_ref() {
                    Some((_, recent)) => {
                        recent_items = recent
                            .iter()
                            .filter(|item| {
                                allowed(item)
                                    && !open_seen
                                        .contains(&item.target.to_string_lossy().to_lowercase())
                            })
                            .cloned()
                            .collect();
                        if items.is_empty() && recent_items.is_empty() {
                            message = text.no_recent.to_owned();
                        }
                    }
                    None => {
                        if items.is_empty() {
                            message = text.loading_recent.to_owned();
                        }
                    }
                }
                if !recent_items.is_empty() {
                    slots.push((Slot::Head, rect(PAD, y, width, HEAD)));
                    y += HEAD;
                    for item in recent_items {
                        let index = items.len();
                        items.push(item);
                        slots.push((Slot::Row(index), rect(PAD, y, width, ROW)));
                        y += ROW;
                    }
                }
            }
            _ => {
                let query = self.items_query.borrow().clone();
                let found = self.found.borrow();
                let mut pinned = Vec::new();
                let filtered = filters::has_filter(&query);
                let keywords = filters::keywords(&query);
                if chip.is_none() && !filtered {
                    if mode == Mode::Search
                        && let Some(answer) = calc::candidate(&query, lang)
                    {
                        pinned.push(answer.target.clone());
                        items.push(answer);
                    }
                    if let Some(direct) = direct_path_candidate(&query) {
                        pinned.push(direct.target.clone());
                        items.push(direct);
                    } else if mode == Mode::Search
                        && let Some(direct) = web::direct_candidate(&query, lang)
                    {
                        pinned.push(direct.target.clone());
                        items.push(direct);
                    } else if mode == Mode::Search
                        && let Some(site) =
                            web::site_candidate_with(&query, lang, &self.custom_sites.borrow())
                    {
                        pinned.push(site.target.clone());
                        items.push(site);
                    }
                }
                let best = found
                    .first()
                    .filter(|item| allowed(item) && !pinned.contains(&item.target))
                    .cloned();
                items.extend(best);
                for (category, limit) in GROUPS {
                    items.extend(
                        found
                            .iter()
                            .skip(1)
                            .filter(|item| {
                                Category::of(item) == category
                                    && allowed(item)
                                    && !pinned.contains(&item.target)
                            })
                            .take(limit)
                            .cloned(),
                    );
                }
                if items.is_empty()
                    && !unavailable
                    && chip.is_none()
                    && !content::is_content_query(&query)
                    && !dict::is_dict_query(&query)
                    && keywords.chars().count() >= 2
                    && calc::evaluate(&query).is_none()
                    && direct_path_candidate(&query).is_none()
                    && web::direct_candidate(&query, lang).is_none()
                {
                    items.push(Candidate {
                        name: format_content_action(lang, &keywords),
                        detail: text.content_action_detail.to_owned(),
                        kind: Kind::Action,
                        target: OsString::from(content::content_action_target(&keywords)),
                        shell_item: None,
                        keywords: "",
                    });
                }
                for index in 0..items.len() {
                    slots.push((Slot::Row(index), rect(PAD, y, width, ROW)));
                    y += ROW;
                }
                if self.web_eligible(&query) {
                    let suggestions = if *self.web_query.borrow() == query {
                        self.web_suggestions.borrow().clone()
                    } else {
                        Vec::new()
                    };
                    let web_items = web::candidates(&query, &suggestions, lang);
                    if !web_items.is_empty() {
                        slots.push((Slot::Head, rect(PAD, y, width, HEAD)));
                        y += HEAD;
                        let start = items.len();
                        items.extend(web_items);
                        for index in start..items.len() {
                            slots.push((Slot::Row(index), rect(PAD, y, width, ROW)));
                            y += ROW;
                        }
                    }
                }
                if items.is_empty() {
                    message = if let Some(cq) = content::ContentQuery::parse(&query) {
                        if !cq.ready() {
                            text.content_hint
                        } else {
                            text.no_results
                        }
                    } else if let Some(dq) = dict::DictQuery::parse(&query) {
                        if !dq.ready() {
                            text.dict_hint
                        } else if self.dict_loading.get() {
                            text.dict_loading
                        } else if !self.settings.borrow().dictionary {
                            text.dict_disabled
                        } else {
                            text.no_results
                        }
                    } else if unavailable && (chip.is_some() || found.is_empty()) {
                        text.service_unavailable
                    } else {
                        text.no_results
                    }
                    .to_owned();
                }
            }
        }
        if slots.is_empty() {
            slots.push((Slot::Note, rect(PAD, y, width, ROW)));
            y += ROW;
        }
        let first = slots.iter().position(|(slot, _)| slot.selectable());
        let selected = previous
            .and_then(|target| {
                slots.iter().position(|(slot, _)| {
                    matches!(slot, Slot::Row(i) | Slot::Cell(i) if items[*i].target == target)
                })
            })
            .or(first)
            .unwrap_or(0);
        self.items.replace(items);
        self.slots.replace(slots);
        self.pressed
            .borrow_mut()
            .retain(|(press, _)| !matches!(press, Press::Slot(_)));
        if matches!(self.held.get(), Some(Press::Slot(_))) {
            self.held.set(None);
        }
        self.content.set(y + LIST_PAD_BOTTOM);
        self.message.replace(message);
        self.selected.set(selected);
        if Some(selected) == first {
            self.scroll.set(0.0);
        }
        self.reveal_selection();
        self.panel_opened();
        self.animate();
        self.invalidate();
    }

    fn item_at(&self, index: usize) -> Option<Candidate> {
        match self.slots.borrow().get(index)?.0 {
            Slot::Row(item) | Slot::Cell(item) => self.items.borrow().get(item).cloned(),
            _ => None,
        }
    }

    fn slot(&self, index: usize) -> Option<(Slot, D2D_RECT_F)> {
        self.slots.borrow().get(index).copied()
    }

    fn has_chips(&self) -> bool {
        match self.mode.get() {
            Mode::Files => true,
            Mode::Apps | Mode::Actions => false,
            Mode::Search => {
                let q = self.items_query.borrow();
                !q.is_empty() && !dict::is_dict_query(&q)
            }
        }
    }

    fn list_top(&self) -> f32 {
        if self.has_chips() {
            PANEL_TOP + 52.0
        } else {
            BAR + 1.0 + GAP
        }
    }

    fn content_height(&self) -> f32 {
        self.content.get()
    }

    fn sheet_bottom(&self) -> f32 {
        let bottom = self.panel_bottom();
        self.sheet
            .get()
            .map_or(bottom, |sheet| sheet.x.clamp(PANEL_TOP + 1.0, HEIGHT))
    }

    fn panel_bottom(&self) -> f32 {
        let top = self.list_top();
        top + (LIST_MAX - (top - BAR - 1.0)).min(self.content_height())
    }

    fn list_height(&self) -> f32 {
        self.panel_bottom() - self.list_top()
    }

    fn highlight_visible(&self) -> bool {
        match self.slot(self.selected.get()).map(|(slot, _)| slot) {
            Some(Slot::Mode(_)) => self.pointing.get(),
            Some(Slot::Cell(_)) => self.pointing.get() || !self.items_query.borrow().is_empty(),
            Some(Slot::Row(_)) => true,
            _ => false,
        }
    }

    fn reveal_selection(&self) {
        let Some((slot, area)) = self.slot(self.selected.get()) else {
            return;
        };
        if !slot.selectable() {
            return;
        }
        let list = self.list_height();
        let mut scroll = self.scroll.get();
        if area.bottom - scroll > list - 6.0 {
            scroll = area.bottom - list + 6.0;
        }
        if area.top - scroll < 4.0 {
            scroll = (area.top - 4.0).max(0.0);
        }
        self.scroll.set(scroll.max(0.0));
    }

    fn select(&self, index: usize) {
        if !self.slot(index).is_some_and(|(slot, _)| slot.selectable()) {
            return;
        }
        if index != self.selected.get() {
            self.selected.set(index);
            self.reveal_selection();
            self.animate();
        } else if self.highlight.get().is_none() {
            self.animate();
        }
    }

    fn point(&self) -> bool {
        let hidden = !self.highlight_visible();
        self.pointing.set(true);
        if hidden && self.highlight_visible() {
            self.animate();
            return true;
        }
        false
    }

    fn vertical(&self, down: bool) {
        self.clear_field_selection();
        if self.point() {
            return;
        }
        let current = self.selected.get();
        if let Some((Slot::Cell(index), _)) = self.slot(current) {
            let count = self.items.borrow().len();
            let target = if down {
                if index + COLUMNS < count {
                    Some(index + COLUMNS)
                } else if index / COLUMNS < (count - 1) / COLUMNS {
                    Some(count - 1)
                } else {
                    None
                }
            } else {
                index.checked_sub(COLUMNS)
            };
            if let Some(target) = target {
                self.select(current + target - index);
            }
            return;
        }
        let slots = self.slots.borrow();
        let next = if down {
            (current + 1..slots.len()).find(|&index| slots[index].0.selectable())
        } else {
            (0..current)
                .rev()
                .find(|&index| slots[index].0.selectable())
        };
        drop(slots);
        if let Some(next) = next {
            self.select(next);
        }
    }

    fn in_grid(&self) -> bool {
        matches!(self.slot(self.selected.get()), Some((Slot::Cell(_), _)))
    }

    fn horizontal(&self, right: bool) {
        if self.point() {
            return;
        }
        let current = self.selected.get();
        let next = if right {
            current + 1
        } else {
            current.wrapping_sub(1)
        };
        if matches!(self.slot(next), Some((Slot::Cell(_), _))) {
            self.select(next);
        }
    }

    fn step(&self) -> StepResult {
        let now = Instant::now();
        let dt = (now - self.last_frame.get()).as_secs_f32().clamp(0.0, 0.05);
        self.last_frame.set(now);
        let mut full_dirty = false;
        let mut list_dirty = false;
        let mut scroll_dirty = false;
        let still = self.still.get();
        match self.slot(self.selected.get()) {
            Some((slot, area)) if self.highlight_visible() => {
                let target = slot.highlight(area);
                let current = self.highlight.get().unwrap_or(target);
                let speed = self.highlight_speed.get();
                let mut edges = [
                    (current.left, target.left),
                    (current.top, target.top),
                    (current.right, target.right),
                    (current.bottom, target.bottom),
                ]
                .map(|(x, target)| (Spring { x, v: 0.0 }, target));
                let mut edge_moving = false;
                for (index, (spring, target)) in edges.iter_mut().enumerate() {
                    spring.v = speed[index];
                    edge_moving |= spring.toward_within(*target, PILL, dt, still, 0.35, 8.0);
                }
                self.highlight_speed.set(edges.map(|(spring, _)| spring.v));
                let mut lens = self.lens_alpha.get();
                let prev_lens = lens;
                let lens_moving = lens.toward_within(1.0, GLIDE, dt, still, 0.015, 0.15);
                self.lens_alpha.set(lens);
                let [left, top, right, bottom] = edges.map(|(spring, _)| spring.x);
                let next = D2D_RECT_F {
                    left,
                    top,
                    right,
                    bottom,
                };
                if edge_moving
                    || lens_moving
                    || prev_lens != lens
                    || self.highlight.get() != Some(next)
                {
                    list_dirty = true;
                }
                self.highlight.set(Some(next));
            }
            _ => {
                if self.highlight.replace(None).is_some() {
                    list_dirty = true;
                }
                self.highlight_speed.set([0.0; 4]);
                self.lens_alpha.set(Spring::at(0.0));
            }
        }
        let mut scroll = Spring {
            x: self.scroll_now.get(),
            v: self.scroll_speed.get(),
        };
        let scroll_moving = scroll.toward_within(self.scroll.get(), SCROLL, dt, still, 0.35, 6.0);
        if scroll_moving || (scroll.x - self.scroll_now.get()).abs() > 1e-4 {
            scroll_dirty = true;
            list_dirty = true;
        }
        self.scroll_now.set(scroll.x);
        self.scroll_speed.set(scroll.v);
        let (gear_dirty, chips_dirty, slot_dirty) = self.step_touch(dt, still);
        list_dirty |= slot_dirty;
        full_dirty |= chips_dirty;
        let next_alpha = self.panel_alpha();
        if (next_alpha - self.last_panel_alpha.get()).abs() > 1e-4 {
            full_dirty = true;
        }
        let fading_in = self.panel_in.get().is_some() && next_alpha < 1.0;
        if fading_in {
            full_dirty = true;
        }
        if self.panel_visible() && next_alpha > 0.0 {
            let target = self.panel_bottom();
            let prev_sheet = self.sheet.get();
            let mut sheet = prev_sheet.unwrap_or_else(|| {
                self.melt.set(Spring::at(BUD_MELT));
                Spring::at((PANEL_TOP + BUD).min(target))
            });
            let sheet_moving = sheet.toward_within(target, GROW, dt, still, 0.5, 10.0);
            self.sheet.set(Some(sheet));
            let prev_melt = self.melt.get();
            let mut melt = prev_melt;
            let melt_moving = melt.toward_within(MELT, SETTLE, dt, still, 0.35, 8.0);
            self.melt.set(melt);
            if sheet_moving || melt_moving || prev_sheet != Some(sheet) || prev_melt != melt {
                full_dirty = true;
            }
        } else if self.sheet.replace(None).is_some() {
            full_dirty = true;
        }
        let dirty = if full_dirty || (gear_dirty && list_dirty) {
            Some(Dirty::Full)
        } else if gear_dirty {
            Some(Dirty::Gear)
        } else if list_dirty {
            Some(Dirty::List {
                pill_only: !scroll_dirty,
            })
        } else {
            None
        };
        let mut moving = dirty.is_some();
        match self.presence.get() {
            Presence::Opening(at) => {
                if at.elapsed() >= Duration::from_millis(ARRIVE_MS) {
                    self.presence.set(Presence::Open);
                } else {
                    moving = true;
                }
            }
            Presence::Closing(at) => {
                if at.elapsed() >= Duration::from_millis(100) {
                    self.presence.set(Presence::Hidden);
                    unsafe { ShowWindow(self.hwnd.get(), SW_HIDE) };
                    self.suspend_backdrop();
                    return StepResult {
                        moving: false,
                        dirty: None,
                    };
                }
                moving = true;
            }
            _ => {}
        }
        StepResult { moving, dirty }
    }

    fn update_presence(&self) {
        if self.dragging.get() {
            return;
        }
        let scale = self.scale();
        let (fade, zoom) = self.presence();
        if let Some(scene) = self.scene.borrow().as_ref() {
            let _ = scene.set_presence(
                fade,
                zoom,
                Vector2 {
                    X: (SHADOW_PAD + WIDTH / 2.0) * scale,
                    Y: (SHADOW_PAD + BAR / 2.0) * scale,
                },
            );
        }
    }

    fn step_touch(&self, dt: f32, still: bool) -> (bool, bool, bool) {
        let mut gear_dirty = false;
        let mut chips_dirty = false;
        let mut slot_dirty = false;
        let mut gear = self.gear.get();
        let prev_gear = gear;
        let target = if self.settings_hover.get() { 1.0 } else { 0.0 };
        let gear_moving = gear.toward_within(target, HOVER, dt, still, 0.01, 0.15);
        if gear_moving || prev_gear != gear {
            gear_dirty = true;
        }
        self.gear.set(gear);
        let held = self.held.get();
        let mut pressed = self.pressed.borrow_mut();
        if let Some(press) = held
            && !pressed.iter().any(|(id, _)| *id == press)
        {
            pressed.push((press, Spring::at(0.0)));
        }
        for (id, spring) in pressed.iter_mut() {
            let prev = *spring;
            let (target, motion) = if held == Some(*id) {
                (1.0, HOVER)
            } else {
                (0.0, BOUNCE)
            };
            let active = spring.toward_within(target, motion, dt, still, 0.008, 0.12);
            if active || prev != *spring {
                match id {
                    Press::Gear => gear_dirty = true,
                    Press::Chip(_) => chips_dirty = true,
                    Press::Slot(_) => slot_dirty = true,
                }
            }
        }
        pressed.retain(|(id, spring)| held == Some(*id) || spring.x != 0.0 || spring.v != 0.0);
        drop(pressed);
        let mut morph = self.morph.get();
        let prev_morph = (morph.left, morph.right, morph.alpha);
        let target = if self.has_chips() {
            self.chip
                .get()
                .and_then(|index| self.fonts.borrow().chip_areas.get(index).copied())
        } else {
            None
        };
        let mut morph_moving = false;
        match target {
            Some(area) => {
                if morph.alpha.x < 0.05 || still {
                    morph.left = Spring::at(area.left);
                    morph.right = Spring::at(area.right);
                }
                morph_moving |= morph
                    .left
                    .toward_within(area.left, PILL, dt, still, 0.35, 8.0);
                morph_moving |= morph
                    .right
                    .toward_within(area.right, PILL, dt, still, 0.35, 8.0);
                morph_moving |= morph
                    .alpha
                    .toward_within(1.0, GLIDE, dt, still, 0.015, 0.15);
            }
            None => {
                morph_moving |= morph
                    .alpha
                    .toward_within(0.0, GLIDE, dt, still, 0.015, 0.15);
            }
        }
        if morph_moving || prev_morph != (morph.left, morph.right, morph.alpha) {
            chips_dirty = true;
        }
        self.morph.set(morph);
        (gear_dirty, chips_dirty, slot_dirty)
    }

    fn press_scale(&self, press: Press) -> f32 {
        let depth = self
            .pressed
            .borrow()
            .iter()
            .find(|(id, _)| *id == press)
            .map_or(0.0, |(_, spring)| spring.x.clamp(-1.5, 1.2));
        1.0 - (1.0 - PRESS_SCALE) * depth
    }

    fn hold(&self, press: Press) {
        self.held.set(Some(press));
        let hwnd = self.hwnd.get();
        if unsafe { GetCapture() } != hwnd {
            unsafe { SetCapture(hwnd) };
        }
        self.animate();
    }

    fn drop_press(&self) {
        if self.held.take().is_some()
            && matches!(self.presence.get(), Presence::Open | Presence::Opening(_))
        {
            self.animate();
        }
    }

    fn settle_press(&self) {
        if matches!(self.presence.get(), Presence::Open | Presence::Opening(_)) {
            return;
        }
        self.held.set(None);
        if self.pending_drag.borrow().is_none() && unsafe { GetCapture() } == self.hwnd.get() {
            unsafe { ReleaseCapture() };
        }
    }

    fn clear_touch(&self) {
        self.held.set(None);
        self.pressed.borrow_mut().clear();
        self.gear.set(Spring::at(0.0));
    }

    fn presence(&self) -> (f32, f32) {
        match self.presence.get() {
            Presence::Hidden => (0.0, 0.98),
            Presence::Open => (1.0, 1.0),
            Presence::Opening(at) => {
                let t = at.elapsed().as_secs_f32();
                let fade = 1.0 - (1.0 - (t / 0.09).min(1.0)).powi(3);
                if self.still.get() {
                    (fade, 1.0)
                } else {
                    (fade, ARRIVE.settle(ARRIVE_ZOOM, 1.0, t).min(1.0))
                }
            }
            Presence::Closing(at) => {
                let u = (at.elapsed().as_secs_f32() / 0.10).min(1.0);
                (1.0 - out_expo(u), 0.98 + 0.02 * (1.0 - u))
            }
        }
    }

    fn completion(&self) -> Option<String> {
        let field = self.field.borrow();
        if field.text.is_empty()
            || !field.composition.is_empty()
            || field.start != field.end
            || field.end != field.text.len()
        {
            return None;
        }
        let query = String::from_utf16_lossy(&field.text);
        if *self.items_query.borrow() != query.trim() {
            return None;
        }
        let item = self.item_at(self.selected.get())?;
        if item.kind.is_link() || item.kind == Kind::Calc {
            return None;
        }
        let name = item.name;
        let typed = query.chars().count();
        let matches = name
            .chars()
            .zip(query.chars())
            .take_while(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
            .count();
        (matches == typed && name.chars().count() > typed)
            .then(|| name.chars().skip(typed).collect())
    }

    fn delete_word(&self) {
        let edit = self.edit.get();
        self.sync_field();
        let (text, start, end) = {
            let field = self.field.borrow();
            (field.text.clone(), field.start, field.end)
        };
        let from = if start != end {
            start.min(end)
        } else {
            word_start(&text, start)
        };
        let to = start.max(end);
        if from == to {
            return;
        }
        let empty = wide("");
        unsafe {
            SendMessageW(edit, EM_SETSEL, from, to as LPARAM);
            SendMessageW(edit, EM_REPLACESEL, 1, empty.as_ptr() as LPARAM);
        }
        self.sync_field();
    }

    fn handle_key(&self, message: &MSG) -> bool {
        if message.message == WM_CHAR && message.hwnd == self.edit.get() && message.wParam == 0x7f {
            return true;
        }
        if message.message != WM_KEYDOWN || message.hwnd != self.edit.get() {
            return false;
        }
        preview::hide();
        let key = message.wParam as u16;
        if matches!(key, VK_DOWN | VK_UP | VK_RETURN | VK_ESCAPE | VK_TAB)
            && composing(self.edit.get())
        {
            return false;
        }
        let control = unsafe { GetKeyState(VK_CONTROL as i32) } < 0
            && unsafe { GetKeyState(VK_MENU as i32) } >= 0;
        let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
        match key {
            VK_BACK if control && !composing(self.edit.get()) => self.delete_word(),
            VK_BACK
                if !control
                    && !composing(self.edit.get())
                    && self.field.borrow().text.is_empty()
                    && self.has_dialog() =>
            {
                self.leave_dialog();
            }
            0x31..=0x34 if control => self.set_mode((key - 0x31) as usize),
            VK_OEM_COMMA if control => self.open_settings(false),
            0x43 if control && shift => {
                if self.highlight_visible() {
                    self.copy_path(self.selected.get());
                }
            }
            0x43 if control && !shift => {
                let has_selection = self.field_has_selection();
                match ctrl_c_action(has_selection, self.auto_selected.get()) {
                    CopyAction::Item => {
                        if self.highlight_visible() {
                            self.copy_item(self.selected.get());
                        }
                    }
                    CopyAction::SelectedText => return false,
                }
            }
            VK_APPS => {
                if self.highlight_visible() {
                    self.item_menu(self.selected.get(), None);
                }
            }
            VK_F10 if shift => {
                if self.highlight_visible() {
                    self.item_menu(self.selected.get(), None);
                }
            }
            VK_DOWN => self.vertical(true),
            VK_UP => self.vertical(false),
            VK_LEFT | VK_RIGHT if self.in_grid() && self.items_query.borrow().is_empty() => {
                self.horizontal(key == VK_RIGHT)
            }
            VK_RETURN => {
                if self.highlight_visible() {
                    if control && shift {
                        self.run_as_admin(self.selected.get());
                    } else if control {
                        self.reveal_in_explorer(self.selected.get());
                    } else {
                        self.open(self.selected.get());
                    }
                }
            }
            VK_ESCAPE => {
                let has_text = !self.field.borrow().text.is_empty();
                if has_text {
                    unsafe { SetWindowTextW(self.edit.get(), wide("").as_ptr()) };
                } else if let Some(dlg) = self.current_dialog() {
                    self.hide();
                    dialog::focus_dialog(&dlg);
                } else if self.mode.get() != Mode::Search {
                    self.enter(Mode::Search);
                } else {
                    self.hide();
                }
            }
            VK_TAB => {
                if let Some(rest) = self.completion() {
                    let text = self.query() + &rest;
                    unsafe {
                        SetWindowTextW(self.edit.get(), wide(&text).as_ptr());
                        SendMessageW(self.edit.get(), EM_SETSEL, usize::MAX >> 1, -1);
                    }
                    self.sync_field();
                }
            }
            _ => return false,
        }
        true
    }

    fn open(&self, index: usize) {
        preview::hide();
        match self.slot(index) {
            Some((Slot::Mode(mode), _)) => self.set_mode(mode),
            Some((Slot::Row(_) | Slot::Cell(_), _)) => {
                if self.searching.get() {
                    return;
                }
                let Some(item) = self.item_at(index) else {
                    return;
                };
                if let Some(term) = content::parse_content_action(&item.target.to_string_lossy()) {
                    let next = format!("in: {term}");
                    unsafe {
                        SetWindowTextW(self.edit.get(), wide(&next).as_ptr());
                        SendMessageW(self.edit.get(), EM_SETSEL, usize::MAX >> 1, -1);
                    }
                    self.sync_field();
                    return;
                }
                let query = filters::keywords(&self.items_query.borrow());
                if let Some(dlg) = self.current_dialog()
                    && matches!(item.kind, Kind::File | Kind::Directory)
                    && let Some(path) = launcher::file_location(&item)
                {
                    if !query.trim().is_empty() {
                        self.learned.borrow_mut().add(&query, &item.target);
                        let target = item.target.clone();
                        thread::spawn(move || usage::record_learned(&query, &target));
                    }
                    let is_dir = item.kind == Kind::Directory;
                    self.hide_immediately();
                    dialog::focus_dialog(&dlg);
                    thread::spawn(move || {
                        dialog::apply(&dlg, &path, is_dir, false);
                    });
                    return;
                }
                let confirm_actions = self.settings.borrow().confirm_actions;
                if open_target(self.hwnd.get(), &item, self.lang.get(), confirm_actions) {
                    if item.kind == Kind::Application {
                        let target = item.target.clone();
                        thread::spawn(move || usage::record(&target));
                    }
                    if !item.kind.is_link()
                        && !matches!(item.kind, Kind::Calc | Kind::Dict)
                        && !query.trim().is_empty()
                    {
                        self.learned.borrow_mut().add(&query, &item.target);
                        let target = item.target.clone();
                        thread::spawn(move || usage::record_learned(&query, &target));
                    }
                    self.hide();
                } else {
                    self.message
                        .replace(strings(self.lang.get()).open_failed.to_owned());
                    self.invalidate();
                }
            }
            _ => {}
        }
    }

    fn reveal_in_explorer(&self, index: usize) {
        if self.searching.get() {
            return;
        }
        let Some(item) = self.item_at(index) else {
            return;
        };
        let Some(path) = launcher::file_location(&item) else {
            return;
        };
        if let Some(dlg) = self.current_dialog()
            && matches!(item.kind, Kind::File | Kind::Directory)
        {
            let query = filters::keywords(&self.items_query.borrow());
            if !query.trim().is_empty() {
                self.learned.borrow_mut().add(&query, &item.target);
                let target = item.target.clone();
                thread::spawn(move || usage::record_learned(&query, &target));
            }
            let is_dir = item.kind == Kind::Directory;
            self.hide_immediately();
            dialog::focus_dialog(&dlg);
            thread::spawn(move || {
                dialog::apply(&dlg, &path, is_dir, true);
            });
            return;
        }
        if reveal_target(self.hwnd.get(), &path) {
            self.hide();
        }
    }

    fn field_has_selection(&self) -> bool {
        self.sync_field();
        let field = self.field.borrow();
        field.start != field.end
    }

    fn clear_field_selection(&self) {
        if !self.field_has_selection() {
            return;
        }
        let end = self.field.borrow().end;
        unsafe {
            SendMessageW(self.edit.get(), EM_SETSEL, end, end as LPARAM);
        }
        self.sync_field();
    }

    fn copy_item(&self, index: usize) {
        if self.searching.get() {
            return;
        }
        let Some(item) = self.item_at(index) else {
            return;
        };
        let hwnd = self.hwnd.get();
        let copied = match item.kind {
            Kind::File | Kind::Directory => launcher::file_location(&item)
                .is_some_and(|path| copy_files_to_clipboard(hwnd, &[path.as_path()])),
            Kind::Calc | Kind::Dict | Kind::Web | Kind::Bookmark => {
                copy_to_clipboard(hwnd, &item.target.to_string_lossy())
            }
            Kind::Application | Kind::Action => false,
        };
        if copied {
            self.hide();
        }
    }

    fn copy_path(&self, index: usize) {
        if self.searching.get() {
            return;
        }
        let Some(item) = self.item_at(index) else {
            return;
        };
        let text = match item.kind {
            Kind::Calc | Kind::Dict | Kind::Web | Kind::Bookmark => {
                Some(item.target.to_string_lossy().into_owned())
            }
            _ => launcher::file_location(&item).map(|path| path.to_string_lossy().into_owned()),
        };
        if let Some(text) = text
            && copy_to_clipboard(self.hwnd.get(), &text)
        {
            self.hide();
        }
    }

    fn run_as_admin(&self, index: usize) {
        if self.searching.get() {
            return;
        }
        let Some(item) = self.item_at(index) else {
            return;
        };
        let Some(path) = launcher::file_location(&item) else {
            return;
        };
        if can_run_as_admin(&item, Some(&path)) && shell_verb(&path, "runas", false) {
            self.hide();
        }
    }

    fn pin_to_quick_access(&self, index: usize) {
        if self.searching.get() {
            return;
        }
        let Some(item) = self.item_at(index) else {
            return;
        };
        let Some(path) = launcher::file_location(&item) else {
            return;
        };
        if path.is_dir() && shell_verb(&path, "pintohome", true) {
            self.hide();
        }
    }

    fn open_properties(&self, index: usize) {
        if self.searching.get() {
            return;
        }
        let Some(item) = self.item_at(index) else {
            return;
        };
        let Some(path) = launcher::file_location(&item) else {
            return;
        };
        if shell_verb(&path, "properties", true) {
            self.hide();
        }
    }

    fn right_press(&self, position: (i32, i32)) {
        preview::hide();
        if let Some(index) = self.row_at(position)
            && self.item_at(index).is_some()
        {
            self.pointing.set(true);
            self.select(index);
            self.render();
        }
    }

    fn right_click(&self, position: (i32, i32)) {
        let Some(index) = self.row_at(position) else {
            return;
        };
        if self.item_at(index).is_none() {
            return;
        }
        self.pointing.set(true);
        self.select(index);
        let mut cursor = POINT::default();
        unsafe { GetCursorPos(&mut cursor) };
        self.item_menu(index, Some((cursor.x, cursor.y)));
    }

    fn menu_anchor(&self, index: usize) -> (i32, i32) {
        let mut anchor = POINT {
            x: self.px(SHADOW_PAD + WIDTH / 2.0),
            y: self.px(SHADOW_PAD + self.list_top() + ROW),
        };
        if let Some((_, area)) = self.slot(index) {
            anchor.x = self.px(SHADOW_PAD + (area.left + 120.0).min(area.right - 20.0));
            anchor.y =
                self.px(SHADOW_PAD + self.list_top() + area.bottom - self.scroll_now.get() - 8.0);
        }
        unsafe { ClientToScreen(self.hwnd.get(), &mut anchor) };
        (anchor.x, anchor.y)
    }

    fn item_menu(&self, index: usize, at: Option<(i32, i32)>) {
        if self.searching.get() {
            return;
        }
        let Some(item) = self.item_at(index) else {
            return;
        };
        let hwnd = self.hwnd.get();
        let location = launcher::file_location(&item);
        let text = strings(self.lang.get());
        let open_label = match item.kind {
            Kind::Calc | Kind::Dict => text.menu_copy_result,
            Kind::Web | Kind::Bookmark => text.menu_open_browser,
            _ => text.menu_open,
        };
        let copy_label = if item.kind.is_link() {
            text.menu_copy_url
        } else {
            text.menu_copy_path
        };
        let mut entries = vec![crate::menu::Entry::item(ITEM_OPEN, open_label)];
        if location.is_some() {
            entries.push(crate::menu::Entry::item(ITEM_REVEAL, text.menu_reveal));
        }
        if location.is_some() && matches!(item.kind, Kind::File | Kind::Directory) {
            entries.push(crate::menu::Entry::item(ITEM_COPY, text.menu_copy_file));
        }
        if location.is_some() || item.kind.is_link() {
            entries.push(crate::menu::Entry::item(ITEM_COPY_PATH, copy_label));
        }
        if can_run_as_admin(&item, location.as_deref()) {
            entries.push(crate::menu::Entry::item(ITEM_ADMIN, text.menu_run_admin));
        }
        if location.as_deref().is_some_and(|path| path.is_dir()) {
            entries.push(crate::menu::Entry::item(
                ITEM_PIN_QUICK_ACCESS,
                text.menu_pin_quick,
            ));
        }
        if location.is_some() {
            entries.push(crate::menu::Entry::separator());
            entries.push(crate::menu::Entry::item(
                ITEM_PROPERTIES,
                text.menu_properties,
            ));
        }
        let (x, y) = at.unwrap_or_else(|| self.menu_anchor(index));
        self.menu_open.set(true);
        let chosen = crate::menu::show(
            hwnd,
            entries,
            crate::menu::Options {
                x,
                y,
                right_align: false,
                dark: Some(self.theme.get().dark),
                initial_hover: at.is_none(),
                anchor: None,
            },
        );
        self.menu_open.set(false);
        match chosen {
            ITEM_OPEN => self.open(index),
            ITEM_REVEAL => self.reveal_in_explorer(index),
            ITEM_COPY => self.copy_item(index),
            ITEM_COPY_PATH => self.copy_path(index),
            ITEM_ADMIN => self.run_as_admin(index),
            ITEM_PIN_QUICK_ACCESS => self.pin_to_quick_access(index),
            ITEM_PROPERTIES => self.open_properties(index),
            _ => {
                if unsafe { GetForegroundWindow() } != hwnd && self.trace.borrow().is_none() {
                    self.hide();
                } else {
                    unsafe { SetFocus(self.edit.get()) };
                }
            }
        }
    }

    fn row_at(&self, position: (i32, i32)) -> Option<usize> {
        if !self.panel_visible() {
            return None;
        }
        let (x, y) = self.dip(position);
        let top = self.list_top();
        if y < top || y >= self.panel_bottom() {
            return None;
        }
        let y = y - top + self.scroll_now.get();
        self.slots.borrow().iter().position(|(slot, area)| {
            slot.selectable()
                && x >= area.left
                && x < area.right
                && y >= area.top
                && y < area.bottom
        })
    }

    fn settings_button_visible(&self) -> bool {
        let field = self.field.borrow();
        field.text.is_empty() && field.composition.is_empty()
    }

    fn on_settings_button(&self, x: f32, y: f32) -> bool {
        if !self.settings_button_visible() {
            return false;
        }
        let dx = x - (WIDTH - 38.0);
        let dy = y - (BAR / 2.0);
        dx * dx + dy * dy <= 17.0 * 17.0
    }

    fn cancel_pending_drag(&self) {
        if self.pending_drag.borrow_mut().take().is_some()
            && unsafe { GetCapture() } == self.hwnd.get()
        {
            unsafe { ReleaseCapture() };
        }
    }

    fn begin_drag(&self, path: &Path) {
        let icon_px = (64.0 * self.scale()).round() as i32;
        let Ok(data) = drag::file_data_object(path, icon_px) else {
            return;
        };
        let query = filters::keywords(&self.items_query.borrow());
        self.dragging.set(true);
        self.conceal_for_drag();
        let outcome = drag::run_drag(&data);
        self.dragging.set(false);
        self.hide_immediately();
        if matches!(outcome, Ok(drag::DragOutcome::Dropped)) && !query.trim().is_empty() {
            let target = path.as_os_str().to_os_string();
            self.learned.borrow_mut().add(&query, &target);
            thread::spawn(move || usage::record_learned(&query, &target));
        }
    }

    fn hover(&self, position: (i32, i32)) {
        let pending = self.pending_drag.borrow().clone();
        if let Some(pending) = pending {
            let dpi = self.dpi.get();
            let threshold = unsafe {
                (
                    GetSystemMetricsForDpi(SM_CXDRAG, dpi).max(6),
                    GetSystemMetricsForDpi(SM_CYDRAG, dpi).max(6),
                )
            };
            if drag::exceeds_threshold(pending.start, position, threshold) {
                self.cancel_pending_drag();
                self.begin_drag(&pending.path);
            }
            return;
        }
        if self.mouse.replace(position) == position {
            return;
        }
        let (x, y) = self.dip(position);
        let over_settings = self.on_settings_button(x, y);
        if self.settings_hover.replace(over_settings) != over_settings {
            self.animate();
        }
        let row = self.row_at(position);
        if let Some(index) = row {
            self.pointing.set(true);
            self.select(index);
        }
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.hwnd.get(),
            dwHoverTime: 0,
        };
        unsafe { TrackMouseEvent(&mut track) };
        self.preview_hover(row);
    }

    fn preview_hover(&self, index: Option<usize>) {
        let target = index.and_then(|index| {
            let (slot, area) = self.slot(index)?;
            if !matches!(slot, Slot::Row(_)) {
                return None;
            }
            let item = self.item_at(index)?;
            if item.kind != Kind::File {
                return None;
            }
            Some((drag::target_path(&item), area))
        });
        let Some((path, area)) = target else {
            preview::hide();
            return;
        };
        let scale = self.scale();
        let mut origin = POINT { x: 0, y: 0 };
        unsafe { ClientToScreen(self.hwnd.get(), &mut origin) };
        let x = |dip: f32| origin.x + ((dip + SHADOW_PAD) * scale).round() as i32;
        let y = |dip: f32| origin.y + ((dip + SHADOW_PAD) * scale).round() as i32;
        let top = self.list_top() + area.top - self.scroll_now.get();
        let anchor = preview::Anchor {
            row: RECT {
                left: x(area.left),
                top: y(top),
                right: x(area.right),
                bottom: y(top + area.bottom - area.top),
            },
            window: RECT {
                left: x(0.0),
                top: y(0.0),
                right: x(WIDTH),
                bottom: y(self.panel_bottom()),
            },
            dpi: self.dpi.get(),
            dark: self.theme.get().dark,
        };
        preview::hover(self.hwnd.get(), Some(path), anchor);
    }

    fn click(&self, position: (i32, i32)) {
        if let Some(index) = self.row_at(position) {
            self.hold(Press::Slot(index));
            if !self.searching.get()
                && !self.has_dialog()
                && let Some(path) = self
                    .item_at(index)
                    .and_then(|item| drag::draggable_path(&item))
            {
                self.select(index);
                self.pending_drag.replace(Some(PendingDrag {
                    index,
                    start: position,
                    path,
                }));
                if unsafe { GetCapture() } != self.hwnd.get() {
                    unsafe { SetCapture(self.hwnd.get()) };
                }
                return;
            }
            self.open(index);
            self.settle_press();
            return;
        }
        let (x, y) = self.dip(position);
        if let Some(pill) = self.dialog_pill_rect()
            && x >= pill.left
            && x <= pill.right
            && y >= pill.top
            && y <= pill.bottom
        {
            self.leave_dialog();
            return;
        }
        if self.on_settings_button(x, y) {
            self.hold(Press::Gear);
            self.settings_hover.set(false);
            self.open_settings(false);
            self.settle_press();
            return;
        }
        let chip =
            self.chip_rects.borrow().iter().position(|area| {
                x >= area.left && x < area.right && y >= area.top && y < area.bottom
            });
        if let Some(chip) = chip {
            self.hold(Press::Chip(chip));
            self.chip
                .set((self.chip.get() != Some(chip)).then_some(chip));
            self.scroll.set(0.0);
            self.scroll_now.set(0.0);
            self.scroll_speed.set(0.0);
            self.highlight.set(None);
            let query = self.items_query.borrow().clone();
            if self.web_eligible(&query) && *self.web_query.borrow() != query {
                self.schedule_web(self.generation.get(), &query);
            }
            self.arrange(self.unavailable.get());
            return;
        }
        if (0.0..=WIDTH).contains(&x) && (0.0..=BAR).contains(&y) {
            let edit = self.edit.get();
            unsafe {
                SetFocus(edit);
                SendMessageW(edit, EM_SETSEL, usize::MAX, -1);
                SetTimer(self.hwnd.get(), CARET_TIMER, 530, None);
            }
            self.caret_on.set(true);
            self.sync_field();
            self.render();
        } else if !(0.0..=WIDTH).contains(&x)
            || !self.panel_visible()
            || y > self.panel_bottom()
            || y < PANEL_TOP
        {
            self.hide();
        }
    }

    fn release(&self, position: (i32, i32)) {
        let was_held = self.held.take().is_some();
        if was_held {
            self.animate();
        }
        let Some(pending) = self.pending_drag.borrow_mut().take() else {
            if was_held && unsafe { GetCapture() } == self.hwnd.get() {
                unsafe { ReleaseCapture() };
            }
            return;
        };
        if unsafe { GetCapture() } == self.hwnd.get() {
            unsafe { ReleaseCapture() };
        }
        let same_item = self.row_at(position) == Some(pending.index)
            && self
                .item_at(pending.index)
                .and_then(|item| drag::draggable_path(&item))
                .is_some_and(|path| path == pending.path);
        if same_item {
            self.open(pending.index);
        }
    }

    fn wheel(&self, delta: i16) {
        preview::hide();
        let limit = (self.content_height() - self.list_height()).max(0.0);
        if limit <= 0.0 {
            return;
        }
        let scroll = (self.scroll.get() - delta as f32 / 120.0 * ROW).clamp(0.0, limit);
        if scroll != self.scroll.get() {
            self.scroll.set(scroll);
            self.animate();
        }
    }

    fn receive_icons(&self) {
        let channel = self.icon_channel.borrow();
        let Some((_, images)) = channel.as_ref() else {
            return;
        };
        let mut icons = self.icons.borrow_mut();
        for image in images.try_iter() {
            let key = image.key.clone();
            let icon = if image.width == 0 {
                Icon::Missing
            } else {
                Icon::Raw(image)
            };
            icons.insert(key, icon);
        }
        self.invalidate();
    }

    fn request_icon(&self, item: &Candidate) -> String {
        let (key, source) = icon_source(item);
        if key.starts_with("glyph:") {
            return key;
        }
        let mut icons = self.icons.borrow_mut();
        if !icons.contains_key(&key) {
            if icons.len() > 192 {
                icons.clear();
            }
            if let Some((requests, _)) = self.icon_channel.borrow().as_ref() {
                let _ = requests.send(Request {
                    key: key.clone(),
                    source,
                    size: (64.0 * self.scale()).ceil() as i32,
                });
                icons.insert(key.clone(), Icon::Loading);
            }
        }
        key
    }

    fn ensure_visible_icons(&self, scroll: f32, view: f32) {
        let slots = self.slots.borrow();
        let items = self.items.borrow();
        let mut slot_icons = self.slot_icons.borrow_mut();
        if slot_icons.len() != slots.len() {
            slot_icons.resize(slots.len(), None);
        }
        for (index, (slot, area)) in slots.iter().enumerate() {
            if area.bottom < scroll || area.top > scroll + view {
                continue;
            }
            if slot_icons[index].is_some() {
                continue;
            }
            if let Slot::Row(item) | Slot::Cell(item) = *slot {
                slot_icons[index] = Some(self.request_icon(&items[item]));
            }
        }
    }

    fn current_pill_rect(&self, top: f32, scroll: f32) -> Option<D2D_RECT_F> {
        let area = self.highlight.get()?;
        let [left, t, right, b] = self.highlight_speed.get();
        let along_x = stretch((left + right) / 2.0, 10.0);
        let along_y = stretch((t + b) / 2.0, 10.0);
        let origin = top - scroll;
        Some(D2D_RECT_F {
            left: area.left - along_x / 2.0 + along_y * PINCH,
            top: area.top - along_y / 2.0 + along_x * PINCH + origin,
            right: area.right + along_x / 2.0 - along_y * PINCH,
            bottom: area.bottom + along_y / 2.0 - along_x * PINCH + origin,
        })
    }

    fn pill_dirty_rect(&self, top: f32, bottom: f32, scroll: f32) -> Option<D2D_RECT_F> {
        let list_clip = rect(0.0, top, WIDTH, (bottom - 1.0 - top).max(0.0));
        if list_clip.bottom <= list_clip.top {
            return None;
        }
        let mut bounds: Option<D2D_RECT_F> = None;
        let mut include = |r: D2D_RECT_F| {
            let expanded = D2D_RECT_F {
                left: r.left - 4.0,
                top: r.top - 4.0,
                right: r.right + 4.0,
                bottom: r.bottom + 4.0,
            };
            bounds = Some(match bounds {
                Some(acc) => D2D_RECT_F {
                    left: acc.left.min(expanded.left),
                    top: acc.top.min(expanded.top),
                    right: acc.right.max(expanded.right),
                    bottom: acc.bottom.max(expanded.bottom),
                },
                None => expanded,
            });
        };
        if let Some(prev) = self.last_pill_rect.get() {
            include(prev);
        }
        if let Some(cur) = self.current_pill_rect(top, scroll) {
            include(cur);
        }
        let origin = top - scroll;
        let shift = |area: D2D_RECT_F| D2D_RECT_F {
            left: area.left,
            top: area.top + origin,
            right: area.right,
            bottom: area.bottom + origin,
        };
        let slots = self.slots.borrow();
        let selected = self.selected.get();
        if let Some((_, area)) = slots.get(selected) {
            include(shift(*area));
        }
        if let Some(prev_sel) = self.last_selected.get()
            && prev_sel != selected
            && let Some((_, area)) = slots.get(prev_sel)
        {
            include(shift(*area));
        }
        for (press, _) in self.pressed.borrow().iter() {
            if let Press::Slot(idx) = *press
                && let Some((_, area)) = slots.get(idx)
            {
                include(shift(*area));
            }
        }
        for &idx in self.last_pressed_slots.borrow().iter() {
            if let Some((_, area)) = slots.get(idx) {
                include(shift(*area));
            }
        }
        let bounds = bounds?;
        let clipped = D2D_RECT_F {
            left: bounds.left.max(list_clip.left),
            top: bounds.top.max(list_clip.top),
            right: bounds.right.min(list_clip.right),
            bottom: bounds.bottom.min(list_clip.bottom),
        };
        (clipped.right > clipped.left && clipped.bottom > clipped.top).then_some(clipped)
    }

    fn render(&self) {
        self.render_region(Dirty::Full);
    }

    fn render_region(&self, mut dirty: Dirty) {
        if self.scene.borrow().is_none() || self.dragging.get() {
            return;
        }
        let theme = self.theme.get();
        let scale = self.scale();
        let panel = self.panel_visible();
        let alpha = self.panel_alpha();
        let bottom = self.sheet_bottom();
        let tint = self.glass_tint(theme);
        let (fade, zoom) = self.presence();
        let refracting =
            uses_lens(theme) && self.scene.borrow().as_ref().is_some_and(Scene::refracts);
        let surface_valid = self
            .scene
            .borrow()
            .as_ref()
            .is_some_and(Scene::surface_valid);
        if self.needs_full.get() || !surface_valid {
            dirty = Dirty::Full;
        }
        match dirty {
            Dirty::Gear => {
                if !self.settings_button_visible() {
                    return;
                }
                if !refracting {
                    dirty = Dirty::Full;
                }
            }
            Dirty::List { .. } => {
                if !panel || alpha < 0.999 || bottom <= PANEL_TOP {
                    dirty = Dirty::Full;
                }
            }
            Dirty::Full | Dirty::Caret => {}
        }
        if dirty == Dirty::Full {
            self.last_panel_alpha.set(alpha);
        }
        let sheet_radius = PANEL_RADIUS.min((bottom - PANEL_TOP).max(0.0) / 2.0);
        if let Some(scene) = self.scene.borrow_mut().as_mut() {
            if theme.glass && !refracting {
                let _ = scene.set_frost(theme.blur, theme.vibrance);
            }
            let pad = SHADOW_PAD * scale;
            let bar = Shape {
                left: pad,
                top: pad,
                width: WIDTH * scale,
                height: BAR * scale,
                radius: BAR * scale / 2.0,
            };
            let sheet = Shape {
                left: pad,
                top: pad + PANEL_TOP * scale,
                width: WIDTH * scale,
                height: (bottom - PANEL_TOP).max(0.0) * scale,
                radius: sheet_radius * scale,
            };
            let composed = theme.glass && !refracting;
            let _ = scene.set_glass(0, composed.then_some(bar));
            let _ = scene.set_glass(1, (composed && panel).then_some(sheet));
            let _ = scene.set_tint(0, tint);
            let _ = scene.set_tint(1, tint);
            let _ = scene.set_opacity(1, alpha);
            let _ = scene.set_presence(
                fade,
                zoom,
                Vector2 {
                    X: pad + WIDTH * scale / 2.0,
                    Y: pad + BAR * scale / 2.0,
                },
            );
        }
        let scroll = self.scroll_now.get();
        if panel && !matches!(dirty, Dirty::Caret | Dirty::Gear) {
            self.ensure_visible_icons(scroll, self.list_height());
        }
        let chips = self.has_chips();
        if dirty == Dirty::Full {
            if chips {
                let areas = self.fonts.borrow().chip_areas.clone();
                self.chip_rects.replace(areas);
            } else {
                self.chip_rects.borrow_mut().clear();
            }
        }
        let list_top = self.list_top();
        let (dirty_px, list_dirty_dip) = match dirty {
            Dirty::Full => (None, None),
            Dirty::Caret => {
                let left = self.field_left();
                let right_limit = if self.settings_button_visible() {
                    WIDTH - 58.0
                } else {
                    WIDTH - FIELD_X + 4.0
                };
                let band = rect(left - 4.0, 16.0, right_limit - (left - 4.0), BAR - 32.0);
                (Some(dip_to_surface_rect(band, scale)), None)
            }
            Dirty::Gear => {
                let box_rect = rect(WIDTH - 60.0, BAR / 2.0 - 22.0, 44.0, 44.0);
                (Some(dip_to_surface_rect(box_rect, scale)), None)
            }
            Dirty::List { pill_only } => {
                let list_clip = rect(0.0, list_top, WIDTH, (bottom - 1.0 - list_top).max(0.0));
                if list_clip.bottom <= list_clip.top {
                    return;
                }
                let sub = if pill_only {
                    let Some(sub) = self.pill_dirty_rect(list_top, bottom, scroll) else {
                        return;
                    };
                    sub
                } else {
                    list_clip
                };
                let clip_px = windows::Win32::Foundation::RECT {
                    left: ((list_clip.left + SHADOW_PAD) * scale).floor() as i32,
                    top: ((list_clip.top + SHADOW_PAD) * scale).floor() as i32,
                    right: ((list_clip.right + SHADOW_PAD) * scale).ceil() as i32,
                    bottom: ((list_clip.bottom + SHADOW_PAD) * scale).ceil() as i32,
                };
                let raw = dip_to_surface_rect(sub, scale);
                let clamped = windows::Win32::Foundation::RECT {
                    left: raw.left.max(clip_px.left),
                    top: raw.top.max(clip_px.top),
                    right: raw.right.min(clip_px.right),
                    bottom: raw.bottom.min(clip_px.bottom),
                };
                if clamped.right <= clamped.left || clamped.bottom <= clamped.top {
                    return;
                }
                (Some(clamped), Some(surface_rect_to_dip(clamped, scale)))
            }
        };
        let scene = self.scene.borrow();
        let Some(scene) = scene.as_ref() else {
            return;
        };
        let pointer = if theme.liquid {
            self.cursor.get()
        } else {
            None
        };
        let glass = refracting.then(|| self.glass_frame(theme, tint, bottom, alpha, pointer));
        let result = scene.draw_region(scale, dirty_px, glass.as_ref(), |context| {
            let mut base = Matrix3x2::identity();
            unsafe {
                context.GetTransform(&mut base);
                context.SetTransform(&(Matrix3x2::translation(SHADOW_PAD, SHADOW_PAD) * base));
                context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            }
            let painter = {
                let mut cache = self.paint_cache.borrow_mut();
                if cache.is_none() {
                    *cache = Some(PaintCache::new(context, theme)?);
                }
                Painter::cached(context, theme, cache.as_ref().unwrap())
            };
            let bar = rect(0.0, 0.0, WIDTH, BAR);
            match dirty {
                Dirty::Caret => {
                    if !theme.glass {
                        painter.round(bar, BAR / 2.0, theme.bar_top)?;
                    }
                    if !refracting {
                        let fill = painter.gradient(
                            (0.0, 0.0),
                            (0.0, BAR),
                            &[(0.0, theme.bar_top), (1.0, theme.bar_bottom)],
                        )?;
                        painter.round_with(bar, BAR / 2.0, &fill);
                    }
                    if theme.liquid && !refracting {
                        let sheen = painter.gradient(
                            (0.0, 0.0),
                            (0.0, BAR),
                            &[
                                (0.0, color(1.0, 1.0, 1.0, 0.11)),
                                (0.28, color(1.0, 1.0, 1.0, 0.04)),
                                (0.62, color(1.0, 1.0, 1.0, 0.008)),
                                (1.0, color(1.0, 1.0, 1.0, 0.0)),
                            ],
                        )?;
                        painter.round_with(bar, BAR / 2.0, &sheen);
                    }
                    self.draw_field(&painter, false)?;
                }
                Dirty::Gear => {
                    self.draw_gear(&painter)?;
                }
                Dirty::List { .. } => {
                    let sheet = rect(0.0, PANEL_TOP, WIDTH, (bottom - PANEL_TOP).max(0.0));
                    if !refracting && !theme.high_contrast {
                        painter.shadow(sheet, sheet_radius);
                    }
                    if !theme.glass {
                        painter.round(sheet, sheet_radius, theme.panel)?;
                    }
                    if theme.liquid && !refracting {
                        let sheen = painter.gradient(
                            (0.0, sheet.top),
                            (0.0, sheet.bottom),
                            &[
                                (0.0, color(1.0, 1.0, 1.0, 0.075)),
                                (0.22, color(1.0, 1.0, 1.0, 0.025)),
                                (0.55, color(1.0, 1.0, 1.0, 0.005)),
                                (1.0, color(1.0, 1.0, 1.0, 0.0)),
                            ],
                        )?;
                        painter.round_with(sheet, sheet_radius, &sheen);
                    }
                    if theme.rim_strength > 0.0 && !refracting {
                        painter.rim(sheet, sheet_radius, theme.rim_strength, pointer)?;
                    }
                    painter.clip_aliased(sheet);
                    self.draw_rows(&painter, bottom, list_dirty_dip)?;
                    painter.unclip();
                }
                Dirty::Full => {
                    if !refracting && !theme.high_contrast {
                        painter.shadow(bar, BAR / 2.0);
                    }
                    if !theme.glass {
                        painter.round(bar, BAR / 2.0, theme.bar_top)?;
                    }
                    if !refracting {
                        let fill = painter.gradient(
                            (0.0, 0.0),
                            (0.0, BAR),
                            &[(0.0, theme.bar_top), (1.0, theme.bar_bottom)],
                        )?;
                        painter.round_with(bar, BAR / 2.0, &fill);
                    }
                    if theme.liquid && !refracting {
                        let sheen = painter.gradient(
                            (0.0, 0.0),
                            (0.0, BAR),
                            &[
                                (0.0, color(1.0, 1.0, 1.0, 0.11)),
                                (0.28, color(1.0, 1.0, 1.0, 0.04)),
                                (0.62, color(1.0, 1.0, 1.0, 0.008)),
                                (1.0, color(1.0, 1.0, 1.0, 0.0)),
                            ],
                        )?;
                        painter.round_with(bar, BAR / 2.0, &sheen);
                    }
                    if theme.rim_strength > 0.0 && !refracting {
                        painter.rim(bar, BAR / 2.0, theme.rim_strength, pointer)?;
                    }
                    self.draw_field(&painter, true)?;
                    if panel && alpha > 0.0 {
                        let fade_panel = alpha < 0.999;
                        let sheet = rect(0.0, PANEL_TOP, WIDTH, (bottom - PANEL_TOP).max(0.0));
                        if fade_panel {
                            let layer_bounds = rect(
                                -SHADOW_PAD,
                                PANEL_TOP - SHADOW_PAD,
                                WIDTH + SHADOW_PAD * 2.0,
                                (bottom - PANEL_TOP).max(0.0) + SHADOW_PAD * 2.0,
                            );
                            painter.push_opacity(alpha, None, Some(layer_bounds));
                        }
                        if !refracting && !theme.high_contrast {
                            painter.shadow(sheet, sheet_radius);
                        }
                        if !theme.glass {
                            painter.round(sheet, sheet_radius, theme.panel)?;
                        }
                        if theme.liquid && !refracting {
                            let sheen = painter.gradient(
                                (0.0, sheet.top),
                                (0.0, sheet.bottom),
                                &[
                                    (0.0, color(1.0, 1.0, 1.0, 0.075)),
                                    (0.22, color(1.0, 1.0, 1.0, 0.025)),
                                    (0.55, color(1.0, 1.0, 1.0, 0.005)),
                                    (1.0, color(1.0, 1.0, 1.0, 0.0)),
                                ],
                            )?;
                            painter.round_with(sheet, sheet_radius, &sheen);
                        }
                        if theme.rim_strength > 0.0 && !refracting {
                            painter.rim(sheet, sheet_radius, theme.rim_strength, pointer)?;
                        }
                        if bottom > PANEL_TOP {
                            painter.clip_aliased(sheet);
                            if chips {
                                self.draw_chips(&painter)?;
                            }
                            self.draw_rows(&painter, bottom, None)?;
                            painter.unclip();
                        }
                        if fade_panel {
                            painter.pop();
                        }
                    }
                }
            }
            Ok(())
        });
        if result.is_ok() {
            if !matches!(dirty, Dirty::Caret | Dirty::Gear) {
                if panel {
                    self.last_pill_rect
                        .set(self.current_pill_rect(list_top, scroll));
                    self.last_selected.set(Some(self.selected.get()));
                    let mut prev_pressed = self.last_pressed_slots.borrow_mut();
                    prev_pressed.clear();
                    for (press, _) in self.pressed.borrow().iter() {
                        if let Press::Slot(idx) = *press {
                            prev_pressed.push(idx);
                        }
                    }
                } else {
                    self.last_pill_rect.set(None);
                    self.last_selected.set(None);
                    self.last_pressed_slots.borrow_mut().clear();
                }
            }
            if dirty == Dirty::Full {
                self.needs_full.set(false);
                unsafe { ValidateRect(self.hwnd.get(), null()) };
            }
        } else {
            self.stop_live();
            self.paint_cache.borrow_mut().take();
            let _ = scene.recover();
            self.retry_live();
            self.icons.borrow_mut().clear();
            self.slot_icons.borrow_mut().clear();
            self.invalidate();
        }
    }

    fn draw_gear(&self, painter: &Painter) -> windows::core::Result<()> {
        let theme = painter.theme;
        let cx = WIDTH - 38.0;
        let cy = BAR / 2.0;
        let hover = self.gear.get().x.clamp(0.0, 1.0);
        let button = rect(cx - 16.0, cy - 16.0, 32.0, 32.0);
        let saved = painter.zoom(button, self.press_scale(Press::Gear));
        if hover > 0.0 {
            let mut halo = if theme.high_contrast {
                theme.selection
            } else if theme.dark {
                color(1.0, 1.0, 1.0, 0.14)
            } else {
                color(0.0, 0.0, 0.0, 0.08)
            };
            halo.a *= hover;
            painter.round(button, 16.0, halo)?;
        }
        let resting = D2D1_COLOR_F {
            a: theme.muted.a * 0.85,
            ..theme.muted
        };
        let icon_color = blend(resting, theme.text, hover);
        painter.symbol(Symbol::Gear, cx, cy, GEAR_SIZE, icon_color)?;
        painter.restore(&saved);
        Ok(())
    }

    fn draw_dialog_pill(&self, painter: &Painter, kind: DialogKind) -> windows::core::Result<()> {
        let Some(pill) = self.dialog_pill_rect() else {
            return Ok(());
        };
        let fonts = self.fonts.borrow();
        let theme = painter.theme;
        let radius = DIALOG_PILL_H / 2.0;
        let (fill, border, ink) = dialog_pill_colors(theme);
        painter.round(pill, radius, fill)?;
        painter.outline(pill, radius, border, 1.0);
        painter.symbol(
            Symbol::Folder,
            pill.left + 10.0 + DIALOG_ICON / 2.0,
            BAR / 2.0,
            DIALOG_ICON,
            ink,
        )?;
        let idx = dialog_badge_index(kind);
        painter.text(
            &fonts.dialog_badges[idx].0,
            pill.left + 10.0 + DIALOG_ICON + 6.0,
            pill.top - 0.5,
            ink,
        )?;
        Ok(())
    }

    fn draw_field(&self, painter: &Painter, draw_gear: bool) -> windows::core::Result<()> {
        let fonts = self.fonts.borrow();
        let field = self.field.borrow();
        let theme = painter.theme;
        let dialog_kind = self.dialog_kind();
        let left = self.field_left();
        let right = WIDTH - FIELD_X;
        let width = (right - left).max(40.0);
        if draw_gear && let Some(kind) = dialog_kind {
            drop(fonts);
            self.draw_dialog_pill(painter, kind)?;
        }
        let fonts = self.fonts.borrow();
        let focused = unsafe { GetFocus() } == self.edit.get();
        let caret_top = BAR / 2.0 - CARET_HALF;
        let caret_color = if theme.high_contrast {
            theme.field_text
        } else {
            D2D1_COLOR_F {
                a: theme.muted.a * 0.75,
                ..theme.muted
            }
        };
        let blinking = focused && self.caret_on.get();
        if field.text.is_empty() && field.composition.is_empty() {
            if blinking {
                painter.fill(
                    rect(left + 1.0, caret_top, 2.0, CARET_HALF * 2.0),
                    caret_color,
                )?;
            }
            if dialog_kind.is_some() {
                painter.text(&fonts.dialog_placeholder, left, 0.0, theme.placeholder)?;
            } else {
                let placeholder_idx = match self.mode.get() {
                    Mode::Search => 0,
                    Mode::Apps => 1,
                    Mode::Files => 2,
                    Mode::Actions => 3,
                };
                painter.text(
                    &fonts.placeholders[placeholder_idx],
                    left,
                    0.0,
                    theme.placeholder,
                )?;
            }
            if draw_gear {
                self.draw_gear(painter)?;
            }
            return Ok(());
        }
        let caret = field.end;
        let caret_at = caret + field.composition.len();
        let completion = {
            drop(field);
            self.completion()
        };
        let field = self.field.borrow();
        let mut cache_slot = self.field_cache.borrow_mut();
        let needs_rebuild = cache_slot.as_ref().is_none_or(|c| {
            c.caret != caret || c.text != field.text || c.composition != field.composition
        });
        if needs_rebuild {
            let mut shown = Vec::with_capacity(field.text.len() + field.composition.len());
            shown.extend_from_slice(&field.text[..caret]);
            shown.extend_from_slice(&field.composition);
            shown.extend_from_slice(&field.text[caret..]);
            let layout = fonts.layout(&shown, &fonts.field, 100_000.0, BAR)?;
            let caret_x = position_x(&layout, caret_at)?;
            let text_w = text_width(&layout)?;
            *cache_slot = Some(FieldCache {
                text: field.text.clone(),
                composition: field.composition.clone(),
                caret,
                layout,
                caret_x,
                text_width: text_w,
                completion_text: None,
                completion_layout: None,
            });
        }
        let cached = cache_slot.as_mut().unwrap();
        if cached.completion_text != completion {
            cached.completion_layout = match &completion {
                Some(rest) => Some(fonts.layout(&utf16(rest), &fonts.field, 100_000.0, BAR)?),
                None => None,
            };
            cached.completion_text = completion.clone();
        }
        let caret_x = cached.caret_x;
        let text_w = cached.text_width;
        let mut scroll = self.field_scroll.get();
        if caret_x - scroll > width - 3.0 {
            scroll = caret_x - width + 3.0;
        }
        if caret_x < scroll {
            scroll = caret_x;
        }
        scroll = scroll.clamp(0.0, (text_w - width + 3.0).max(0.0));
        self.field_scroll.set(scroll);
        painter.clip(rect(left - 2.0, 0.0, width + 4.0, BAR));
        let x = left - scroll;
        if field.start != field.end && field.composition.is_empty() {
            let a = position_x(&cached.layout, field.start)?;
            let b = position_x(&cached.layout, field.end)?;
            let mut color = theme.accent;
            color.a = 0.45;
            painter.fill(
                rect(x + a - 1.0, BAR / 2.0 - 17.0, b - a + 2.0, 34.0),
                color,
            )?;
        }
        painter.text(&cached.layout, x, 0.0, theme.field_text)?;
        if !field.composition.is_empty() {
            let a = position_x(&cached.layout, caret)?;
            let b = position_x(&cached.layout, caret_at)?;
            painter.fill(rect(x + a, BAR / 2.0 + 14.0, b - a, 1.5), theme.field_text)?;
        }
        if let Some(rest) = &cached.completion_layout {
            painter.text(rest, x + text_w, 0.0, theme.placeholder)?;
        }
        self.place_ime(x + caret_x);
        if blinking && field.start == field.end && completion.is_none() {
            painter.fill(
                rect(x + caret_x + 1.0, caret_top, 2.0, CARET_HALF * 2.0),
                caret_color,
            )?;
        }
        painter.unclip();
        Ok(())
    }

    fn place_ime(&self, x: f32) {
        let key = (self.px(x), self.dpi.get());
        if self.last_ime.get() == Some(key) {
            return;
        }
        let edit = self.edit.get();
        let context = unsafe { ImmGetContext(edit) };
        if context.is_null() {
            return;
        }
        self.last_ime.set(Some(key));
        let point = POINT {
            x: key.0 - EDIT_OFFSET,
            y: self.px(BAR / 2.0 + 18.0) - self.px(BAR / 2.0 - 17.0),
        };
        let composition = COMPOSITIONFORM {
            dwStyle: CFS_POINT,
            ptCurrentPos: point,
            ..Default::default()
        };
        let candidate = CANDIDATEFORM {
            dwIndex: 0,
            dwStyle: CFS_CANDIDATEPOS,
            ptCurrentPos: point,
            ..Default::default()
        };
        unsafe {
            ImmSetCompositionWindow(context, &composition);
            ImmSetCandidateWindow(context, &candidate);
            ImmReleaseContext(edit, context);
        }
    }

    fn draw_chips(&self, painter: &Painter) -> windows::core::Result<()> {
        let fonts = self.fonts.borrow();
        let theme = painter.theme;
        let areas = &fonts.chip_areas;
        let morph = self.morph.get();
        let glow = morph.alpha.x.clamp(0.0, 1.0);
        let spread = stretch((morph.left.v + morph.right.v) / 2.0, 10.0);
        let pinch = spread * PINCH;
        let overlap = |area: D2D_RECT_F| {
            let width = (area.right - area.left).max(1.0);
            let shared = (morph.right.x.min(area.right) - morph.left.x.max(area.left)).max(0.0);
            (shared / width * glow).clamp(0.0, 1.0)
        };
        for (index, &area) in areas.iter().enumerate() {
            let on = overlap(area);
            let saved = painter.zoom(area, self.press_scale(Press::Chip(index)));
            let mut base = theme.chip;
            base.a *= 1.0 - on;
            painter.round(area, CHIP_HALF, base)?;
            if on < 0.5 && theme.rim_strength > 0.0 {
                painter.rim(area, CHIP_HALF, theme.rim_strength * 0.7, None)?;
            }
            painter.restore(&saved);
        }
        if let (Some(first), true) = (areas.first(), glow > 0.0) {
            let pill = D2D_RECT_F {
                left: morph.left.x - spread / 2.0,
                top: first.top + pinch,
                right: morph.right.x + spread / 2.0,
                bottom: first.bottom - pinch,
            };
            let mut fill = theme.accent;
            fill.a = 0.85 * glow;
            let held = self
                .chip
                .get()
                .map_or(1.0, |chip| self.press_scale(Press::Chip(chip)));
            let saved = painter.zoom(pill, held);
            painter.round(pill, CHIP_HALF, fill)?;
            painter.restore(&saved);
        }
        for (index, (&area, layout)) in areas.iter().zip(&fonts.chip_layouts).enumerate() {
            let saved = painter.zoom(area, self.press_scale(Press::Chip(index)));
            let ink = blend(theme.text, theme.selected_text, overlap(area));
            painter.text(layout, area.left, area.top, ink)?;
            painter.restore(&saved);
        }
        Ok(())
    }

    fn draw_initial(
        &self,
        painter: &Painter,
        area: D2D_RECT_F,
        name: &str,
    ) -> windows::core::Result<()> {
        let fonts = self.fonts.borrow();
        let size = area.right - area.left;
        let inner = D2D_RECT_F {
            left: area.left + size * 0.04,
            top: area.top + size * 0.04,
            right: area.right - size * 0.04,
            bottom: area.bottom - size * 0.04,
        };
        let radius = size * 0.225;
        let fill = painter.gradient(
            (0.0, inner.top),
            (0.0, inner.bottom),
            &[
                (0.0, color(0.93, 0.93, 0.94, 1.0)),
                (1.0, color(0.80, 0.80, 0.82, 1.0)),
            ],
        )?;
        painter.round_with(inner, radius, &fill);
        painter.outline(
            inner,
            radius,
            color(0.0, 0.0, 0.0, 0.10),
            (size / 96.0).max(0.5),
        );
        let initial: String = name
            .chars()
            .find(|c| c.is_alphanumeric())
            .map_or_else(|| "?".to_owned(), |c| c.to_uppercase().collect());
        let layout = fonts.layout(
            &utf16(&initial),
            &fonts.initial,
            inner.right - inner.left,
            inner.bottom - inner.top,
        )?;
        let all = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: u32::MAX,
        };
        unsafe {
            layout.SetFontWeight(DWRITE_FONT_WEIGHT_SEMI_BOLD, all)?;
            layout.SetFontSize(size * 30.0 / 64.0, all)?;
        }
        painter.text(&layout, inner.left, inner.top, color(0.35, 0.35, 0.38, 1.0))
    }

    fn draw_icon(
        &self,
        painter: &Painter,
        icons: &mut HashMap<String, Icon>,
        key: &str,
        area: D2D_RECT_F,
        name: &str,
    ) -> windows::core::Result<()> {
        if let Some(Icon::Raw(image)) = icons.get(key) {
            let bitmap = painter.bitmap(image)?;
            icons.insert(key.to_owned(), Icon::Ready(bitmap));
        }
        match icons.get(key) {
            Some(Icon::Ready(bitmap)) => painter.image(bitmap, area),
            Some(Icon::Missing) => self.draw_initial(painter, area, name)?,
            _ => painter.round(area, (area.right - area.left) * 0.225, painter.theme.tile)?,
        }
        Ok(())
    }

    fn draw_mode(
        &self,
        painter: &Painter,
        index: usize,
        area: D2D_RECT_F,
    ) -> windows::core::Result<()> {
        let fonts = self.fonts.borrow();
        let theme = painter.theme;
        let (modifier, key) = MODE_SHORTCUTS[index];
        let middle = (area.top + area.bottom) / 2.0;
        mode_tile(painter, index, area)?;
        let x = area.left + 58.0;
        painter.text(&fonts.mode_titles[index], x, area.top, theme.text)?;
        let right = painter.keycap(&fonts, key, area.right - 16.0, middle)?;
        let _ = painter.keycap(&fonts, modifier, right - 4.0, middle)?;
        Ok(())
    }

    fn draw_row(
        &self,
        painter: &Painter,
        icons: &mut HashMap<String, Icon>,
        key: &str,
        (item_index, item): (usize, &Candidate),
        area: D2D_RECT_F,
        (selected, active): (bool, bool),
    ) -> windows::core::Result<()> {
        let fonts = self.fonts.borrow();
        let lang = self.lang.get();
        let theme = painter.theme;
        let top = area.top;
        let middle = top + ROW / 2.0;
        let icon = rect(area.left + 18.0, middle - ICON / 2.0, ICON, ICON);
        if let Some((symbol, tint)) = glyph_tile(key) {
            painter.tile(symbol, icon, tint)?;
        } else {
            self.draw_icon(painter, icons, key, icon, &item.name)?;
        }
        let x = area.left + 68.0;
        let right_pad = match (item.kind.is_link(), active) {
            (true, true) => 56.0,
            (true, false) | (false, true) => 36.0,
            (false, false) => 14.0,
        };
        let width = area.right - right_pad - x;
        let cache_key = (item_index, (width * 10.0).round() as i32);
        let mut cache = self.row_cache.borrow_mut();
        let cached = match cache.entry(cache_key) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let title = fonts.layout(&utf16(&item.name), &fonts.title, width, 22.0)?;
                if !matches!(item.kind, Kind::Calc | Kind::Dict) {
                    for range in
                        matched_ranges(&item.name, &filters::keywords(&self.items_query.borrow()))
                    {
                        unsafe { title.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range) }?;
                    }
                }
                let category = Category::of(item);
                let place = if item.kind == Kind::Application
                    || (item.kind == Kind::Action
                        && self.mode.get() == Mode::Actions
                        && self.items_query.borrow().is_empty())
                {
                    ""
                } else {
                    item.detail.as_str()
                };
                let subtitle = match (category.noun(lang), place.is_empty()) {
                    ("", _) => {
                        if place.is_empty() {
                            None
                        } else {
                            Some(fonts.subtitle_layout(place, width)?)
                        }
                    }
                    (noun, true) => Some(fonts.subtitle_layout(noun, width)?),
                    (noun, false) => {
                        let joined = format!("{noun} · {place}");
                        Some(fonts.subtitle_layout(&joined, width)?)
                    }
                };
                entry.insert(RowLayouts { title, subtitle })
            }
        };
        let text = if selected {
            theme.selected_text
        } else {
            theme.text
        };
        let title_top = if cached.subtitle.is_none() {
            top + (ROW - 22.0) / 2.0
        } else {
            top + 11.0
        };
        painter.text(&cached.title, x, title_top, text)?;
        let muted = if selected {
            theme.selected_text
        } else {
            theme.muted
        };
        if let Some(layout) = &cached.subtitle {
            painter.text(layout, x, top + 33.0, muted)?;
        }
        drop(cache);
        if item.kind.is_link() {
            let arrow_x = if active {
                area.right - 64.0
            } else {
                area.right - 38.0
            };
            painter.text(&fonts.arrow, arrow_x, top, muted)?;
        }
        if active {
            let _ = painter.keycap(&fonts, "\u{21B5}", area.right - 16.0, middle)?;
        }
        Ok(())
    }

    fn draw_cell(
        &self,
        painter: &Painter,
        icons: &mut HashMap<String, Icon>,
        key: &str,
        (item_index, item): (usize, &Candidate),
        area: D2D_RECT_F,
    ) -> windows::core::Result<()> {
        let fonts = self.fonts.borrow();
        let middle = (area.left + area.right) / 2.0;
        let icon = rect(middle - APP_ICON / 2.0, area.top + 10.0, APP_ICON, APP_ICON);
        self.draw_icon(painter, icons, key, icon, &item.name)?;
        let width = area.right - area.left - 8.0;
        let mut cache = self.cell_cache.borrow_mut();
        let name = match cache.entry(item_index) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(fonts.layout(&utf16(&item.name), &fonts.cell, width, 18.0)?)
            }
        };
        painter.text(name, area.left + 4.0, area.top + 78.0, painter.theme.text)
    }

    fn draw_rows(
        &self,
        painter: &Painter,
        bottom: f32,
        dirty_dip: Option<D2D_RECT_F>,
    ) -> windows::core::Result<()> {
        let fonts = self.fonts.borrow();
        let theme = painter.theme;
        let top = self.list_top();
        if bottom - 1.0 <= top {
            return Ok(());
        }
        let list_clip = rect(0.0, top, WIDTH, bottom - 1.0 - top);
        painter.clip_aliased(list_clip);
        let scroll = self.scroll_now.get();
        let edge = scroll > 0.5 && dirty_dip.is_none_or(|d| d.top < top + EDGE_FADE);
        if edge {
            unsafe {
                painter.edge_mask.SetStartPoint(Vector2 { X: 0.0, Y: top });
                painter.edge_mask.SetEndPoint(Vector2 {
                    X: 0.0,
                    Y: top + EDGE_FADE,
                });
            }
            painter.push_opacity(
                1.0,
                Some(&painter.edge_mask.cast()?),
                Some(dirty_dip.unwrap_or(list_clip)),
            );
        }
        let origin = top - scroll;
        let shift = |area: D2D_RECT_F| D2D_RECT_F {
            left: area.left,
            top: area.top + origin,
            right: area.right,
            bottom: area.bottom + origin,
        };
        let overlaps_dirty = |area: D2D_RECT_F| match dirty_dip {
            Some(d) => {
                area.bottom + 4.0 >= d.top
                    && area.top - 4.0 <= d.bottom
                    && area.right + 4.0 >= d.left
                    && area.left - 4.0 <= d.right
            }
            None => true,
        };
        let slots = self.slots.borrow();
        let items = self.items.borrow();
        let selected = self.selected.get();
        if let (Some(area), Some((slot, _))) = (self.highlight.get(), slots.get(selected)) {
            let [left, top, right, bottom] = self.highlight_speed.get();
            let along_x = stretch((left + right) / 2.0, 10.0);
            let along_y = stretch((top + bottom) / 2.0, 10.0);
            let long = shift(D2D_RECT_F {
                left: area.left - along_x / 2.0 + along_y * PINCH,
                top: area.top - along_y / 2.0 + along_x * PINCH,
                right: area.right + along_x / 2.0 - along_y * PINCH,
                bottom: area.bottom + along_y / 2.0 - along_x * PINCH,
            });
            if overlaps_dirty(long) {
                let radius = slot.radius(area);
                let lens = self.lens_alpha.get().x.clamp(0.0, 1.0);
                let mut fill = theme.selection;
                fill.a *= lens;
                let saved = painter.zoom(long, self.press_scale(Press::Slot(selected)));
                painter.round(long, radius, fill)?;
                if theme.liquid {
                    painter.rim(long, radius, 0.45 * lens, None)?;
                }
                painter.restore(&saved);
            }
        }
        let slot_icons = self.slot_icons.borrow();
        let mut icons = self.icons.borrow_mut();
        let pointed = self.highlight.get().is_some() && theme.high_contrast;
        for (position, (slot, raw_area)) in slots.iter().enumerate() {
            let area = shift(*raw_area);
            if area.bottom < top || area.top > bottom || !overlaps_dirty(area) {
                continue;
            }
            let saved = painter.zoom(area, self.press_scale(Press::Slot(position)));
            match *slot {
                Slot::Mode(index) => self.draw_mode(painter, index, area)?,
                Slot::OpenHead => {
                    painter.text(
                        &fonts.head_open_folders,
                        area.left + 10.0,
                        area.top + 8.0,
                        theme.muted,
                    )?;
                }
                Slot::Head => match slots.get(position + 1) {
                    Some((Slot::Row(next), _)) if self.mode.get() == Mode::Actions => {
                        let heading = items.get(*next).map_or("", |item| item.detail.as_str());
                        let mut cache = self.head_cache.borrow_mut();
                        let layout = if let Some(existing) = cache.get(heading) {
                            existing
                        } else {
                            let created = fonts.layout(
                                &utf16(heading),
                                &fonts.head,
                                area.right - area.left - 20.0,
                                area.bottom - area.top - 8.0,
                            )?;
                            cache.entry(heading.to_owned()).or_insert(created)
                        };
                        painter.text(layout, area.left + 10.0, area.top + 8.0, theme.muted)?;
                    }
                    Some((Slot::Row(next), _))
                        if items.get(*next).is_some_and(|item| item.kind == Kind::Web) =>
                    {
                        painter.text(
                            &fonts.head_web,
                            area.left + 10.0,
                            area.top + 8.0,
                            theme.muted,
                        )?;
                    }
                    _ => {
                        painter.text(
                            &fonts.head_recent,
                            area.left + 10.0,
                            area.top + 8.0,
                            theme.muted,
                        )?;
                    }
                },
                Slot::Rule => painter.fill(
                    area,
                    D2D1_COLOR_F {
                        a: if theme.glass { 0.24 } else { 0.14 },
                        ..theme.text
                    },
                )?,
                Slot::Note => {
                    let message = self.message.borrow();
                    let mut note_cache = self.note_cache.borrow_mut();
                    let rebuild = note_cache
                        .as_ref()
                        .is_none_or(|(cached, _)| cached.as_str() != message.as_str());
                    if rebuild {
                        let layout = fonts.layout(
                            &utf16(&message),
                            &fonts.title,
                            area.right - area.left - 36.0,
                            ROW,
                        )?;
                        *note_cache = Some((message.clone(), layout));
                    }
                    if let Some((_, layout)) = note_cache.as_ref() {
                        painter.text(layout, area.left + 18.0, area.top, theme.muted)?;
                    }
                }
                Slot::Row(item) => {
                    if let Some(key) = slot_icons.get(position).and_then(Option::as_deref) {
                        self.draw_row(
                            painter,
                            &mut icons,
                            key,
                            (item, &items[item]),
                            area,
                            (pointed && position == selected, position == selected),
                        )?;
                    }
                }
                Slot::Cell(item) => {
                    if let Some(key) = slot_icons.get(position).and_then(Option::as_deref) {
                        self.draw_cell(painter, &mut icons, key, (item, &items[item]), area)?;
                    }
                }
            }
            painter.restore(&saved);
        }
        if edge {
            painter.pop();
        }
        painter.unclip();
        Ok(())
    }
}

struct Painter<'a> {
    context: &'a ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    rim_lit: ID2D1LinearGradientBrush,
    rim_back: ID2D1LinearGradientBrush,
    edge_mask: ID2D1LinearGradientBrush,
    symbols: Rc<RefCell<symbols::Cache>>,
    theme: Theme,
}

impl<'a> Painter<'a> {
    #[cfg(test)]
    fn new(context: &'a ID2D1DeviceContext, theme: Theme) -> windows::core::Result<Self> {
        let cache = PaintCache::new(context, theme)?;
        Ok(Self::cached(context, theme, &cache))
    }

    fn cached(context: &'a ID2D1DeviceContext, theme: Theme, cache: &PaintCache) -> Self {
        Self {
            context,
            brush: cache.brush.clone(),
            rim_lit: cache.rim_lit.clone(),
            rim_back: cache.rim_back.clone(),
            edge_mask: cache.edge_mask.clone(),
            symbols: cache.symbols.clone(),
            theme,
        }
    }

    fn zoom(&self, area: D2D_RECT_F, factor: f32) -> Matrix3x2 {
        let mut saved = Matrix3x2::identity();
        unsafe { self.context.GetTransform(&mut saved) };
        if (factor - 1.0).abs() > f32::EPSILON {
            let centre = Vector2 {
                X: (area.left + area.right) / 2.0,
                Y: (area.top + area.bottom) / 2.0,
            };
            let scaled = Matrix3x2::scale_around(factor, factor, centre) * saved;
            unsafe { self.context.SetTransform(&scaled) };
        }
        saved
    }

    fn restore(&self, matrix: &Matrix3x2) {
        unsafe { self.context.SetTransform(matrix) };
    }

    fn color(&self, color: D2D1_COLOR_F) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color) };
        &self.brush
    }

    fn fill(&self, area: D2D_RECT_F, color: D2D1_COLOR_F) -> windows::core::Result<()> {
        unsafe { self.context.FillRectangle(&area, self.color(color)) };
        Ok(())
    }

    fn round(
        &self,
        area: D2D_RECT_F,
        radius: f32,
        color: D2D1_COLOR_F,
    ) -> windows::core::Result<()> {
        unsafe {
            self.context
                .FillRoundedRectangle(&rounded(area, radius), self.color(color))
        };
        Ok(())
    }

    fn keycap(
        &self,
        fonts: &Fonts,
        label: &str,
        right_edge: f32,
        center_y: f32,
    ) -> windows::core::Result<f32> {
        let height = 20.0;
        let fill = if self.theme.high_contrast {
            self.theme.chip
        } else if self.theme.dark {
            color(1.0, 1.0, 1.0, 0.11)
        } else {
            color(0.0, 0.0, 0.0, 0.06)
        };
        let border = if self.theme.high_contrast {
            self.theme.text
        } else if self.theme.dark {
            color(1.0, 1.0, 1.0, 0.18)
        } else {
            color(0.0, 0.0, 0.0, 0.13)
        };
        if let Some((centered, width)) = fonts.keycaps.get(label) {
            let area = rect(right_edge - *width, center_y - height / 2.0, *width, height);
            self.round(area, 5.5, fill)?;
            self.outline(area, 5.5, border, 0.9);
            self.text(centered, area.left, area.top - 0.5, self.theme.muted)?;
            return Ok(area.left);
        }
        let units = utf16(label);
        let layout = fonts.layout(&units, &fonts.keycap, 120.0, height)?;
        let content_w = text_width(&layout)?.max(10.0);
        let width = (content_w + 11.0).max(21.0);
        let area = rect(right_edge - width, center_y - height / 2.0, width, height);
        self.round(area, 5.5, fill)?;
        self.outline(area, 5.5, border, 0.9);
        let centered = fonts.layout(&units, &fonts.keycap, width, height)?;
        self.text(&centered, area.left, area.top - 0.5, self.theme.muted)?;
        Ok(area.left)
    }

    fn symbol(
        &self,
        symbol: Symbol,
        x: f32,
        y: f32,
        size: f32,
        tint: D2D1_COLOR_F,
    ) -> windows::core::Result<()> {
        self.symbols
            .borrow_mut()
            .draw(self.context, &self.brush, symbol, (x, y), size, tint)
    }

    fn tile(&self, symbol: Symbol, area: D2D_RECT_F, tint: u32) -> windows::core::Result<()> {
        if !self.theme.high_contrast {
            return self.symbols.borrow_mut().tile(
                self.context,
                &self.brush,
                symbol,
                area,
                symbols::rgb(tint),
            );
        }
        let width = area.right - area.left;
        self.round(area, width * 0.225, self.theme.tile)?;
        self.outline(area, width * 0.225, self.theme.text, 1.0);
        self.symbol(
            symbol,
            (area.left + area.right) / 2.0,
            (area.top + area.bottom) / 2.0,
            width * 0.7,
            self.theme.text,
        )
    }

    fn outline(&self, area: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.context.DrawRoundedRectangle(
                &rounded(area, radius),
                self.color(color),
                width,
                None,
            )
        };
    }

    fn round_with(&self, area: D2D_RECT_F, radius: f32, brush: &ID2D1LinearGradientBrush) {
        unsafe {
            self.context
                .FillRoundedRectangle(&rounded(area, radius), brush)
        };
    }

    fn gradient(
        &self,
        from: (f32, f32),
        to: (f32, f32),
        colors: &[(f32, D2D1_COLOR_F)],
    ) -> windows::core::Result<ID2D1LinearGradientBrush> {
        let collection = stops(self.context, colors)?;
        self.linear(from, to, &collection)
    }

    fn linear(
        &self,
        from: (f32, f32),
        to: (f32, f32),
        collection: &ID2D1GradientStopCollection,
    ) -> windows::core::Result<ID2D1LinearGradientBrush> {
        unsafe {
            self.context.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2 {
                        X: from.0,
                        Y: from.1,
                    },
                    endPoint: Vector2 { X: to.0, Y: to.1 },
                },
                None,
                collection,
            )
        }
    }

    fn shadow(&self, area: D2D_RECT_F, radius: f32) {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        if width < 4.0 || height < 4.0 {
            return;
        }
        let layers: [(f32, f32, f32); 4] = if self.theme.dark {
            [
                (1.5, 2.0, 0.16),
                (4.0, 3.5, 0.10),
                (7.5, 5.0, 0.055),
                (12.0, 6.5, 0.025),
            ]
        } else {
            [
                (1.5, 1.5, 0.10),
                (4.0, 3.0, 0.065),
                (7.5, 4.5, 0.035),
                (12.0, 6.0, 0.016),
            ]
        };
        for (spread, dy, alpha) in layers {
            let expanded = D2D_RECT_F {
                left: area.left - spread,
                top: area.top - spread + dy,
                right: area.right + spread,
                bottom: area.bottom + spread + dy,
            };
            unsafe {
                self.context.DrawRoundedRectangle(
                    &rounded(expanded, radius + spread * 0.65),
                    self.color(color(0.0, 0.0, 0.0, alpha)),
                    3.0,
                    None,
                )
            };
        }
    }

    fn rim(
        &self,
        area: D2D_RECT_F,
        radius: f32,
        strength: f32,
        pointer: Option<(f32, f32)>,
    ) -> windows::core::Result<()> {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        if width < 4.0 || height < 4.0 {
            return Ok(());
        }
        let inset = |by: f32| {
            rounded(
                D2D_RECT_F {
                    left: area.left + by,
                    top: area.top + by,
                    right: area.right - by,
                    bottom: area.bottom - by,
                },
                (radius - by).max(0.0),
            )
        };
        let dark = self.theme.dark;
        let outer_alpha = if dark { 0.28 } else { 0.14 } * strength.min(1.0);
        unsafe {
            self.context.DrawRoundedRectangle(
                &inset(0.5),
                self.color(color(0.0, 0.0, 0.0, outer_alpha)),
                1.0,
                None,
            )
        };
        let reach = (width.min(height) * 0.5 + width.max(height) * 0.18) / std::f32::consts::SQRT_2;
        let gain = if dark { 0.75 } else { 0.95 } * strength;
        let (cx, cy) = (
            (area.left + area.right) * 0.5,
            (area.top + area.bottom) * 0.5,
        );
        let (kx, ky, ux, uy) = match pointer {
            Some((px, py)) => {
                let (vx, vy) = (px - cx, py - cy);
                let len = (vx * vx + vy * vy).sqrt();
                let (ux, uy) = if len > 1.0 {
                    (-vx / len, -vy / len)
                } else {
                    (
                        std::f32::consts::FRAC_1_SQRT_2,
                        std::f32::consts::FRAC_1_SQRT_2,
                    )
                };
                (cx - ux * (width * 0.5), cy - uy * (height * 0.5), ux, uy)
            }
            None => (
                area.left,
                area.top,
                std::f32::consts::FRAC_1_SQRT_2,
                std::f32::consts::FRAC_1_SQRT_2,
            ),
        };
        let (bx, by) = (2.0 * cx - kx, 2.0 * cy - ky);
        unsafe {
            self.rim_lit.SetStartPoint(Vector2 { X: kx, Y: ky });
            self.rim_lit.SetEndPoint(Vector2 {
                X: kx + ux * reach,
                Y: ky + uy * reach,
            });
            self.rim_back.SetStartPoint(Vector2 { X: bx, Y: by });
            self.rim_back.SetEndPoint(Vector2 {
                X: bx - ux * reach,
                Y: by - uy * reach,
            });
        }
        let rings: &[(f32, f32)] = if height > 30.0 {
            &[(1.0, 0.85), (2.0, 0.14)]
        } else {
            &[(1.0, 0.85)]
        };
        for &(ring, weight) in rings {
            let shape = inset(ring);
            unsafe {
                self.rim_lit.SetOpacity((weight * 0.48 * gain).min(1.0));
                self.context
                    .DrawRoundedRectangle(&shape, &self.rim_lit, 1.0, None);
                self.rim_back.SetOpacity((weight * 0.22 * gain).min(1.0));
                self.context
                    .DrawRoundedRectangle(&shape, &self.rim_back, 1.0, None);
            }
        }
        let ambient = D2D1_COLOR_F {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: (if dark { 0.24 } else { 0.44 } * strength).min(0.65),
        };
        unsafe {
            self.context
                .DrawRoundedRectangle(&inset(1.0), self.color(ambient), 1.0, None)
        };
        Ok(())
    }

    fn text(
        &self,
        layout: &IDWriteTextLayout,
        x: f32,
        y: f32,
        color: D2D1_COLOR_F,
    ) -> windows::core::Result<()> {
        unsafe {
            self.context.DrawTextLayout(
                Vector2 { X: x, Y: y },
                layout,
                self.color(color),
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            )
        };
        Ok(())
    }

    fn clip(&self, area: D2D_RECT_F) {
        unsafe {
            self.context
                .PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
        };
    }

    fn clip_aliased(&self, area: D2D_RECT_F) {
        unsafe {
            self.context
                .PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_ALIASED)
        };
    }

    fn unclip(&self) {
        unsafe { self.context.PopAxisAlignedClip() };
    }

    fn push_opacity(&self, opacity: f32, mask: Option<&ID2D1Brush>, bounds: Option<D2D_RECT_F>) {
        let parameters = D2D1_LAYER_PARAMETERS1 {
            contentBounds: bounds.unwrap_or(D2D_RECT_F {
                left: -1e7,
                top: -1e7,
                right: 1e7,
                bottom: 1e7,
            }),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: windows_numerics::Matrix3x2::identity(),
            opacity,
            opacityBrush: ManuallyDrop::new(mask.cloned()),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe { self.context.PushLayer(&parameters, None) };
        let _ = ManuallyDrop::into_inner(parameters.opacityBrush);
    }

    fn pop(&self) {
        unsafe { self.context.PopLayer() };
    }

    fn bitmap(&self, image: &Image) -> windows::core::Result<ID2D1Bitmap1> {
        unsafe {
            self.context.CreateBitmap(
                D2D_SIZE_U {
                    width: image.width,
                    height: image.height,
                },
                Some(image.pixels.as_ptr().cast()),
                image.width * 4,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                    ..Default::default()
                },
            )
        }
    }

    fn image(&self, bitmap: &ID2D1Bitmap1, area: D2D_RECT_F) {
        unsafe {
            self.context.DrawBitmap(
                bitmap,
                Some(&area),
                1.0,
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            )
        };
    }
}

fn dip_to_surface_rect(r: D2D_RECT_F, scale: f32) -> windows::Win32::Foundation::RECT {
    windows::Win32::Foundation::RECT {
        left: ((r.left + SHADOW_PAD) * scale).floor() as i32 - 1,
        top: ((r.top + SHADOW_PAD) * scale).floor() as i32 - 1,
        right: ((r.right + SHADOW_PAD) * scale).ceil() as i32 + 1,
        bottom: ((r.bottom + SHADOW_PAD) * scale).ceil() as i32 + 1,
    }
}

fn surface_rect_to_dip(r: windows::Win32::Foundation::RECT, scale: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left as f32 / scale - SHADOW_PAD - 1.0,
        top: r.top as f32 / scale - SHADOW_PAD - 1.0,
        right: r.right as f32 / scale - SHADOW_PAD + 1.0,
        bottom: r.bottom as f32 / scale - SHADOW_PAD + 1.0,
    }
}

fn stops(
    context: &ID2D1DeviceContext,
    colors: &[(f32, D2D1_COLOR_F)],
) -> windows::core::Result<ID2D1GradientStopCollection> {
    let stops: Vec<D2D1_GRADIENT_STOP> = colors
        .iter()
        .map(|&(position, color)| D2D1_GRADIENT_STOP { position, color })
        .collect();
    let target: &ID2D1RenderTarget = context;
    unsafe { target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
}

fn rounded(area: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: area,
        radiusX: radius,
        radiusY: radius,
    }
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn position_x(layout: &IDWriteTextLayout, position: usize) -> windows::core::Result<f32> {
    let (mut x, mut y) = (0.0, 0.0);
    let mut metrics = DWRITE_HIT_TEST_METRICS::default();
    unsafe { layout.HitTestTextPosition(position as u32, false, &mut x, &mut y, &mut metrics) }?;
    Ok(x)
}

fn dialog_badge_index(kind: DialogKind) -> usize {
    match kind {
        DialogKind::Open => 0,
        DialogKind::Save => 1,
        DialogKind::Folder => 2,
    }
}

fn dialog_pill_colors(theme: Theme) -> (D2D1_COLOR_F, D2D1_COLOR_F, D2D1_COLOR_F) {
    if theme.high_contrast {
        (theme.selection, theme.selected_text, theme.selected_text)
    } else if theme.dark {
        (
            D2D1_COLOR_F {
                a: 0.22,
                ..theme.accent
            },
            D2D1_COLOR_F {
                a: 0.45,
                ..theme.accent
            },
            color(0.48, 0.78, 1.0, 1.0),
        )
    } else {
        (
            D2D1_COLOR_F {
                a: 0.13,
                ..theme.accent
            },
            D2D1_COLOR_F {
                a: 0.30,
                ..theme.accent
            },
            theme.accent,
        )
    }
}

fn text_width(layout: &IDWriteTextLayout) -> windows::core::Result<f32> {
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe { layout.GetMetrics(&mut metrics) }?;
    Ok(metrics.widthIncludingTrailingWhitespace)
}

fn plain(character: char) -> char {
    let base = character.nfd().next().unwrap_or(character);
    let base = match base {
        'đ' | 'Đ' => 'd',
        other => other,
    };
    base.to_lowercase().next().unwrap_or(base)
}

fn matched_ranges(name: &str, query: &str) -> Vec<DWRITE_TEXT_RANGE> {
    let parsed = crate::catalog::Query::parse(query);
    let query = if parsed.extensions.is_empty() {
        query
    } else {
        parsed.text.as_str()
    };
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let hay: Vec<char> = name.chars().collect();
    let folded: Vec<char> = hay.iter().copied().map(plain).collect();
    let needle: Vec<char> = trimmed.chars().map(plain).collect();
    let mut positions = if let Some(found) = fuzzy::match_positions(&needle, &folded) {
        found
    } else {
        let mut combined = Vec::new();
        for token in trimmed.split_whitespace() {
            let token_chars: Vec<char> = token.chars().map(plain).collect();
            if let Some(found) = fuzzy::match_positions(&token_chars, &folded) {
                combined.extend(found);
            }
        }
        combined
    };
    if positions.is_empty() {
        return Vec::new();
    }
    positions.sort_unstable();
    positions.dedup();
    let mut utf16_offsets = Vec::with_capacity(hay.len() + 1);
    let mut offset = 0u32;
    for ch in &hay {
        utf16_offsets.push(offset);
        offset += ch.len_utf16() as u32;
    }
    utf16_offsets.push(offset);
    let mut ranges = Vec::new();
    let mut run_start = positions[0];
    let mut run_end = positions[0];
    for &pos in &positions[1..] {
        if pos == run_end + 1 {
            run_end = pos;
        } else {
            ranges.push(DWRITE_TEXT_RANGE {
                startPosition: utf16_offsets[run_start],
                length: utf16_offsets[run_end + 1] - utf16_offsets[run_start],
            });
            run_start = pos;
            run_end = pos;
        }
    }
    ranges.push(DWRITE_TEXT_RANGE {
        startPosition: utf16_offsets[run_start],
        length: utf16_offsets[run_end + 1] - utf16_offsets[run_start],
    });
    ranges
}

fn glyph_tile(key: &str) -> Option<(Symbol, u32)> {
    match key {
        "glyph:web" => Some((Symbol::Globe, 0x0A84FF)),
        "glyph:bookmark" => Some((Symbol::Bookmark, 0xFF9F0A)),
        "glyph:calc" => Some((Symbol::Calculator, 0x636366)),
        "glyph:dict" => Some((Symbol::Book, 0x5856D6)),
        _ if key.starts_with("glyph:") => Some((Symbol::Bolt, 0xAF52DE)),
        _ => None,
    }
}

fn mode_tile(painter: &Painter, index: usize, area: D2D_RECT_F) -> windows::core::Result<()> {
    let (symbol, tint) = MODE_TILES[index];
    let middle = (area.top + area.bottom) / 2.0;
    let half = MODE_TILE / 2.0;
    painter.tile(
        symbol,
        rect(area.left + 24.0 - half, middle - half, MODE_TILE, MODE_TILE),
        tint,
    )
}

fn icon_source(item: &Candidate) -> (String, Source) {
    let target = item.target.to_string_lossy().into_owned();
    match item.kind {
        Kind::Action => match crate::actions::icon_path(&target) {
            Some(path) => (format!("file:{path}"), Source::Path(OsString::from(path))),
            None => (format!("glyph:{target}"), Source::Path(OsString::new())),
        },
        Kind::Web => ("glyph:web".to_owned(), Source::Path(OsString::new())),
        Kind::Bookmark => ("glyph:bookmark".to_owned(), Source::Path(OsString::new())),
        Kind::Calc => ("glyph:calc".to_owned(), Source::Path(OsString::new())),
        Kind::Dict => ("glyph:dict".to_owned(), Source::Path(OsString::new())),
        Kind::Application => (
            format!("app:{target}"),
            item.shell_item
                .clone()
                .map_or_else(|| Source::Path(item.target.clone()), Source::Item),
        ),
        Kind::Directory => ("<dir>".to_owned(), Source::Path(item.target.clone())),
        Kind::File => {
            let extension = Path::new(&item.target)
                .extension()
                .map(|extension| extension.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let own = extension.is_empty()
                || matches!(
                    extension.as_str(),
                    "exe" | "lnk" | "ico" | "url" | "msc" | "cpl" | "scr" | "appref-ms"
                );
            let key = if own {
                format!("file:{target}")
            } else {
                format!(".{extension}")
            };
            (key, Source::Path(item.target.clone()))
        }
    }
}

fn compute_chip_rects(
    factory: &IDWriteFactory,
    format: &IDWriteTextFormat,
    lang: Language,
) -> windows::core::Result<Vec<D2D_RECT_F>> {
    let mut text_widths = Vec::with_capacity(CHIPS.len());
    for category in CHIPS {
        let label = utf16(category.chip(lang));
        let measure = unsafe { factory.CreateTextLayout(&label, format, 1000.0, CHIP_HALF * 2.0) }?;
        text_widths.push(text_width(&measure)?);
    }
    let available = WIDTH - 20.0 - PAD;
    let total_text: f32 = text_widths.iter().sum();
    let count = CHIPS.len() as f32;
    let gaps = (CHIPS.len().saturating_sub(1)) as f32;
    let (mut pad, mut gap) = (24.0f32, 8.0f32);
    if total_text + pad * count + gap * gaps > available {
        let slack = (available - total_text).max(0.0);
        gap = (slack * 0.18 / gaps.max(1.0)).clamp(4.0, 8.0);
        pad = ((slack - gap * gaps) / count).clamp(10.0, 24.0);
    }
    let mut areas = Vec::with_capacity(CHIPS.len());
    let mut x = 20.0;
    for tw in text_widths {
        let width = tw + pad;
        let area = rect(x, CHIP_CENTER - CHIP_HALF, width, CHIP_HALF * 2.0);
        if area.right > WIDTH - PAD {
            break;
        }
        areas.push(area);
        x = area.right + gap;
    }
    Ok(areas)
}

#[cfg(test)]
fn chip_rects(fonts: &Fonts, lang: Language) -> windows::core::Result<Vec<D2D_RECT_F>> {
    compute_chip_rects(&fonts.factory, &fonts.chip, lang)
}

fn capture_lost(hwnd: HWND, new_capture: LPARAM) -> bool {
    new_capture != hwnd as LPARAM
}

fn point(l: LPARAM) -> (i32, i32) {
    (l as u16 as i16 as i32, (l >> 16) as u16 as i16 as i32)
}

fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut client = RECT::default();
    unsafe { GetClientRect(hwnd, &mut client) };
    (client.right.max(1), client.bottom.max(1))
}

fn composition(edit: HWND) -> Vec<u16> {
    let context = unsafe { ImmGetContext(edit) };
    if context.is_null() {
        return Vec::new();
    }
    let bytes = unsafe { ImmGetCompositionStringW(context, GCS_COMPSTR, null_mut(), 0) };
    let mut text = vec![0u16; (bytes.max(0) as usize) / 2];
    if !text.is_empty() {
        unsafe {
            ImmGetCompositionStringW(
                context,
                GCS_COMPSTR,
                text.as_mut_ptr().cast(),
                (text.len() * 2) as u32,
            )
        };
    }
    unsafe { ImmReleaseContext(edit, context) };
    text
}

fn blend(a: D2D1_COLOR_F, b: D2D1_COLOR_F, t: f32) -> D2D1_COLOR_F {
    let t = t.clamp(0.0, 1.0);
    D2D1_COLOR_F {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn system_color(index: SYS_COLOR_INDEX) -> D2D1_COLOR_F {
    let value = unsafe { GetSysColor(index) };
    color(
        (value & 0xff) as f32 / 255.0,
        ((value >> 8) & 0xff) as f32 / 255.0,
        ((value >> 16) & 0xff) as f32 / 255.0,
        1.0,
    )
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn adaptive_tint(theme: Theme, luminance: f32) -> D2D1_COLOR_F {
    let mut tint = theme.panel;
    if theme.glass {
        let level = theme.glass_tint.clamp(0.0, 1.0);
        tint.a = match (theme.dark, theme.liquid) {
            (false, true) => {
                let base = lerp_f32(0.16, 0.78, level);
                let span = lerp_f32(0.14, 0.18, level);
                base + ((0.70 - luminance) / 0.60).clamp(0.0, 1.0) * span
            }
            (false, false) => {
                let base = lerp_f32(0.24, 0.78, level);
                let span = lerp_f32(0.16, 0.16, level);
                base + ((0.70 - luminance) / 0.60).clamp(0.0, 1.0) * span
            }
            (true, true) => {
                let base = lerp_f32(0.16, 0.66, level);
                let span = lerp_f32(0.22, 0.24, level);
                base + ((luminance - 0.25) / 0.65).clamp(0.0, 1.0) * span
            }
            (true, false) => {
                let base = lerp_f32(0.24, 0.72, level);
                let span = lerp_f32(0.20, 0.22, level);
                base + ((luminance - 0.30) / 0.55).clamp(0.0, 1.0) * span
            }
        };
    }
    tint
}

fn uses_lens(theme: Theme) -> bool {
    theme.glass && theme.liquid
}

fn theme(style: GlassStyle, dark: bool, glass_tint: u8) -> Theme {
    let level = (glass_tint.min(100) as f32) / 100.0;
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let high_contrast = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            (&mut contrast as *mut HIGHCONTRASTW).cast(),
            0,
        )
    } != 0
        && contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
    if high_contrast {
        let window = system_color(COLOR_WINDOW);
        let text = system_color(COLOR_WINDOWTEXT);
        return Theme {
            glass: false,
            dark: true,
            liquid: false,
            high_contrast: true,
            glass_tint: 1.0,
            blur: 0.0,
            vibrance: 1.0,
            rim_strength: 0.0,
            bar_top: window,
            bar_bottom: window,
            panel: window,
            text,
            field_text: text,
            muted: text,
            placeholder: system_color(COLOR_GRAYTEXT),
            selection: system_color(COLOR_HIGHLIGHT),
            selected_text: system_color(COLOR_HIGHLIGHTTEXT),
            accent: system_color(COLOR_HIGHLIGHT),
            chip: system_color(COLOR_BTNFACE),
            tile: system_color(COLOR_BTNFACE),
            optics: Optics::default(),
        };
    }
    let white = |a| color(1.0, 1.0, 1.0, a);
    match (style, dark) {
        (GlassStyle::Standard, true) => Theme {
            glass: true,
            dark: true,
            liquid: false,
            high_contrast: false,
            glass_tint: level,
            blur: lerp_f32(14.0, 28.0, level),
            vibrance: 1.55,
            rim_strength: 0.85,
            bar_top: color(0.0, 0.0, 0.0, lerp_f32(0.42, 0.86, level)),
            bar_bottom: color(0.08, 0.07, 0.07, lerp_f32(0.28, 0.72, level)),
            panel: color(0.08, 0.07, 0.08, 0.54),
            text: white(0.96),
            field_text: white(0.98),
            muted: white(0.70),
            placeholder: white(0.56),
            selection: white(0.14),
            selected_text: white(1.0),
            accent: color(0.04, 0.45, 0.96, 1.0),
            chip: white(0.08),
            tile: white(0.09),
            optics: Optics::default(),
        },
        (GlassStyle::Standard, false) => Theme {
            glass: true,
            dark: false,
            liquid: false,
            high_contrast: false,
            glass_tint: level,
            blur: lerp_f32(14.0, 28.0, level),
            vibrance: 1.50,
            rim_strength: 0.95,
            bar_top: color(1.0, 1.0, 1.0, lerp_f32(0.10, 0.36, level)),
            bar_bottom: color(0.96, 0.97, 0.99, lerp_f32(0.04, 0.22, level)),
            panel: color(0.975, 0.982, 0.996, 0.66),
            text: color(0.05, 0.06, 0.09, 0.96),
            field_text: color(0.03, 0.04, 0.07, 0.98),
            muted: color(0.14, 0.17, 0.23, 0.86),
            placeholder: color(0.20, 0.24, 0.30, 0.68),
            selection: color(0.04, 0.45, 0.96, 0.16),
            selected_text: white(1.0),
            accent: color(0.04, 0.45, 0.96, 1.0),
            chip: color(0.0, 0.0, 0.0, 0.075),
            tile: color(0.0, 0.0, 0.0, 0.08),
            optics: Optics::default(),
        },
        (GlassStyle::Liquid, true) => Theme {
            glass: true,
            dark: true,
            liquid: true,
            high_contrast: false,
            glass_tint: level,
            blur: 24.0,
            vibrance: lerp_f32(1.55, 1.38, level),
            rim_strength: lerp_f32(1.30, 1.12, level),
            bar_top: color(0.05, 0.06, 0.09, 0.60),
            bar_bottom: color(0.07, 0.08, 0.12, 0.44),
            panel: color(0.06, 0.07, 0.10, 0.50),
            text: white(0.97),
            field_text: white(0.99),
            muted: white(0.76),
            placeholder: white(0.60),
            selection: white(0.16),
            selected_text: white(1.0),
            accent: color(0.08, 0.52, 1.0, 1.0),
            chip: white(0.10),
            tile: white(0.11),
            optics: Optics {
                refract: lerp_f32(22.0, 15.0, level),
                band: 20.0,
                bar_frost: lerp_f32(0.18, 1.65, level.powf(0.68)),
                panel_frost: lerp_f32(0.48, 1.90, level.powf(0.76)),
                magnify: lerp_f32(0.075, 0.045, level),
                split: lerp_f32(0.09, 0.04, level),
                sheen: 1.0,
                tint: 0.94,
            },
        },
        (GlassStyle::Liquid, false) | (GlassStyle::Light, _) => Theme {
            glass: true,
            dark: false,
            liquid: true,
            high_contrast: false,
            glass_tint: level,
            blur: 24.0,
            vibrance: lerp_f32(1.50, 1.35, level),
            rim_strength: lerp_f32(1.32, 1.14, level),
            bar_top: color(0.985, 0.99, 1.0, 0.72),
            bar_bottom: color(0.955, 0.965, 0.985, 0.60),
            panel: color(0.975, 0.982, 0.996, 0.72),
            text: color(0.05, 0.06, 0.09, 0.96),
            field_text: color(0.03, 0.04, 0.07, 0.98),
            muted: color(0.14, 0.17, 0.23, 0.86),
            placeholder: color(0.20, 0.24, 0.30, 0.68),
            selection: color(0.04, 0.45, 0.96, 0.16),
            selected_text: white(1.0),
            accent: color(0.04, 0.45, 0.96, 1.0),
            chip: color(0.0, 0.0, 0.0, 0.075),
            tile: color(0.0, 0.0, 0.0, 0.08),
            optics: Optics {
                refract: lerp_f32(22.0, 15.0, level),
                band: 20.0,
                bar_frost: lerp_f32(0.18, 1.65, level.powf(0.68)),
                panel_frost: lerp_f32(0.48, 1.92, level.powf(0.76)),
                magnify: lerp_f32(0.075, 0.045, level),
                split: lerp_f32(0.09, 0.04, level),
                sheen: 1.0,
                tint: 0.94,
            },
        },
        (GlassStyle::Lite, true) => Theme {
            glass: false,
            dark: true,
            liquid: false,
            high_contrast: false,
            glass_tint: 1.0,
            blur: 0.0,
            vibrance: 1.0,
            rim_strength: 0.42,
            bar_top: color(0.12, 0.12, 0.14, 0.98),
            bar_bottom: color(0.10, 0.10, 0.12, 0.98),
            panel: color(0.10, 0.10, 0.12, 0.98),
            text: white(0.95),
            field_text: white(0.96),
            muted: white(0.56),
            placeholder: white(0.48),
            selection: white(0.12),
            selected_text: white(1.0),
            accent: color(0.04, 0.45, 0.96, 1.0),
            chip: white(0.08),
            tile: white(0.09),
            optics: Optics::default(),
        },
        (GlassStyle::Lite, false) => Theme {
            glass: false,
            dark: false,
            liquid: false,
            high_contrast: false,
            glass_tint: 1.0,
            blur: 0.0,
            vibrance: 1.0,
            rim_strength: 0.55,
            bar_top: color(0.98, 0.985, 0.995, 0.98),
            bar_bottom: color(0.95, 0.96, 0.98, 0.98),
            panel: color(0.96, 0.97, 0.985, 0.98),
            text: color(0.07, 0.08, 0.10, 0.96),
            field_text: color(0.05, 0.06, 0.08, 0.98),
            muted: color(0.24, 0.27, 0.32, 0.76),
            placeholder: color(0.28, 0.31, 0.37, 0.60),
            selection: color(0.04, 0.45, 0.96, 0.14),
            selected_text: white(1.0),
            accent: color(0.04, 0.45, 0.96, 1.0),
            chip: color(0.0, 0.0, 0.0, 0.06),
            tile: color(0.0, 0.0, 0.0, 0.07),
            optics: Optics::default(),
        },
    }
}

fn direct_path_candidate(query: &str) -> Option<Candidate> {
    let trimmed = query.trim();
    let cleaned = trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(trimmed)
        .trim();
    let expanded = expand_path_variables(cleaned);
    let cleaned = expanded.as_deref().unwrap_or(cleaned);
    if cleaned.is_empty() || (!cleaned.contains('\\') && !cleaned.contains('/')) {
        return None;
    }
    let path = Path::new(cleaned);
    if !path.is_absolute() || std::fs::symlink_metadata(path).is_err() {
        return None;
    }
    launcher::from_path(PathBuf::from(cleaned))
}

fn resolve_scope(raw: &str) -> Option<PathBuf> {
    let expanded = expand_path_variables(raw).unwrap_or_else(|| raw.to_owned());
    let mut text = expanded.replace('/', "\\");
    if text.len() == 2 && text.ends_with(':') {
        text.push('\\');
    }
    let path = PathBuf::from(text);
    (path.is_absolute() && walk::letter_of(&path).is_some()).then_some(path)
}

fn uses_network_drives(query: &str, letters: u32) -> bool {
    let scope = match content::ContentQuery::parse(query) {
        Some(content) => content.scope,
        None => filters::parse(query).and_then(|filters| filters.scope),
    };
    scope.is_none_or(|raw| {
        resolve_scope(&raw)
            .and_then(|path| walk::letter_of(&path))
            .is_some_and(|letter| letters & (1 << (letter - b'A')) != 0)
    })
}

fn content_files(
    query: &content::ContentQuery,
    local_index: &mut Option<broker::LocalIndex>,
    extra: &mut walk::ExtraDrives,
    active: impl Fn() -> bool,
) -> Vec<PathBuf> {
    let extensions = &query.extensions;
    let scope = match query.scope.as_deref() {
        None => None,
        Some(raw) => match resolve_scope(raw) {
            Some(path) => Some(path),
            None => return Vec::new(),
        },
    };
    let scope = scope.as_deref();
    let network = extra.content_candidates(extensions, scope, EXTRA_CONTENT_LIMIT);
    if scope
        .and_then(walk::letter_of)
        .is_some_and(walk::is_network)
    {
        return network;
    }
    let mut candidates = match broker::content_candidates(extensions, scope) {
        Ok(paths) if !paths.is_empty() => paths,
        _ => crate::pipe::process_elevated()
            .unwrap_or(false)
            .then(|| {
                local_index
                    .get_or_insert_with(broker::LocalIndex::new)
                    .content_candidates(extensions, scope)
                    .ok()
            })
            .flatten()
            .filter(|paths| scope.is_none() || !paths.is_empty())
            .unwrap_or_else(|| match scope {
                Some(folder) => content::files_in_while(folder, extensions, active),
                None => content::fallback_user_files(extensions),
            }),
    };
    candidates.extend(network);
    candidates
}

fn rank_files<'a>(
    query: &str,
    files: impl Iterator<Item = &'a Candidate>,
    learned: &Learned,
    usage: &Usage,
) -> Vec<Candidate> {
    let keywords = filters::keywords(query);
    if keywords.trim().is_empty() {
        return files.cloned().collect();
    }
    launcher::ranked_with(&keywords, files, learned, usage)
}

fn with_extra(
    raw: io::Result<Vec<(PathBuf, bool)>>,
    extra: Vec<(PathBuf, bool)>,
) -> io::Result<Vec<(PathBuf, bool)>> {
    match raw {
        Ok(mut items) => {
            items.extend(extra);
            Ok(items)
        }
        Err(error) if extra.is_empty() => Err(error),
        Err(_) => Ok(extra),
    }
}

pub fn file_request<T>(
    query: &str,
    run: impl FnOnce(&broker::CliQuery<'_>) -> io::Result<Vec<T>>,
) -> io::Result<Vec<T>> {
    let Some(filters) = filters::parse(query) else {
        return run(&broker::launcher_query(query));
    };
    if !filters.is_searchable() {
        return Ok(Vec::new());
    }
    let scope = match filters.scope.as_deref() {
        None => None,
        Some(raw) => match resolve_scope(raw) {
            Some(path) => Some(path),
            None => return Ok(Vec::new()),
        },
    };
    let mut req = broker::launcher_query(&filters.terms);
    req.kind = filters.kind;
    req.scope = scope.as_deref();
    req.min_size = filters.min_size;
    req.max_size = filters.max_size;
    req.modified_after = filters.modified_after;
    req.modified_before = filters.modified_before;
    if filters.terms.trim().is_empty() {
        req.sort = SortBy::Modified;
    }
    run(&req)
}

fn expand_path_variables(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = text;
    if let Some(after) = text.strip_prefix('~')
        && (after.is_empty() || after.starts_with(['\\', '/']))
    {
        out.push_str(&std::env::var("USERPROFILE").ok()?);
        rest = after;
    }
    let mut changed = !out.is_empty();
    while let Some(open) = rest.find('%') {
        let Some(length) = rest[open + 1..].find('%') else {
            break;
        };
        let name = &rest[open + 1..open + 1 + length];
        let value = (!name.is_empty() && !name.contains(['\\', '/', ' ']))
            .then(|| std::env::var(name).ok())
            .flatten();
        match value {
            Some(value) => {
                out.push_str(&rest[..open]);
                out.push_str(&value);
                rest = &rest[open + length + 2..];
                changed = true;
            }
            None => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    changed.then_some(out)
}

fn notice_with_summary(summary: &str, notice: &str) -> String {
    let summary = summary.lines().next().unwrap_or_default().trim();
    let room = 140usize.min(255usize.saturating_sub(notice.encode_utf16().count() + 1));
    if summary.is_empty() || room < 24 {
        return notice.to_owned();
    }
    format!("{notice}\n{}", crate::notes::excerpt(summary, room))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CopyAction {
    Item,
    SelectedText,
}

fn ctrl_c_action(has_selection: bool, auto_selected: bool) -> CopyAction {
    if has_selection && !auto_selected {
        CopyAction::SelectedText
    } else {
        CopyAction::Item
    }
}

pub(crate) fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
    let bytes = text
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    set_clipboard(hwnd, vec![(u32::from(CF_UNICODETEXT), bytes)])
}

fn copy_files_to_clipboard(hwnd: HWND, paths: &[&Path]) -> bool {
    let mut formats = vec![(u32::from(CF_HDROP), file_drop(paths))];
    let drop_effect = unsafe { RegisterClipboardFormatW(wide("Preferred DropEffect").as_ptr()) };
    if drop_effect != 0 {
        formats.push((drop_effect, DROPEFFECT_COPY.to_le_bytes().to_vec()));
    }
    set_clipboard(hwnd, formats)
}

fn file_drop(paths: &[&Path]) -> Vec<u8> {
    let names_offset = size_of::<DROPFILES>() as u32;
    let drop_point_and_client_flag = [0u8; size_of::<POINT>() + size_of::<i32>()];
    let wide_names = 1i32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&names_offset.to_le_bytes());
    bytes.extend_from_slice(&drop_point_and_client_flag);
    bytes.extend_from_slice(&wide_names.to_le_bytes());
    for path in paths {
        for unit in path.as_os_str().encode_wide().chain([0]) {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
    }
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes
}

fn set_clipboard(hwnd: HWND, formats: Vec<(u32, Vec<u8>)>) -> bool {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        let ok = EmptyClipboard() != 0
            && formats
                .iter()
                .all(|(format, data)| place_on_clipboard(*format, data));
        CloseClipboard();
        ok
    }
}

pub(crate) unsafe fn place_on_clipboard(format: u32, data: &[u8]) -> bool {
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, data.len());
        if handle.is_null() {
            return false;
        }
        let locked = GlobalLock(handle) as *mut u8;
        if locked.is_null() {
            GlobalFree(handle);
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), locked, data.len());
        GlobalUnlock(handle);
        if SetClipboardData(format, handle).is_null() {
            GlobalFree(handle);
            return false;
        }
        true
    }
}

fn can_run_as_admin(item: &Candidate, location: Option<&Path>) -> bool {
    let Some(path) = location else {
        return false;
    };
    if !path.is_file() {
        return false;
    }
    if item.kind == Kind::Application {
        return true;
    }
    item.kind == Kind::File
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "exe" | "bat" | "cmd" | "msi" | "msc" | "com"
                )
            })
}

fn shell_verb(path: &Path, verb: &str, invoke_id_list: bool) -> bool {
    let verb = wide(verb);
    let target: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: if invoke_id_list {
            SEE_MASK_INVOKEIDLIST
        } else {
            0
        },
        hwnd: null_mut(),
        lpVerb: verb.as_ptr(),
        lpFile: target.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    (unsafe { ShellExecuteExW(&mut info) }) != 0
}

fn reveal_target(hwnd: HWND, target: &Path) -> bool {
    let raw: Vec<u16> = target.as_os_str().encode_wide().chain([0]).collect();
    if raw.len() <= 1 {
        return false;
    }
    let pidl = unsafe { ILCreateFromPathW(raw.as_ptr()) };
    if !pidl.is_null() {
        let hr = unsafe { SHOpenFolderAndSelectItems(pidl, 0, null(), 0) };
        unsafe { ILFree(pidl) };
        if hr >= 0 {
            return true;
        }
    }
    let path = target.to_string_lossy().replace('"', "");
    let args_str = format!("/select,\"{path}\"");
    if crate::pipe::process_elevated().unwrap_or(false)
        && crate::shell::execute_unelevated(
            std::ffi::OsStr::new("explorer.exe"),
            std::ffi::OsStr::new(&args_str),
            None,
            "open",
            SW_SHOWNORMAL,
        )
    {
        return true;
    }
    let explorer = wide("explorer.exe");
    let open = wide("open");
    let args = wide(&args_str);
    unsafe {
        ShellExecuteW(
            hwnd,
            open.as_ptr(),
            explorer.as_ptr(),
            args.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}

fn open_target(hwnd: HWND, item: &Candidate, lang: Language, confirm_actions: bool) -> bool {
    if matches!(item.kind, Kind::Calc | Kind::Dict) {
        return copy_to_clipboard(hwnd, &item.target.to_string_lossy());
    }
    if item.kind == Kind::Action {
        return crate::actions::run(hwnd, &item.target.to_string_lossy(), lang, confirm_actions);
    }
    let elevated = crate::pipe::process_elevated().unwrap_or(false);
    if item.kind == Kind::Directory {
        if elevated && crate::shell::open_unelevated(&item.target) {
            return true;
        }
        let shell: windows::core::Result<IShellDispatch> =
            unsafe { CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER) };
        let Ok(shell) = shell else { return false };
        let path: Vec<u16> = item.target.encode_wide().collect();
        let mut argument = VARIANT {
            Anonymous: VARIANT_0 {
                Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                    vt: VT_BSTR,
                    Anonymous: VARIANT_0_0_0 {
                        bstrVal: ManuallyDrop::new(BSTR::from_wide(&path)),
                    },
                    ..Default::default()
                }),
            },
        };
        let opened = unsafe { shell.Open(&argument) }.is_ok();
        let _ = unsafe { VariantClear(&mut argument) };
        return opened;
    }
    if elevated {
        let opened = if item.shell_item.is_some() {
            crate::shell::open_apps_folder_unelevated(&item.target)
        } else {
            crate::shell::open_unelevated(&item.target)
        };
        if opened {
            return true;
        }
    }
    let value: Vec<u16> = item.target.encode_wide().chain([0]).collect();
    let open = wide("open");
    if let Some(pidl) = &item.shell_item {
        if value.contains(&u16::from(b'!')) {
            let activate: windows::core::Result<IApplicationActivationManager> = unsafe {
                CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_INPROC_SERVER)
            };
            if activate
                .and_then(|manager| unsafe {
                    manager.ActivateApplication(PCWSTR(value.as_ptr()), PCWSTR::null(), AO_NONE)
                })
                .is_ok()
            {
                return true;
            }
        }
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_INVOKEIDLIST,
            hwnd,
            lpVerb: open.as_ptr(),
            lpIDList: pidl.as_ptr().cast_mut().cast(),
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        (unsafe { ShellExecuteExW(&mut info) }) != 0
    } else {
        unsafe {
            ShellExecuteW(
                hwnd,
                open.as_ptr(),
                value.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as isize
                > 32
        }
    }
}
fn clipboard_history() {
    let key = |key: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        key(VK_LWIN, false),
        key(b'V' as u16, false),
        key(b'V' as u16, true),
        key(VK_LWIN, true),
    ];
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
}

fn composing(edit: HWND) -> bool {
    let context = unsafe { ImmGetContext(edit) };
    if context.is_null() {
        return false;
    }
    let length = unsafe { ImmGetCompositionStringW(context, GCS_COMPSTR, null_mut(), 0) };
    unsafe { ImmReleaseContext(edit, context) };
    length > 0
}

#[cfg(test)]
mod tests {
    use super::{
        CopyAction, Work, can_retry_file_query, ctrl_c_action, direct_path_candidate,
        expand_path_variables, file_drop, file_request, notice_with_summary, query_files,
        rank_files, uses_network_drives, word_start,
    };
    use crate::launcher::from_path_kind;
    use crate::usage::{Learned, Usage};
    use std::io;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};

    #[test]
    fn filter_only_queries_list_every_match_and_keywords_still_rank() {
        let files: Vec<_> = ["report.pdf", "notes.txt"]
            .into_iter()
            .filter_map(|name| from_path_kind(std::path::Path::new(r"D:\Docs").join(name), false))
            .collect();
        let found = |query: &str| {
            let (learned, usage) = (Learned::default(), Usage::default());
            rank_files(query, files.iter(), &learned, &usage)
        };
        for query in [r"in:D:\Docs", "file:", "size:>100mb", "modified:7d"] {
            assert!(found(query) == files, "{query}");
        }
        assert!(found(r"in:D:\Docs report") == files[..1]);
        assert!(found("report") == files[..1]);
    }

    #[test]
    fn file_requests_carry_filters_and_skip_unusable_ones() {
        let scoped = file_request(r"in:d:/Docs size:>1kb report", |req| {
            assert_eq!(req.query, "report");
            assert_eq!(req.scope, Some(std::path::Path::new(r"d:\Docs")));
            assert_eq!(req.min_size, Some(1025));
            Ok(vec![1])
        });
        assert_eq!(scoped.unwrap(), [1]);
        let plain = file_request("report", |req| {
            assert_eq!((req.query, req.scope), ("report", None));
            Ok(vec![2])
        });
        assert_eq!(plain.unwrap(), [2]);
        for query in ["size:>", r"in:\\server\share report"] {
            let skipped = file_request(query, |_| -> io::Result<Vec<u8>> { panic!("{query}") });
            assert!(skipped.unwrap().is_empty());
        }
    }

    #[test]
    fn finished_network_scan_only_repeats_queries_that_can_change() {
        let z = 1 << 25;
        for query in [
            "report",
            r"in:Z:\Docs",
            r"in: budget in:z:\Docs",
            "in: budget",
        ] {
            assert!(uses_network_drives(query, z), "{query}");
        }
        for query in [r"in:D:\Docs report", r"in: budget in:D:\Docs"] {
            assert!(!uses_network_drives(query, z), "{query}");
        }
    }

    #[test]
    fn file_query_survives_six_timeouts_during_first_indexing() {
        let job = Work {
            generation: 1,
            query: "startup.txt".into(),
            start: Instant::now(),
            recent: false,
        };
        let mut attempts = 0;
        let result = query_files(
            &job,
            &AtomicU64::new(1),
            |query| {
                attempts += 1;
                match attempts {
                    1 => Err(io::ErrorKind::NotFound.into()),
                    2..=7 => Err(io::ErrorKind::TimedOut.into()),
                    _ => Ok(query.to_owned()),
                }
            },
            || Some(true),
        );
        assert_eq!(result.unwrap(), job.query);
        assert_eq!(attempts, 8);
    }

    #[test]
    fn file_query_stops_retrying_on_change_expiry_or_service_stop() {
        let latest = AtomicU64::new(1);
        let job = Work {
            generation: 1,
            query: "startup.txt".into(),
            start: Instant::now(),
            recent: false,
        };
        let mut attempts = 0;
        let mut busy = |_: &str| -> io::Result<()> {
            attempts += 1;
            Err(io::ErrorKind::TimedOut.into())
        };
        assert!(query_files(&job, &latest, &mut busy, || Some(false)).is_err());
        latest.store(2, Ordering::Relaxed);
        assert!(query_files(&job, &latest, &mut busy, || Some(true)).is_err());
        assert_eq!(attempts, 1);
        let timeout = io::Error::from(io::ErrorKind::TimedOut);
        assert!(can_retry_file_query(&timeout, Duration::from_secs(27)));
        assert!(!can_retry_file_query(&timeout, Duration::from_secs(90)));
        assert!(!can_retry_file_query(
            &io::ErrorKind::NotFound.into(),
            Duration::from_secs(2)
        ));
        assert!(!can_retry_file_query(
            &io::ErrorKind::PermissionDenied.into(),
            Duration::ZERO
        ));
    }

    #[test]
    fn ctrl_c_copies_selected_item_unless_user_explicitly_selected_text() {
        assert_eq!(ctrl_c_action(false, false), CopyAction::Item);
        assert_eq!(ctrl_c_action(true, true), CopyAction::Item);
        assert_eq!(ctrl_c_action(true, false), CopyAction::SelectedText);
        assert_eq!(ctrl_c_action(false, true), CopyAction::Item);
    }

    #[test]
    fn typed_paths_expand_environment_variables_and_home() {
        let home = std::env::var("USERPROFILE").unwrap();
        let windows = std::env::var("WINDIR").unwrap();
        assert_eq!(expand_path_variables("~").as_deref(), Some(home.as_str()));
        assert_eq!(
            expand_path_variables("~\\Downloads"),
            Some(format!("{home}\\Downloads"))
        );
        assert_eq!(
            expand_path_variables("%windir%\\System32"),
            Some(format!("{windows}\\System32"))
        );
        assert_eq!(
            expand_path_variables("\"%WinDir%\" and 50%"),
            Some(format!("\"{windows}\" and 50%"))
        );
        assert_eq!(expand_path_variables("~abc"), None);
        assert_eq!(expand_path_variables("50% off 20%"), None);
        assert_eq!(expand_path_variables("%GONAVO_MISSING_VARIABLE%\\x"), None);
        assert_eq!(expand_path_variables("plain words"), None);
        assert!(direct_path_candidate("%WINDIR%").is_some());
        assert!(direct_path_candidate("%windir%\\System32").is_some());
        assert!(direct_path_candidate("\"%windir%\"").is_some());
        assert!(direct_path_candidate("~").is_some());
        assert!(direct_path_candidate("%GONAVO_MISSING_VARIABLE%").is_none());
    }
    use std::path::Path;
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows_sys::Win32::UI::Shell::DragQueryFileW;

    #[test]
    fn copied_files_read_back_through_the_shell_drop_list() {
        let paths = [
            Path::new(r"C:\Windows"),
            Path::new(r"D:\Tài liệu\ảnh chụp 1.png"),
        ];
        let bytes = file_drop(&paths);
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            assert!(!handle.is_null());
            let locked = GlobalLock(handle) as *mut u8;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), locked, bytes.len());
            GlobalUnlock(handle);
            assert_eq!(DragQueryFileW(handle, u32::MAX, std::ptr::null_mut(), 0), 2);
            for (index, path) in paths.iter().enumerate() {
                let length = DragQueryFileW(handle, index as u32, std::ptr::null_mut(), 0);
                let mut name = vec![0u16; length as usize + 1];
                let copied =
                    DragQueryFileW(handle, index as u32, name.as_mut_ptr(), name.len() as u32);
                assert_eq!(copied, length);
                assert_eq!(
                    String::from_utf16_lossy(&name[..length as usize]),
                    path.to_string_lossy()
                );
            }
            GlobalFree(handle);
        }
    }

    #[test]
    fn adds_the_release_summary_to_update_notices_within_the_balloon_limit() {
        let notice = "Phiên bản v0.2.22 đã sẵn sàng. Bấm vào đây để xem và cài đặt.";
        assert_eq!(notice_with_summary("", notice), notice);
        assert_eq!(
            notice_with_summary("Có trang Cập nhật mới.\nDòng sau.", notice),
            format!("{notice}\nCó trang Cập nhật mới.")
        );
        let long = notice_with_summary(&"Tóm tắt rất dài. ".repeat(40), notice);
        assert!(long.starts_with(notice));
        assert!(long.ends_with('\u{2026}'));
        assert!(long.encode_utf16().count() <= 255);
        let crowded = "x".repeat(240);
        assert_eq!(notice_with_summary("Tóm tắt", &crowded), crowded);
    }

    fn start(text: &str) -> usize {
        let units: Vec<u16> = text.encode_utf16().collect();
        word_start(&units, units.len())
    }

    #[test]
    fn deletes_the_previous_word_and_trailing_spaces() {
        assert_eq!(start("báo cáo"), "báo ".encode_utf16().count());
        assert_eq!(start("báo cáo  "), "báo ".encode_utf16().count());
        assert_eq!(start("genshin"), 0);
        assert_eq!(start(""), 0);
    }

    #[test]
    fn treats_punctuation_as_its_own_word() {
        assert_eq!(start("report.pdf"), "report.".encode_utf16().count());
        assert_eq!(start("report."), "report".encode_utf16().count());
    }

    #[test]
    fn resolves_existing_absolute_paths_including_quoted_paths() {
        let dir = std::env::temp_dir();
        let raw = dir.to_string_lossy().into_owned();
        assert!(super::direct_path_candidate(&raw).is_some());
        assert!(super::direct_path_candidate(&format!("\"{raw}\"")).is_some());
        assert!(super::direct_path_candidate("relative\\path").is_none());
        assert!(super::direct_path_candidate(r"Z:\definitely_missing_gonavo_path").is_none());
    }

    #[test]
    fn allows_admin_elevation_only_for_executable_files_and_desktop_apps() {
        let exe = std::env::current_exe().unwrap();
        let dir = std::env::temp_dir();
        let file_exe = crate::launcher::Candidate {
            name: "tool.exe".to_owned(),
            detail: String::new(),
            kind: crate::launcher::Kind::File,
            target: exe.clone().into_os_string(),
            shell_item: None,
            keywords: "",
        };
        let folder = crate::launcher::Candidate {
            name: "temp".to_owned(),
            detail: String::new(),
            kind: crate::launcher::Kind::Directory,
            target: dir.clone().into_os_string(),
            shell_item: None,
            keywords: "",
        };
        assert!(super::can_run_as_admin(&file_exe, Some(&exe)));
        assert!(!super::can_run_as_admin(&folder, Some(&dir)));
        assert!(!super::can_run_as_admin(&file_exe, None));
    }

    fn write_bmp(path: &std::path::Path, width: i32, height: i32, bgra: &[u8]) {
        let mut out = Vec::with_capacity(54 + bgra.len());
        let file_size = (54 + bgra.len()) as u32;
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&file_size.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&(-height).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(bgra.len() as u32).to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(bgra);
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn filter_chips_all_fit_without_dropping_in_every_language() {
        let languages = [
            super::Language::En,
            super::Language::Vi,
            super::Language::ZhCn,
            super::Language::Ja,
            super::Language::Ru,
            super::Language::Ko,
            super::Language::Es,
            super::Language::Fr,
            super::Language::De,
        ];
        for lang in languages {
            let fonts = super::Fonts::new(lang).unwrap();
            let areas = super::chip_rects(&fonts, lang).unwrap();
            assert_eq!(
                areas.len(),
                super::CHIPS.len(),
                "some filter chips were dropped in {lang:?}"
            );
            for (index, (category, area)) in super::CHIPS.iter().zip(&areas).enumerate() {
                assert!(
                    area.left >= 20.0 && area.right <= super::WIDTH - super::PAD,
                    "chip {index} out of bounds in {lang:?}: {area:?}"
                );
                let label = super::utf16(category.chip(lang));
                let measure = fonts
                    .layout(&label, &fonts.chip, 1000.0, super::CHIP_HALF * 2.0)
                    .unwrap();
                let text_w = super::text_width(&measure).unwrap();
                assert!(
                    area.right - area.left >= text_w + 8.0,
                    "chip {index} too narrow for label in {lang:?}"
                );
                if index > 0 {
                    assert!(
                        areas[index - 1].right < area.left,
                        "chip {index} overlaps previous chip in {lang:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn dialog_badge_and_placeholder_fit_in_every_language() {
        let languages = [
            super::Language::En,
            super::Language::Vi,
            super::Language::ZhCn,
            super::Language::Ja,
            super::Language::Ru,
            super::Language::Ko,
            super::Language::Es,
            super::Language::Fr,
            super::Language::De,
        ];
        for lang in languages {
            let fonts = super::Fonts::new(lang).unwrap();
            let ph_w = super::text_width(&fonts.dialog_placeholder).unwrap();
            for kind in [
                super::DialogKind::Open,
                super::DialogKind::Save,
                super::DialogKind::Folder,
            ] {
                let idx = super::dialog_badge_index(kind);
                let pill_w = fonts.dialog_badges[idx].1;
                let left = super::DIALOG_PILL_X + pill_w + 12.0;
                assert!(
                    left + ph_w <= super::WIDTH - 58.0,
                    "dialog badge + placeholder overflow in {lang:?} ({kind:?}): left={left:.1} ph_w={ph_w:.1} > {:.1}",
                    super::WIDTH - 58.0
                );
            }
        }
    }

    #[test]
    fn launcher_ui_renders_every_theme_and_layout_cleanly() {
        use windows::Win32::Foundation::HMODULE;
        use windows::Win32::Graphics::Direct2D::{
            D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
            D2D1_BITMAP_OPTIONS_TARGET, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
            D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_MAP_OPTIONS_READ, D2D1CreateFactory,
            ID2D1Factory1,
        };
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
        };
        use windows::Win32::Graphics::Dxgi::IDXGIDevice;
        use windows::core::Interface;

        let snapshot_dir = std::env::var("GONAVO_UI_SNAPSHOT_DIR")
            .ok()
            .map(std::path::PathBuf::from);
        if let Some(dir) = &snapshot_dir {
            std::fs::create_dir_all(dir).unwrap();
        }

        let mut d3d: Option<ID3D11Device> = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                None,
            )
            .unwrap();
        }
        let dxgi: IDXGIDevice = d3d.unwrap().cast().unwrap();
        let factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
        let device = unsafe { factory.CreateDevice(&dxgi) }.unwrap();
        let dc = unsafe { device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }.unwrap();

        let dpi = 144.0f32;
        let scale = dpi / 96.0;
        let px_w = (super::WIDTH * scale).round() as u32;
        let px_h = (super::HEIGHT * scale).round() as u32;
        let pixel_format = super::D2D1_PIXEL_FORMAT {
            format: super::DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: super::D2D1_ALPHA_MODE_PREMULTIPLIED,
        };
        let target_props = super::D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: pixel_format,
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let stage_props = super::D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: pixel_format,
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let size = super::D2D_SIZE_U {
            width: px_w,
            height: px_h,
        };
        let target = unsafe { dc.CreateBitmap(size, None, 0, &target_props) }.unwrap();
        let stage = unsafe { dc.CreateBitmap(size, None, 0, &stage_props) }.unwrap();
        unsafe {
            dc.SetTarget(&target);
            dc.SetDpi(dpi, dpi);
        }

        let styles = [
            ("standard_dark", super::GlassStyle::Standard, true),
            ("standard_light", super::GlassStyle::Standard, false),
            ("liquid_dark", super::GlassStyle::Liquid, true),
            ("liquid_light", super::GlassStyle::Liquid, false),
            ("lite_dark", super::GlassStyle::Lite, true),
            ("lite_light", super::GlassStyle::Lite, false),
        ];

        for (style_name, style, dark) in styles {
            let theme = super::theme(style, dark, crate::settings::DEFAULT_GLASS_TINT);
            for (lang_name, lang) in [
                ("vi", super::Language::Vi),
                ("en", super::Language::En),
                ("ru", super::Language::Ru),
                ("de", super::Language::De),
            ] {
                if style_name != "standard_dark" && lang_name != "vi" {
                    continue;
                }
                let fonts = super::Fonts::new(lang).unwrap();
                let text = super::strings(lang);
                let items = [
                    super::Candidate {
                        name: "Báo cáo tổng kết quý 4 năm 2026.docx".to_owned(),
                        detail: r"D:\Projects\Documents\Báo cáo nội bộ\Năm 2026\Quý 4\Phòng kế hoạch\Bản nộp cuối".to_owned(),
                        kind: super::Kind::File,
                        target: std::ffi::OsString::from(
                            r"D:\Projects\Documents\Báo cáo tổng kết quý 4 năm 2026.docx",
                        ),
                        shell_item: None,
                        keywords: "",
                    },
                    super::Candidate {
                        name: "Cổng thông tin sinh viên UTH".to_owned(),
                        detail: "portal.ut.edu.vn/dashboard".to_owned(),
                        kind: super::Kind::Bookmark,
                        target: std::ffi::OsString::from("https://portal.ut.edu.vn/dashboard"),
                        shell_item: None,
                        keywords: "",
                    },
                    super::web::site_candidate("yt sơn tùng", lang).unwrap(),
                    super::calc::candidate("200 * 15%", lang).unwrap(),
                    super::Candidate {
                        name: "Visual Studio Code".to_owned(),
                        detail: String::new(),
                        kind: super::Kind::Application,
                        target: std::ffi::OsString::from("Code.exe"),
                        shell_item: None,
                        keywords: "",
                    },
                ];

                let render_frame = |name: &str, mode_view: bool| {
                    unsafe {
                        dc.BeginDraw();
                        dc.Clear(Some(&if theme.dark {
                            super::color(0.11, 0.14, 0.22, 1.0)
                        } else {
                            super::color(0.84, 0.89, 0.96, 1.0)
                        }));
                        dc.SetTextAntialiasMode(super::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    }
                    let painter = super::Painter::new(&dc, theme).unwrap();
                    let bar = super::rect(0.0, 0.0, super::WIDTH, super::BAR);
                    let fill = painter
                        .gradient(
                            (0.0, 0.0),
                            (0.0, super::BAR),
                            &[(0.0, theme.bar_top), (1.0, theme.bar_bottom)],
                        )
                        .unwrap();
                    painter.round_with(bar, super::BAR / 2.0, &fill);
                    if theme.rim_strength > 0.0 {
                        painter
                            .rim(bar, super::BAR / 2.0, theme.rim_strength, None)
                            .unwrap();
                    }
                    let field_text = if mode_view {
                        text.placeholder
                    } else {
                        "bao cao"
                    };
                    let field_layout = fonts
                        .layout(
                            &super::utf16(field_text),
                            &fonts.field,
                            super::WIDTH - super::FIELD_X * 2.0 - 36.0,
                            super::BAR,
                        )
                        .unwrap();
                    painter
                        .text(
                            &field_layout,
                            super::FIELD_X,
                            0.0,
                            if mode_view {
                                theme.placeholder
                            } else {
                                theme.field_text
                            },
                        )
                        .unwrap();
                    if mode_view {
                        painter
                            .symbol(
                                super::Symbol::Gear,
                                super::WIDTH - 38.0,
                                super::BAR / 2.0,
                                super::GEAR_SIZE,
                                theme.muted,
                            )
                            .unwrap();
                    }
                    let panel_bottom = if mode_view {
                        super::PANEL_TOP + 220.0
                    } else {
                        super::HEIGHT - 2.0
                    };
                    let sheet = super::rect(
                        0.0,
                        super::PANEL_TOP,
                        super::WIDTH,
                        panel_bottom - super::PANEL_TOP,
                    );
                    painter
                        .round(sheet, super::PANEL_RADIUS, theme.panel)
                        .unwrap();
                    if theme.rim_strength > 0.0 {
                        painter
                            .rim(sheet, super::PANEL_RADIUS, theme.rim_strength, None)
                            .unwrap();
                    }
                    if mode_view {
                        let modes = [
                            text.mode_apps,
                            text.mode_files,
                            text.mode_actions,
                            text.mode_clipboard,
                        ];
                        for (index, label) in modes.iter().enumerate() {
                            let y = super::PANEL_TOP + 12.0 + index as f32 * super::MODE_ROW;
                            let area = super::rect(
                                super::PAD,
                                y,
                                super::WIDTH - super::PAD * 2.0,
                                super::MODE_ROW,
                            );
                            if index == 0 {
                                painter.round(area, 14.0, theme.selection).unwrap();
                            }
                            let mid = (area.top + area.bottom) / 2.0;
                            super::mode_tile(&painter, index, area).unwrap();
                            let title = fonts
                                .layout(
                                    &super::utf16(label),
                                    &fonts.title,
                                    area.right - 110.0 - (area.left + 58.0),
                                    super::MODE_ROW,
                                )
                                .unwrap();
                            painter
                                .text(&title, area.left + 58.0, area.top, theme.text)
                                .unwrap();
                            let (modifier, key) = super::MODE_SHORTCUTS[index];
                            let right =
                                painter.keycap(&fonts, key, area.right - 16.0, mid).unwrap();
                            let _ = painter.keycap(&fonts, modifier, right - 4.0, mid).unwrap();
                        }
                    } else {
                        let chip_areas = super::chip_rects(&fonts, lang).unwrap();
                        for (idx, (category, &area)) in
                            super::CHIPS.iter().zip(&chip_areas).enumerate()
                        {
                            let on = idx == 0;
                            let mut chip_fill = theme.accent;
                            chip_fill.a = 0.85;
                            painter
                                .round(
                                    area,
                                    super::CHIP_HALF,
                                    if on { chip_fill } else { theme.chip },
                                )
                                .unwrap();
                            let label = super::utf16(category.chip(lang));
                            let layout = fonts
                                .layout(
                                    &label,
                                    &fonts.chip,
                                    area.right - area.left,
                                    super::CHIP_HALF * 2.0,
                                )
                                .unwrap();
                            painter
                                .text(
                                    &layout,
                                    area.left,
                                    area.top,
                                    if on { theme.selected_text } else { theme.text },
                                )
                                .unwrap();
                        }
                        let mut y = super::PANEL_TOP + 54.0;
                        for (idx, item) in items.iter().enumerate() {
                            let area = super::rect(
                                super::PAD,
                                y,
                                super::WIDTH - super::PAD * 2.0,
                                super::ROW,
                            );
                            let active = idx == 0;
                            if active {
                                painter.round(area, 22.0, theme.selection).unwrap();
                            }
                            let mid = area.top + super::ROW / 2.0;
                            let icon = super::rect(
                                area.left + 18.0,
                                mid - super::ICON / 2.0,
                                super::ICON,
                                super::ICON,
                            );
                            let (key, _) = super::icon_source(item);
                            match super::glyph_tile(&key) {
                                Some((symbol, tint)) => painter.tile(symbol, icon, tint).unwrap(),
                                None => painter
                                    .round(icon, super::ICON * 0.225, theme.tile)
                                    .unwrap(),
                            }
                            let x = area.left + 68.0;
                            let right_pad = match (item.kind.is_link(), active) {
                                (true, true) => 56.0,
                                (true, false) | (false, true) => 36.0,
                                (false, false) => 14.0,
                            };
                            let width = area.right - right_pad - x;
                            let title = fonts
                                .layout(&super::utf16(&item.name), &fonts.title, width, 22.0)
                                .unwrap();
                            let title_color = if active && theme.high_contrast {
                                theme.selected_text
                            } else {
                                theme.text
                            };
                            let category = super::Category::of(item);
                            let place = if item.kind == super::Kind::Application {
                                String::new()
                            } else {
                                item.detail.clone()
                            };
                            let subtitle = match (category.noun(lang), place.is_empty()) {
                                ("", _) => place,
                                (noun, true) => noun.to_owned(),
                                (noun, false) => format!("{noun} · {place}"),
                            };
                            let title_top = if subtitle.is_empty() {
                                area.top + (super::ROW - 22.0) / 2.0
                            } else {
                                area.top + 11.0
                            };
                            painter.text(&title, x, title_top, title_color).unwrap();
                            if !subtitle.is_empty() {
                                let sub = fonts.subtitle_layout(&subtitle, width).unwrap();
                                painter.text(&sub, x, area.top + 33.0, theme.muted).unwrap();
                            }
                            if item.kind.is_link() {
                                let arrow = fonts
                                    .layout(
                                        &super::utf16("\u{2197}"),
                                        &fonts.title,
                                        24.0,
                                        super::ROW,
                                    )
                                    .unwrap();
                                unsafe {
                                    arrow
                                        .SetTextAlignment(super::DWRITE_TEXT_ALIGNMENT_TRAILING)
                                        .unwrap();
                                }
                                let arrow_x = if active {
                                    area.right - 64.0
                                } else {
                                    area.right - 38.0
                                };
                                painter
                                    .text(&arrow, arrow_x, area.top, theme.muted)
                                    .unwrap();
                            }
                            if active {
                                let _ = painter
                                    .keycap(&fonts, "\u{21B5}", area.right - 16.0, mid)
                                    .unwrap();
                            }
                            y += super::ROW;
                        }
                    }
                    unsafe { dc.EndDraw(None, None) }.unwrap();
                    unsafe { stage.CopyFromBitmap(None, &target, None) }.unwrap();
                    let mapped = unsafe { stage.Map(D2D1_MAP_OPTIONS_READ) }.unwrap();
                    let mut bgra = Vec::with_capacity((px_w * px_h * 4) as usize);
                    for row in 0..px_h {
                        let ptr = unsafe { mapped.bits.add((row * mapped.pitch) as usize) };
                        let slice = unsafe { std::slice::from_raw_parts(ptr, (px_w * 4) as usize) };
                        bgra.extend_from_slice(slice);
                    }
                    unsafe { stage.Unmap() }.unwrap();
                    assert!(bgra.iter().any(|&b| b != 0));
                    if let Some(dir) = &snapshot_dir {
                        write_bmp(&dir.join(name), px_w as i32, px_h as i32, &bgra);
                    }
                };

                render_frame(
                    &format!("launcher_{style_name}_{lang_name}_search.bmp"),
                    false,
                );
                if style_name == "standard_dark" && lang_name == "vi" {
                    render_frame("launcher_standard_dark_vi_modes.bmp", true);
                }
                if matches!(style_name, "liquid_dark" | "liquid_light") && lang_name == "vi" {
                    unsafe {
                        dc.BeginDraw();
                        dc.Clear(Some(&if theme.dark {
                            super::color(0.11, 0.14, 0.22, 1.0)
                        } else {
                            super::color(0.84, 0.89, 0.96, 1.0)
                        }));
                        dc.SetTextAntialiasMode(super::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    }
                    let painter = super::Painter::new(&dc, theme).unwrap();
                    let bar = super::rect(0.0, 0.0, super::WIDTH, super::BAR);
                    let fill = painter
                        .gradient(
                            (0.0, 0.0),
                            (0.0, super::BAR),
                            &[(0.0, theme.bar_top), (1.0, theme.bar_bottom)],
                        )
                        .unwrap();
                    painter.round_with(bar, super::BAR / 2.0, &fill);
                    let idx = super::dialog_badge_index(super::DialogKind::Save);
                    let pill_w = fonts.dialog_badges[idx].1;
                    let pill = super::rect(
                        super::DIALOG_PILL_X,
                        (super::BAR - super::DIALOG_PILL_H) / 2.0,
                        pill_w,
                        super::DIALOG_PILL_H,
                    );
                    let (p_fill, p_border, p_ink) = super::dialog_pill_colors(theme);
                    painter
                        .round(pill, super::DIALOG_PILL_H / 2.0, p_fill)
                        .unwrap();
                    painter.outline(pill, super::DIALOG_PILL_H / 2.0, p_border, 1.0);
                    painter
                        .symbol(
                            super::Symbol::Folder,
                            pill.left + 10.0 + super::DIALOG_ICON / 2.0,
                            super::BAR / 2.0,
                            super::DIALOG_ICON,
                            p_ink,
                        )
                        .unwrap();
                    painter
                        .text(
                            &fonts.dialog_badges[idx].0,
                            pill.left + 10.0 + super::DIALOG_ICON + 6.0,
                            pill.top - 0.5,
                            p_ink,
                        )
                        .unwrap();
                    painter
                        .text(
                            &fonts.dialog_placeholder,
                            pill.right + 12.0,
                            0.0,
                            theme.placeholder,
                        )
                        .unwrap();
                    painter
                        .symbol(
                            super::Symbol::Gear,
                            super::WIDTH - 38.0,
                            super::BAR / 2.0,
                            super::GEAR_SIZE,
                            theme.muted,
                        )
                        .unwrap();
                    let panel_bottom = super::PANEL_TOP + 220.0;
                    let sheet = super::rect(
                        0.0,
                        super::PANEL_TOP,
                        super::WIDTH,
                        panel_bottom - super::PANEL_TOP,
                    );
                    painter
                        .round(sheet, super::PANEL_RADIUS, theme.panel)
                        .unwrap();
                    painter
                        .text(
                            &fonts.head_open_folders,
                            super::PAD + 10.0,
                            super::PANEL_TOP + 60.0,
                            theme.muted,
                        )
                        .unwrap();
                    unsafe { dc.EndDraw(None, None) }.unwrap();
                    unsafe { stage.CopyFromBitmap(None, &target, None) }.unwrap();
                    let mapped = unsafe { stage.Map(D2D1_MAP_OPTIONS_READ) }.unwrap();
                    let mut bgra = Vec::with_capacity((px_w * px_h * 4) as usize);
                    for row in 0..px_h {
                        let ptr = unsafe { mapped.bits.add((row * mapped.pitch) as usize) };
                        let slice = unsafe { std::slice::from_raw_parts(ptr, (px_w * 4) as usize) };
                        bgra.extend_from_slice(slice);
                    }
                    unsafe { stage.Unmap() }.unwrap();
                    if let Some(dir) = &snapshot_dir {
                        write_bmp(
                            &dir.join(format!("launcher_{style_name}_dialog_vi.bmp")),
                            px_w as i32,
                            px_h as i32,
                            &bgra,
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn liquid_glass_composites_cleanly_over_real_backdrops() {
        use windows::Win32::Foundation::HMODULE;
        use windows::Win32::Graphics::Direct2D::{
            D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
            D2D1_BITMAP_OPTIONS_TARGET, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
            D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_MAP_OPTIONS_READ, D2D1CreateFactory,
            ID2D1Factory1,
        };
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
            D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device,
            ID3D11Texture2D,
        };
        use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
        use windows::Win32::Graphics::Dxgi::IDXGIDevice;
        use windows::core::Interface;

        let snapshot_dir = std::env::var("GONAVO_UI_SNAPSHOT_DIR")
            .ok()
            .map(std::path::PathBuf::from);
        if let Some(dir) = &snapshot_dir {
            std::fs::create_dir_all(dir).unwrap();
        }

        let mut d3d: Option<ID3D11Device> = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                None,
            )
        }
        .unwrap();
        let d3d = d3d.unwrap();
        let dxgi: IDXGIDevice = d3d.cast().unwrap();
        let factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
        let d2d = unsafe { factory.CreateDevice(&dxgi) }.unwrap();
        let dc = unsafe { d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }.unwrap();

        let scale = 1.5f32;
        let dpi = 96.0 * scale;
        let px_w = (super::WINDOW_WIDTH * scale).round() as u32;
        let px_h = (super::WINDOW_HEIGHT * scale).round() as u32;
        let pixel_format = super::D2D1_PIXEL_FORMAT {
            format: super::DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: super::D2D1_ALPHA_MODE_PREMULTIPLIED,
        };
        let target_props = super::D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: pixel_format,
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let stage_props = super::D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: pixel_format,
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let size = super::D2D_SIZE_U {
            width: px_w,
            height: px_h,
        };
        let target = unsafe { dc.CreateBitmap(size, None, 0, &target_props) }.unwrap();
        let stage = unsafe { dc.CreateBitmap(size, None, 0, &stage_props) }.unwrap();
        unsafe {
            dc.SetTarget(&target);
            dc.SetDpi(dpi, dpi);
        }

        let mut lens = super::lens::Lens::new(&d3d).unwrap();
        let glass_desc = D3D11_TEXTURE2D_DESC {
            Width: px_w,
            Height: px_h,
            MipLevels: 1,
            ArraySize: 1,
            Format: super::DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut glass_tex: Option<ID3D11Texture2D> = None;
        unsafe { d3d.CreateTexture2D(&glass_desc, None, Some(&mut glass_tex)) }.unwrap();
        let glass_tex = glass_tex.unwrap();
        let mut glass_stage_desc = glass_desc;
        glass_stage_desc.Usage = D3D11_USAGE_STAGING;
        glass_stage_desc.BindFlags = 0;
        glass_stage_desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut glass_stage: Option<ID3D11Texture2D> = None;
        unsafe { d3d.CreateTexture2D(&glass_stage_desc, None, Some(&mut glass_stage)) }.unwrap();
        let glass_stage = glass_stage.unwrap();
        let ctx = unsafe { d3d.GetImmediateContext() }.unwrap();

        let fonts = super::Fonts::new(super::Language::Vi).unwrap();
        let text = super::strings(super::Language::Vi);
        let items = [
            super::Candidate {
                name: "Báo cáo tổng kết quý 4 năm 2026.docx".to_owned(),
                detail: r"D:\Projects\Documents\Báo cáo nội bộ\Quý 4\Bản nộp cuối".to_owned(),
                kind: super::Kind::File,
                target: std::ffi::OsString::from(
                    r"D:\Projects\Documents\Báo cáo tổng kết quý 4 năm 2026.docx",
                ),
                shell_item: None,
                keywords: "",
            },
            super::Candidate {
                name: "Cổng thông tin sinh viên UTH".to_owned(),
                detail: "portal.ut.edu.vn/dashboard".to_owned(),
                kind: super::Kind::Bookmark,
                target: std::ffi::OsString::from("https://portal.ut.edu.vn/dashboard"),
                shell_item: None,
                keywords: "",
            },
            super::web::site_candidate("yt sơn tùng", super::Language::Vi).unwrap(),
            super::calc::candidate("200 * 15%", super::Language::Vi).unwrap(),
            super::Candidate {
                name: "Visual Studio Code".to_owned(),
                detail: String::new(),
                kind: super::Kind::Application,
                target: std::ffi::OsString::from("Code.exe"),
                shell_item: None,
                keywords: "",
            },
        ];

        let read_surface = |bitmap: &super::ID2D1Bitmap1| -> Vec<u8> {
            unsafe { stage.CopyFromBitmap(None, bitmap, None) }.unwrap();
            let mapped = unsafe { stage.Map(D2D1_MAP_OPTIONS_READ) }.unwrap();
            let mut out = Vec::with_capacity((px_w * px_h * 4) as usize);
            for row in 0..px_h {
                let ptr = unsafe { mapped.bits.add((row * mapped.pitch) as usize) };
                let slice = unsafe { std::slice::from_raw_parts(ptr, (px_w * 4) as usize) };
                out.extend_from_slice(slice);
            }
            unsafe { stage.Unmap() }.unwrap();
            out
        };

        let make_backdrop = |kind: &str| -> super::lens::Backdrop {
            let white_page = kind == "white_page";
            let dark_ide = kind == "dark_ide";
            let bg_theme = super::theme(
                super::GlassStyle::Lite,
                !white_page,
                crate::settings::DEFAULT_GLASS_TINT,
            );
            unsafe {
                dc.BeginDraw();
                dc.SetTransform(&super::Matrix3x2::identity());
                if white_page {
                    dc.Clear(Some(&super::color(0.985, 0.99, 0.996, 1.0)));
                } else if dark_ide {
                    dc.Clear(Some(&super::color(0.10, 0.11, 0.14, 1.0)));
                } else {
                    dc.Clear(Some(&super::color(0.16, 0.36, 0.70, 1.0)));
                }
                dc.SetTextAntialiasMode(super::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            }
            let painter = super::Painter::new(&dc, bg_theme).unwrap();
            if white_page {
                painter
                    .fill(
                        super::rect(0.0, 0.0, 145.0, super::WINDOW_HEIGHT),
                        super::color(0.92, 0.94, 0.97, 1.0),
                    )
                    .unwrap();
                painter
                    .fill(
                        super::rect(14.0, 74.0, 118.0, 30.0),
                        super::color(0.05, 0.45, 0.96, 1.0),
                    )
                    .unwrap();
                for row in 0..17 {
                    let y = 26.0 + row as f32 * 34.0;
                    let line = format!(
                        "Tài liệu mẫu số {} - Báo cáo phân tích tài chính và kế hoạch 2026",
                        row + 1
                    );
                    let layout = fonts
                        .layout(&super::utf16(&line), &fonts.title, 410.0, 24.0)
                        .unwrap();
                    painter
                        .text(&layout, 162.0, y, super::color(0.10, 0.12, 0.16, 1.0))
                        .unwrap();
                    painter
                        .fill(
                            super::rect(158.0, y + 28.0, 390.0, 1.0),
                            super::color(0.86, 0.88, 0.92, 1.0),
                        )
                        .unwrap();
                }
            } else if dark_ide {
                painter
                    .fill(
                        super::rect(0.0, 0.0, 140.0, super::WINDOW_HEIGHT),
                        super::color(0.07, 0.08, 0.10, 1.0),
                    )
                    .unwrap();
                painter
                    .fill(
                        super::rect(14.0, 74.0, 112.0, 28.0),
                        super::color(0.16, 0.42, 0.86, 1.0),
                    )
                    .unwrap();
                for row in 0..18 {
                    let y = 24.0 + row as f32 * 32.0;
                    let code = format!(
                        "pub fn render_frame_{row}(scene: &Scene, alpha: f32) -> Result<bool>"
                    );
                    let layout = fonts
                        .layout(&super::utf16(&code), &fonts.title, 415.0, 22.0)
                        .unwrap();
                    let ink = match row % 3 {
                        0 => super::color(0.56, 0.80, 1.0, 1.0),
                        1 => super::color(0.95, 0.72, 0.45, 1.0),
                        _ => super::color(0.70, 0.90, 0.62, 1.0),
                    };
                    painter.text(&layout, 158.0, y, ink).unwrap();
                }
            } else {
                let sky = painter
                    .gradient(
                        (0.0, 0.0),
                        (super::WINDOW_WIDTH, super::WINDOW_HEIGHT),
                        &[
                            (0.0, super::color(0.10, 0.34, 0.78, 1.0)),
                            (0.45, super::color(0.92, 0.48, 0.34, 1.0)),
                            (0.75, super::color(0.32, 0.18, 0.52, 1.0)),
                            (1.0, super::color(0.08, 0.14, 0.28, 1.0)),
                        ],
                    )
                    .unwrap();
                painter.round_with(
                    super::rect(0.0, 0.0, super::WINDOW_WIDTH, super::WINDOW_HEIGHT),
                    0.0,
                    &sky,
                );
                painter
                    .round(
                        super::rect(60.0, 80.0, 220.0, 220.0),
                        110.0,
                        super::color(1.0, 0.88, 0.42, 0.92),
                    )
                    .unwrap();
                painter
                    .round(
                        super::rect(280.0, 240.0, 240.0, 240.0),
                        120.0,
                        super::color(0.14, 0.84, 0.72, 0.88),
                    )
                    .unwrap();
            }
            unsafe { dc.EndDraw(None, None) }.unwrap();
            let pixels = read_surface(&target);
            let mut sum = 0.0f32;
            let mut count = 0u32;
            for chunk in pixels.as_chunks::<4>().0.iter().step_by(29) {
                sum += (0.0722 * chunk[0] as f32
                    + 0.7152 * chunk[1] as f32
                    + 0.2126 * chunk[2] as f32)
                    / 255.0;
                count += 1;
            }
            super::lens::Backdrop {
                width: px_w as i32,
                height: px_h as i32,
                pixels,
                luminance: sum / count.max(1) as f32,
            }
        };

        let over = |dst: &mut [u8], src: &[u8]| {
            for (d, s) in dst
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(src.as_chunks::<4>().0.iter())
            {
                let sa = s[3] as f32 / 255.0;
                let inv = 1.0 - sa;
                for c in 0..3 {
                    d[c] = (s[c] as f32 + d[c] as f32 * inv).clamp(0.0, 255.0) as u8;
                }
                d[3] = 255;
            }
        };

        let pad = super::SHADOW_PAD;
        let panel_bottom = super::HEIGHT - 2.0;

        for kind in ["white_page", "dark_ide", "wallpaper"] {
            let bg = make_backdrop(kind);
            for (mode_name, dark) in [("light", false), ("dark", true)] {
                let levels: &[u8] = if snapshot_dir.is_some() && kind == "wallpaper" {
                    &[0, crate::settings::DEFAULT_GLASS_TINT, 100]
                } else {
                    &[crate::settings::DEFAULT_GLASS_TINT]
                };
                for &tint_level in levels {
                    let theme = super::theme(super::GlassStyle::Liquid, dark, tint_level);
                    let tint = super::adaptive_tint(theme, bg.luminance);
                    let optics = theme.optics;
                    let mix = |a: f32, b: f32| (a + b) * 0.5;
                    lens.set_backdrop(&bg, super::LIGHT_FROST * scale, theme.blur * scale)
                        .unwrap();
                    let bar_pane = super::Pane {
                        left: pad * scale,
                        top: pad * scale,
                        width: super::WIDTH * scale,
                        height: super::BAR * scale,
                        radius: super::BAR / 2.0 * scale,
                        melt: 0.0,
                        opacity: 1.0,
                        band: optics.band * scale,
                        refract: optics.refract * scale,
                        frost: optics.bar_frost,
                        magnify: optics.magnify,
                        rim: theme.rim_strength,
                        tint: super::D2D1_COLOR_F {
                            r: mix(theme.bar_top.r, theme.bar_bottom.r),
                            g: mix(theme.bar_top.g, theme.bar_bottom.g),
                            b: mix(theme.bar_top.b, theme.bar_bottom.b),
                            a: tint.a * optics.tint,
                        },
                    };
                    let sheet_pane = super::Pane {
                        top: (pad + super::PANEL_TOP) * scale,
                        height: (panel_bottom - super::PANEL_TOP) * scale,
                        radius: super::PANEL_RADIUS * scale,
                        melt: super::MELT * scale,
                        opacity: 1.0,
                        refract: optics.refract * 1.1 * scale,
                        frost: optics.panel_frost,
                        magnify: optics.magnify * 0.5,
                        tint: super::D2D1_COLOR_F {
                            a: tint.a * optics.tint,
                            ..tint
                        },
                        ..bar_pane
                    };
                    let frame = super::lens::Frame {
                        panes: vec![bar_pane, sheet_pane],
                        pointer: None,
                        dark: theme.dark,
                        scale,
                        split: optics.split,
                        vibrance: theme.vibrance.min(1.45),
                        sheen: optics.sheen,
                        rim_width: 1.4,
                    };
                    assert!(
                        lens.render(&frame, (px_w as i32, px_h as i32), &glass_tex, (0, 0))
                            .unwrap()
                    );
                    let mut glass_bgra = vec![0u8; (px_w * px_h * 4) as usize];
                    unsafe {
                        ctx.CopyResource(&glass_stage, &glass_tex);
                        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                        ctx.Map(&glass_stage, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                            .unwrap();
                        for row in 0..px_h as usize {
                            std::ptr::copy_nonoverlapping(
                                (mapped.pData as *const u8).add(row * mapped.RowPitch as usize),
                                glass_bgra.as_mut_ptr().add(row * px_w as usize * 4),
                                px_w as usize * 4,
                            );
                        }
                        ctx.Unmap(&glass_stage, 0);
                    }

                    let cx = ((pad + super::WIDTH / 2.0) * scale) as usize;
                    let cy = ((pad + super::PANEL_TOP + 240.0) * scale) as usize;
                    let p = (cy * px_w as usize + cx) * 4;
                    let sample_lum = (0.0722 * glass_bgra[p] as f32
                        + 0.7152 * glass_bgra[p + 1] as f32
                        + 0.2126 * glass_bgra[p + 2] as f32)
                        / 255.0;
                    if tint_level == crate::settings::DEFAULT_GLASS_TINT {
                        if dark {
                            assert!(
                                sample_lum <= 0.36,
                                "dark glass too bright ({sample_lum:.2}) on {kind}"
                            );
                        } else {
                            assert!(
                                sample_lum >= 0.56,
                                "light glass too dim ({sample_lum:.2}) on {kind}"
                            );
                        }
                    }

                    unsafe {
                        dc.BeginDraw();
                        dc.SetTransform(&super::Matrix3x2::identity());
                        dc.Clear(Some(&super::D2D1_COLOR_F::default()));
                        dc.SetTransform(&super::Matrix3x2::translation(pad, pad));
                        dc.SetTextAntialiasMode(super::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    }
                    let painter = super::Painter::new(&dc, theme).unwrap();
                    let field_layout = fonts
                        .layout(
                            &super::utf16("bao cao"),
                            &fonts.field,
                            super::WIDTH - super::FIELD_X * 2.0 - 36.0,
                            super::BAR,
                        )
                        .unwrap();
                    painter
                        .text(&field_layout, super::FIELD_X, 0.0, theme.field_text)
                        .unwrap();
                    let chip_areas = super::chip_rects(&fonts, super::Language::Vi).unwrap();
                    for (idx, (category, &area)) in super::CHIPS.iter().zip(&chip_areas).enumerate()
                    {
                        let on = idx == 0;
                        let mut chip_fill = theme.accent;
                        chip_fill.a = 0.85;
                        painter
                            .round(
                                area,
                                super::CHIP_HALF,
                                if on { chip_fill } else { theme.chip },
                            )
                            .unwrap();
                        let label = super::utf16(category.chip(super::Language::Vi));
                        let layout = fonts
                            .layout(
                                &label,
                                &fonts.chip,
                                area.right - area.left,
                                super::CHIP_HALF * 2.0,
                            )
                            .unwrap();
                        painter
                            .text(
                                &layout,
                                area.left,
                                area.top,
                                if on { theme.selected_text } else { theme.text },
                            )
                            .unwrap();
                    }
                    let mut y = super::PANEL_TOP + 54.0;
                    for (idx, item) in items.iter().enumerate() {
                        let area =
                            super::rect(super::PAD, y, super::WIDTH - super::PAD * 2.0, super::ROW);
                        let active = idx == 0;
                        if active {
                            painter.round(area, 22.0, theme.selection).unwrap();
                            painter.rim(area, 22.0, 0.45, None).unwrap();
                        }
                        let mid = area.top + super::ROW / 2.0;
                        let icon = super::rect(
                            area.left + 18.0,
                            mid - super::ICON / 2.0,
                            super::ICON,
                            super::ICON,
                        );
                        let (key, _) = super::icon_source(item);
                        match super::glyph_tile(&key) {
                            Some((symbol, tint)) => painter.tile(symbol, icon, tint).unwrap(),
                            None => painter
                                .round(icon, super::ICON * 0.225, theme.tile)
                                .unwrap(),
                        }
                        let x = area.left + 68.0;
                        let right_pad = match (item.kind.is_link(), active) {
                            (true, true) => 56.0,
                            (true, false) | (false, true) => 36.0,
                            (false, false) => 14.0,
                        };
                        let width = area.right - right_pad - x;
                        let title = fonts
                            .layout(&super::utf16(&item.name), &fonts.title, width, 22.0)
                            .unwrap();
                        let category = super::Category::of(item);
                        let place = if item.kind == super::Kind::Application {
                            String::new()
                        } else {
                            item.detail.clone()
                        };
                        let subtitle = match (category.noun(super::Language::Vi), place.is_empty())
                        {
                            ("", _) => place,
                            (noun, true) => noun.to_owned(),
                            (noun, false) => format!("{noun} · {place}"),
                        };
                        let title_top = if subtitle.is_empty() {
                            area.top + (super::ROW - 22.0) / 2.0
                        } else {
                            area.top + 11.0
                        };
                        painter.text(&title, x, title_top, theme.text).unwrap();
                        if !subtitle.is_empty() {
                            let sub = fonts.subtitle_layout(&subtitle, width).unwrap();
                            painter.text(&sub, x, area.top + 33.0, theme.muted).unwrap();
                        }
                        if item.kind.is_link() {
                            let arrow_x = if active {
                                area.right - 64.0
                            } else {
                                area.right - 38.0
                            };
                            painter
                                .text(&fonts.arrow, arrow_x, area.top, theme.muted)
                                .unwrap();
                        }
                        if active {
                            let _ = painter
                                .keycap(&fonts, "\u{21B5}", area.right - 16.0, mid)
                                .unwrap();
                        }
                        y += super::ROW;
                    }
                    unsafe { dc.EndDraw(None, None) }.unwrap();
                    let ui_bgra = read_surface(&target);

                    let mut composite = bg.pixels.clone();
                    over(&mut composite, &glass_bgra);
                    over(&mut composite, &ui_bgra);
                    if let Some(dir) = &snapshot_dir {
                        let suffix = if tint_level == crate::settings::DEFAULT_GLASS_TINT {
                            String::new()
                        } else {
                            format!("_tint{tint_level}")
                        };
                        write_bmp(
                            &dir.join(format!("composite_{mode_name}{suffix}_on_{kind}.bmp")),
                            px_w as i32,
                            px_h as i32,
                            &composite,
                        );
                    }
                }
            }
        }
        let _ = text;
    }

    #[test]
    fn lens_scope_and_spring_motion_stay_within_window_bounds() {
        let def = crate::settings::DEFAULT_GLASS_TINT;
        assert!(super::uses_lens(super::theme(
            super::GlassStyle::Liquid,
            true,
            def
        )));
        assert!(super::uses_lens(super::theme(
            super::GlassStyle::Liquid,
            false,
            def
        )));
        assert!(super::uses_lens(super::theme(
            super::GlassStyle::Light,
            true,
            def
        )));
        assert!(!super::uses_lens(super::theme(
            super::GlassStyle::Standard,
            true,
            def
        )));
        assert!(!super::uses_lens(super::theme(
            super::GlassStyle::Standard,
            false,
            def
        )));
        assert!(!super::uses_lens(super::theme(
            super::GlassStyle::Lite,
            true,
            def
        )));
        assert!(!super::uses_lens(super::theme(
            super::GlassStyle::Lite,
            false,
            def
        )));
        let clear = super::adaptive_tint(super::theme(super::GlassStyle::Liquid, false, 0), 0.5);
        let mid = super::adaptive_tint(super::theme(super::GlassStyle::Liquid, false, def), 0.5);
        let tinted = super::adaptive_tint(super::theme(super::GlassStyle::Liquid, false, 100), 0.5);
        assert!(clear.a < mid.a && mid.a < tinted.a);
        for step in 0..=100 {
            let t = step as f32 * 0.005;
            let zoom = super::ARRIVE.settle(super::ARRIVE_ZOOM, 1.0, t).min(1.0);
            assert!((super::ARRIVE_ZOOM..=1.0).contains(&zoom));
        }
        let target = super::BAR + 1.0 + super::LIST_MAX;
        let mut sheet = super::Spring::at(super::PANEL_TOP + super::BUD);
        for _ in 0..120 {
            sheet.toward(target, super::GROW, 1.0 / 60.0, false);
            assert!(
                sheet.x <= super::HEIGHT,
                "sheet spring overshot window height: {} > {}",
                sheet.x,
                super::HEIGHT
            );
        }
        assert!((sheet.x - target).abs() < 0.5);
    }

    #[test]
    fn self_recapture_does_not_cancel_pending_drag() {
        let hwnd = 0x1234usize as super::HWND;
        assert!(!super::capture_lost(hwnd, hwnd as super::LPARAM));
        assert!(super::capture_lost(hwnd, 0));
        assert!(super::capture_lost(hwnd, 0x5678));
    }

    #[test]
    fn active_dialog_borrows_do_not_span_if_let_bodies() {
        let source = include_str!("launcher_window.rs");
        let prod = source.split("#[cfg(test)]").next().unwrap_or(source);
        for (index, line) in prod.lines().enumerate() {
            assert!(
                !(line.contains("if let") && line.contains("active_dialog.borrow(")),
                "line {} holds active_dialog RefCell borrow across an if-let body: {}",
                index + 1,
                line.trim()
            );
        }
    }
}

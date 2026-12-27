use crate::i18n::{
    ALL_SETTINGS, CheckedDay, Language, format_drive, format_update_available, format_update_done,
    format_update_last_checked, format_whats_new, strings,
};
use crate::motion::{
    BOUNCE, FrameClock, GLIDE, HOVER, Motion, PILL, PINCH, PRESS_SCALE, SCROLL, Spring,
    reduced_motion, stretch,
};
use crate::notes::{self, Notes};
use crate::pipe::wide;
use crate::settings::{self, ALL_GLASS_STYLES, ALL_THEME_MODES, HOTKEYS, Settings};
use crate::symbols::{self, Symbol};
use crate::update::{self, Release};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Instant;
use windows::Win32::Foundation::HWND as WinHwnd;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_PRESENT, DXGI_SCALING_NONE,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
};
use windows::core::{BOOL, Interface, PCWSTR};
use windows_numerics::{Matrix3x2, Vector2};
use windows_sys::Win32::Foundation::{
    FILETIME, HWND, LPARAM, LRESULT, POINT, RECT, SYSTEMTIME, WPARAM,
};
use windows_sys::Win32::Globalization::{
    DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_BTNFACE, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW,
    COLOR_WINDOWTEXT, ClientToScreen, EndPaint, GetSysColor, InvalidateRect, PAINTSTRUCT,
    SYS_COLOR_INDEX, ValidateRect,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_MENU, VK_NEXT, VK_PRIOR, VK_SHIFT, VK_TAB,
    VK_UP,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const APPLY: u32 = WM_APP + 4;
pub const UPDATE_CHANGED: u32 = WM_APP + 8;
const UPDATE_DONE: u32 = WM_APP + 7;
const CLASS: &str = "GonavoSettingsWindow";
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
const FRAME_TICK: u32 = WM_APP + 12;
const COPY_TIMER: usize = 2;
const DRIVE_TIMER: usize = 3;
const COPY_MS: u32 = 1800;
const WHEEL_STEP: f32 = 48.0;
const PAGE_UPDATES: usize = 2;
const PAGE_ABOUT: usize = 3;
const WIDTH: f32 = 700.0;
const HEIGHT: f32 = 592.0;
const SIDE_W: f32 = 231.0;
const SIDE_ROW: f32 = 32.0;
const SIDE_TOP: f32 = 74.0;
const TOOL_H: f32 = 52.0;
const ROW_H: f32 = 40.0;
const ICON_ROW_H: f32 = 46.0;
const GROUP_R: f32 = 12.0;
const CONTENT_TOP: f32 = 62.0;
const ARRIVE_SCALE: f32 = 0.96;
const PAGE_SLIDE: f32 = 10.0;
const PAGE_ICONS: [(Symbol, u32); 4] = [
    (Symbol::Gear, 0x6366F1),
    (Symbol::Magnifier, 0x0A84FF),
    (Symbol::Sync, 0x34C759),
    (Symbol::Info, 0x32ADE6),
];
const FAMILIES: [&str; 4] = ["SF Pro Text", "Inter", "Segoe UI Variable Text", "Segoe UI"];
const AUTHOR_NAME: &str = "Hoàng Việt Quang (@qivarnq3g)";
const AUTHOR_URL: &str = "https://github.com/qivarnq3g";
const FEEDBACK_URL: &str = "https://www.facebook.com/qivarn";
const EMAIL_ADDRESS: &str = "qivarnq3g@gmail.com";
const EMAIL_URL: &str = "mailto:qivarnq3g@gmail.com?subject=Gonavo%20Feedback";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Switch {
    Startup,
    ConfirmActions,
    LiveGlass,
    Drive(char),
    WebSuggestions,
    Dictionary,
    FileDialogs,
    UpdateCheck,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Page(usize),
    Toggle(Switch),
    Hotkey,
    Language,
    Theme,
    Appearance,
    GlassTint,
    OpenSites,
    UpdateAction,
    OpenReleases,
    OpenAuthor,
    OpenFeedback,
    OpenEmail,
    CopyEmail,
}

#[derive(Clone)]
enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    Launched,
    CheckFailed,
    InstallFailed(Release),
}

impl UpdateState {
    fn settled(status: &update::Status) -> Self {
        match &status.release {
            Some(release) if update::installing() => Self::Downloading(release.clone()),
            Some(release) => Self::Available(release.clone()),
            None if status.checked.is_some() => Self::UpToDate,
            None => Self::Idle,
        }
    }

    fn follows_status(&self) -> bool {
        matches!(
            self,
            Self::Idle | Self::UpToDate | Self::Available(_) | Self::CheckFailed
        )
    }

    fn release(&self) -> Option<&Release> {
        match self {
            Self::Available(release)
            | Self::Downloading(release)
            | Self::InstallFailed(release) => Some(release),
            _ => None,
        }
    }
}

enum UpdateEvent {
    Drives(Vec<(char, String)>),
    Checked(bool),
    Installed(bool),
}

#[derive(Clone, Copy)]
struct Palette {
    side: D2D1_COLOR_F,
    content: D2D1_COLOR_F,
    text: D2D1_COLOR_F,
    text2: D2D1_COLOR_F,
    line: D2D1_COLOR_F,
    group: D2D1_COLOR_F,
    border: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
    accent_hover: D2D1_COLOR_F,
    accent_text: D2D1_COLOR_F,
    off: D2D1_COLOR_F,
    knob_shadow: D2D1_COLOR_F,
    control: D2D1_COLOR_F,
    control_hover: D2D1_COLOR_F,
    hover: D2D1_COLOR_F,
}

struct CachedLayout {
    text: String,
    format: IDWriteTextFormat,
    width: f32,
    height: f32,
    layout: IDWriteTextLayout,
}

struct Fonts {
    factory: IDWriteFactory,
    layouts: RefCell<Vec<CachedLayout>>,
    body: IDWriteTextFormat,
    value: IDWriteTextFormat,
    bold: IDWriteTextFormat,
    strong: IDWriteTextFormat,
    paragraph: IDWriteTextFormat,
    note: IDWriteTextFormat,
    small: IDWriteTextFormat,
    caption: IDWriteTextFormat,
    title: IDWriteTextFormat,
    hero: IDWriteTextFormat,
    centered: IDWriteTextFormat,
    centered_small: IDWriteTextFormat,
}

struct Flip {
    context: ID2D1DeviceContext,
    swap: IDXGISwapChain1,
    bitmap: Option<ID2D1Bitmap1>,
}

enum Backend {
    Hwnd(ID2D1HwndRenderTarget),
    Flip(Flip),
}

impl Flip {
    fn new(hwnd: HWND, d2d: &ID2D1Device, d3d: &ID3D11Device, dpi: f32) -> Option<Self> {
        let mut client = RECT::default();
        unsafe { GetClientRect(hwnd, &mut client) };
        let dxgi: IDXGIDevice = d3d.cast().ok()?;
        let adapter = unsafe { dxgi.GetAdapter() }.ok()?;
        let factory: IDXGIFactory2 = unsafe { adapter.GetParent() }.ok()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: client.right.max(1) as u32,
            Height: client.bottom.max(1) as u32,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_NONE,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: 0,
        };
        let swap = unsafe { factory.CreateSwapChainForHwnd(d3d, WinHwnd(hwnd), &desc, None, None) }
            .ok()?;
        let context = unsafe { d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }.ok()?;
        unsafe { context.SetDpi(dpi, dpi) };
        let mut flip = Self {
            context,
            swap,
            bitmap: None,
        };
        flip.attach(dpi)?;
        Some(flip)
    }

    fn attach(&mut self, dpi: f32) -> Option<()> {
        let buffer: IDXGISurface = unsafe { self.swap.GetBuffer(0) }.ok()?;
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: ManuallyDrop::new(None),
        };
        let bitmap = unsafe {
            self.context
                .CreateBitmapFromDxgiSurface(&buffer, Some(&properties))
        }
        .ok()?;
        unsafe { self.context.SetTarget(&bitmap) };
        self.bitmap = Some(bitmap);
        Some(())
    }

    fn resize(&mut self, width: u32, height: u32, dpi: f32) -> bool {
        unsafe { self.context.SetTarget(None) };
        self.bitmap = None;
        let resized = unsafe {
            self.swap.ResizeBuffers(
                0,
                width,
                height,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_SWAP_CHAIN_FLAG(0),
            )
        };
        resized.is_ok() && self.attach(dpi).is_some()
    }

    fn present(&self) -> bool {
        let result = unsafe { self.swap.Present(0, DXGI_PRESENT(0)) };
        result != DXGI_ERROR_DEVICE_REMOVED && result != DXGI_ERROR_DEVICE_RESET
    }
}

struct Surface {
    backend: Backend,
    tiles: TileCache,
    target: ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    logo: Option<ID2D1Bitmap>,
    logo_large: Option<ID2D1Bitmap>,
}

struct Window {
    hwnd: HWND,
    owner: HWND,
    factory: ID2D1Factory,
    fonts: Fonts,
    surface: Option<Surface>,
    still: bool,
    ticking: bool,
    clock: Option<FrameClock>,
    frame_at: Option<Instant>,
    arrive: Spring,
    pill: Spring,
    page_t: Spring,
    hovers: Vec<(Hit, Spring)>,
    pressed: Vec<(Hit, Spring)>,
    held: Option<Hit>,
    search_drawn: Cell<Spring>,
    notes_drawn: Cell<Spring>,
    dark: bool,
    high_contrast: bool,
    page: usize,
    settings: Settings,
    startup: bool,
    drives: Vec<(char, String)>,
    listing_drives: bool,
    drives_pending: bool,
    service: Option<bool>,
    hits: Vec<(Hit, D2D_RECT_F)>,
    hovered: Option<Hit>,
    tracking: bool,
    toggles: HashMap<Switch, (Spring, f32)>,
    update_state: UpdateState,
    update_checked: Option<u64>,
    update_tx: Sender<UpdateEvent>,
    update_rx: Receiver<UpdateEvent>,
    just_updated: bool,
    copied: Option<Instant>,
    search_scroll: Cell<f32>,
    search_max: Cell<f32>,
    notes_scroll: Cell<f32>,
    notes_max: Cell<f32>,
    notes_key: RefCell<String>,
    slider_track: Cell<Option<(f32, f32)>>,
}

thread_local! {
    static STATE: RefCell<Option<Window>> = const { RefCell::new(None) };
}

pub fn current() -> HWND {
    STATE.with(|state| {
        state
            .try_borrow()
            .ok()
            .and_then(|state| state.as_ref().map(|window| window.hwnd))
            .unwrap_or(null_mut())
    })
}

pub fn open(owner: HWND) {
    open_page(owner, 0);
}

pub fn open_updates(owner: HWND) {
    open_page(owner, PAGE_UPDATES);
}

pub fn refresh_update() {
    with(|window| window.sync_update());
}

fn open_page(owner: HWND, page: usize) {
    let existing = current();
    if !existing.is_null() {
        with(|window| {
            window.set_page(page.min(PAGE_ABOUT));
            window.sync_update();
        });
        unsafe {
            ShowWindow(existing, SW_RESTORE);
            SetForegroundWindow(existing);
        }
        return;
    }
    let settings = Settings::load();
    let lang = settings.resolved_language();
    let class = wide(CLASS);
    let instance = unsafe { GetModuleHandleW(null()) };
    let registration = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hIcon: crate::logo::hicon(32),
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    unsafe { RegisterClassW(&registration) };
    let Ok(window) = Window::new(owner, page.min(PAGE_ABOUT), settings) else {
        crate::launcher_window::alert(strings(lang).settings_open_error);
        return;
    };
    STATE.with(|state| *state.borrow_mut() = Some(window));
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            wide(strings(lang).settings_title).as_ptr(),
            STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            WIDTH as i32,
            HEIGHT as i32,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        STATE.with(|state| *state.borrow_mut() = None);
        return;
    }
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
    with(|window| window.wake());
}

fn pill_top(page: usize) -> f32 {
    SIDE_TOP + 6.0 + page as f32 * (SIDE_ROW + 3.0)
}

fn with<R>(f: impl FnOnce(&mut Window) -> R) -> Option<R> {
    STATE.with(|state| state.try_borrow_mut().ok()?.as_mut().map(f))
}

fn color(hex: u32, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: alpha,
    }
}

fn white(alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: alpha,
    }
}

fn black(alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: alpha,
    }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn inside(area: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= area.left && x < area.right && y >= area.top && y < area.bottom
}

fn system_color(index: SYS_COLOR_INDEX) -> D2D1_COLOR_F {
    let value = unsafe { GetSysColor(index) };
    D2D1_COLOR_F {
        r: (value & 0xff) as f32 / 255.0,
        g: ((value >> 8) & 0xff) as f32 / 255.0,
        b: ((value >> 16) & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

fn system_high_contrast() -> bool {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            (&mut contrast as *mut HIGHCONTRASTW).cast(),
            0,
        )
    };
    ok != 0 && contrast.dwFlags & HCF_HIGHCONTRASTON != 0
}

fn palette(dark: bool, high_contrast: bool) -> Palette {
    if high_contrast {
        let window = system_color(COLOR_WINDOW);
        let text = system_color(COLOR_WINDOWTEXT);
        let muted = system_color(COLOR_GRAYTEXT);
        let highlight = system_color(COLOR_HIGHLIGHT);
        let highlight_text = system_color(COLOR_HIGHLIGHTTEXT);
        let face = system_color(COLOR_BTNFACE);
        return Palette {
            side: window,
            content: window,
            text,
            text2: muted,
            line: text,
            group: face,
            border: text,
            accent: highlight,
            accent_hover: highlight,
            accent_text: highlight_text,
            off: muted,
            knob_shadow: black(0.35),
            control: face,
            control_hover: highlight,
            hover: highlight,
        };
    }
    if dark {
        Palette {
            side: color(0x232326, 1.0),
            content: color(0x1B1B1E, 1.0),
            text: white(0.92),
            text2: white(0.56),
            line: white(0.08),
            group: color(0x27272B, 1.0),
            border: white(0.09),
            accent: color(0x0A84FF, 1.0),
            accent_hover: color(0x2997FF, 1.0),
            accent_text: white(1.0),
            off: white(0.20),
            knob_shadow: black(0.22),
            control: white(0.11),
            control_hover: white(0.17),
            hover: white(0.065),
        }
    } else {
        Palette {
            side: color(0xECEEF2, 1.0),
            content: color(0xF5F6F8, 1.0),
            text: color(0x141518, 0.92),
            text2: color(0x3C4048, 0.68),
            line: black(0.065),
            group: white(1.0),
            border: black(0.085),
            accent: color(0x007AFF, 1.0),
            accent_hover: color(0x0066D6, 1.0),
            accent_text: white(1.0),
            off: black(0.14),
            knob_shadow: black(0.16),
            control: black(0.06),
            control_hover: black(0.11),
            hover: black(0.045),
        }
    }
}

fn mix(a: D2D1_COLOR_F, b: D2D1_COLOR_F, t: f32) -> D2D1_COLOR_F {
    let t = t.clamp(0.0, 1.0);
    D2D1_COLOR_F {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn faded(mut color: D2D1_COLOR_F, by: f32) -> D2D1_COLOR_F {
    color.a *= by.clamp(0.0, 1.0);
    color
}

fn system_dark() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    status == 0 && value == 0
}

fn pick(collection: &IDWriteFontCollection, names: &[&str]) -> String {
    names
        .iter()
        .find(|name| {
            let name = wide(name);
            let (mut index, mut exists) = (0, BOOL::default());
            unsafe { collection.FindFamilyName(PCWSTR(name.as_ptr()), &mut index, &mut exists) }
                .is_ok()
                && exists.as_bool()
        })
        .unwrap_or(&names[names.len() - 1])
        .to_string()
}

impl Fonts {
    fn new(lang: Language) -> windows::core::Result<Self> {
        let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }?;
        let mut collection: Option<IDWriteFontCollection> = None;
        unsafe { factory.GetSystemFontCollection(&mut collection, false) }?;
        let collection = collection.ok_or_else(windows::core::Error::empty)?;
        let text = pick(&collection, &FAMILIES);
        let display = pick(
            &collection,
            &["SF Pro Display", "SF Pro Text", "Inter", "Segoe UI"],
        );
        let regular = if text == "SF Pro Text" {
            DWRITE_FONT_WEIGHT_NORMAL
        } else {
            DWRITE_FONT_WEIGHT_MEDIUM
        };
        let locale = wide(lang.locale());
        let make = |family: &str,
                    size: f32,
                    weight: DWRITE_FONT_WEIGHT,
                    align: DWRITE_TEXT_ALIGNMENT,
                    wrap: bool|
         -> windows::core::Result<IDWriteTextFormat> {
            let family = wide(family);
            let format = unsafe {
                factory.CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale.as_ptr()),
                )
            }?;
            unsafe {
                format.SetTextAlignment(align)?;
                if wrap {
                    format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                } else {
                    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                }
            }
            Ok(format)
        };
        let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
        let center = DWRITE_TEXT_ALIGNMENT_CENTER;
        Ok(Self {
            layouts: RefCell::default(),
            body: make(&text, 13.0, regular, lead, false)?,
            value: make(&text, 13.0, regular, DWRITE_TEXT_ALIGNMENT_TRAILING, false)?,
            bold: make(&text, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, lead, false)?,
            strong: make(&text, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, lead, true)?,
            paragraph: make(&text, 13.0, regular, lead, true)?,
            note: make(&text, 12.0, regular, lead, true)?,
            small: make(&text, 11.0, regular, lead, true)?,
            caption: make(&text, 11.0, regular, lead, false)?,
            title: make(&display, 15.0, DWRITE_FONT_WEIGHT_BOLD, lead, false)?,
            hero: make(&display, 22.0, DWRITE_FONT_WEIGHT_BOLD, center, false)?,
            centered: make(&text, 13.0, regular, center, false)?,
            centered_small: make(&text, 11.0, regular, center, true)?,
            factory,
        })
    }

    fn layout(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        width: f32,
        height: f32,
    ) -> windows::core::Result<IDWriteTextLayout> {
        let mut layouts = self.layouts.borrow_mut();
        if let Some(cached) = layouts.iter().find(|entry| {
            entry.format.as_raw() == format.as_raw()
                && (entry.width - width).abs() < 0.001
                && (entry.height - height).abs() < 0.001
                && entry.text == text
        }) {
            return Ok(cached.layout.clone());
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let layout = unsafe { self.factory.CreateTextLayout(&units, format, width, height) }?;
        if layouts.len() >= 192 {
            layouts.drain(..64);
        }
        layouts.push(CachedLayout {
            text: text.to_owned(),
            format: format.clone(),
            width,
            height,
            layout: layout.clone(),
        });
        Ok(layout)
    }

    fn width(&self, text: &str, format: &IDWriteTextFormat) -> f32 {
        self.layout(text, format, 2000.0, 100.0)
            .and_then(|layout| {
                let mut metrics = DWRITE_TEXT_METRICS::default();
                unsafe { layout.GetMetrics(&mut metrics) }.map(|()| metrics)
            })
            .map_or(0.0, |metrics| metrics.widthIncludingTrailingWhitespace)
    }

    fn height(&self, text: &str, format: &IDWriteTextFormat, width: f32) -> f32 {
        self.layout(text, format, width.max(1.0), 10_000.0)
            .and_then(|layout| {
                let mut metrics = DWRITE_TEXT_METRICS::default();
                unsafe { layout.GetMetrics(&mut metrics) }.map(|()| metrics)
            })
            .map_or(0.0, |metrics| metrics.height)
    }
}

impl Window {
    fn new(owner: HWND, page: usize, settings: Settings) -> windows::core::Result<Self> {
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        let lang = settings.resolved_language();
        let (update_tx, update_rx) = mpsc::channel();
        let status = update::status();
        let still = reduced_motion();
        Ok(Self {
            hwnd: null_mut(),
            owner,
            factory,
            fonts: Fonts::new(lang)?,
            surface: None,
            still,
            ticking: false,
            clock: None,
            frame_at: None,
            arrive: Spring::at(if still { 1.0 } else { 0.0 }),
            pill: Spring::at(pill_top(page)),
            page_t: Spring::at(1.0),
            hovers: Vec::new(),
            pressed: Vec::new(),
            held: None,
            search_drawn: Cell::new(Spring::at(0.0)),
            notes_drawn: Cell::new(Spring::at(0.0)),
            dark: settings.resolved_dark(system_dark()),
            high_contrast: system_high_contrast(),
            page,
            settings,
            startup: settings::startup_enabled(),
            drives: Vec::new(),
            listing_drives: false,
            drives_pending: false,
            service: crate::service::running(),
            hits: Vec::new(),
            hovered: None,
            tracking: false,
            toggles: HashMap::new(),
            update_state: UpdateState::settled(&status),
            update_checked: status.checked,
            update_tx,
            update_rx,
            just_updated: update::just_updated(),
            copied: None,
            search_scroll: Cell::new(0.0),
            search_max: Cell::new(0.0),
            notes_scroll: Cell::new(0.0),
            notes_max: Cell::new(0.0),
            notes_key: RefCell::new(String::new()),
            slider_track: Cell::new(None),
        })
    }

    fn lang(&self) -> Language {
        self.settings.resolved_language()
    }

    fn page_name(&self, index: usize) -> &'static str {
        let text = strings(self.lang());
        match index {
            0 => text.page_general,
            1 => text.page_search,
            PAGE_UPDATES => text.update_section,
            _ => text.page_about,
        }
    }

    fn create(&mut self, hwnd: HWND) {
        self.hwnd = hwnd;
        self.clock = Some(FrameClock::new(hwnd, FRAME_TICK));
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let scale = dpi as f32 / 96.0;
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: (WIDTH * scale).round() as i32,
            bottom: (HEIGHT * scale).round() as i32,
        };
        unsafe {
            AdjustWindowRectExForDpi(&mut frame, STYLE, 0, 0, dpi);
            let width = frame.right - frame.left;
            let height = frame.bottom - frame.top;
            let x = (GetSystemMetrics(SM_CXSCREEN) - width) / 2;
            let y = (GetSystemMetrics(SM_CYSCREEN) - height) / 3;
            SetWindowPos(hwnd, null_mut(), x, y, width, height, SWP_NOZORDER);
        }
        self.frame();
        self.refresh_drives();
    }

    fn refresh_drives(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        if self.listing_drives {
            self.drives_pending = true;
            return;
        }
        self.listing_drives = true;
        let sender = self.update_tx.clone();
        let hwnd = self.hwnd as usize;
        thread::spawn(move || {
            let mut drives = crate::media::list();
            drives.extend(
                crate::walk::network_drives().map(|letter| (letter as char, String::new())),
            );
            drives.sort_unstable();
            if sender.send(UpdateEvent::Drives(drives)).is_ok() {
                unsafe { PostMessageW(hwnd as HWND, UPDATE_DONE, 0, 0) };
            }
        });
    }

    fn frame(&self) {
        let dark: i32 = self.dark.into();
        let round: u32 = 2;
        let caption = if self.dark { 0x001E1B1Bu32 } else { 0x00F8F6F5 };
        unsafe {
            DwmSetWindowAttribute(self.hwnd, 20, (&dark as *const i32).cast(), 4);
            DwmSetWindowAttribute(self.hwnd, 33, (&round as *const u32).cast(), 4);
            DwmSetWindowAttribute(self.hwnd, 35, (&caption as *const u32).cast(), 4);
        }
    }

    fn ensure_surface(&mut self) -> Option<()> {
        if self.surface.is_none() {
            let dpi = unsafe { GetDpiForWindow(self.hwnd) } as f32;
            let flip = crate::glass::shared_device()
                .ok()
                .and_then(|(d2d, d3d)| Flip::new(self.hwnd, &d2d, &d3d, dpi));
            let (backend, target) = match flip {
                Some(flip) => {
                    let target: ID2D1RenderTarget = flip.context.cast().ok()?;
                    (Backend::Flip(flip), target)
                }
                None => {
                    let mut client = RECT::default();
                    unsafe { GetClientRect(self.hwnd, &mut client) };
                    let hwnd_target = unsafe {
                        self.factory.CreateHwndRenderTarget(
                            &D2D1_RENDER_TARGET_PROPERTIES::default(),
                            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                                hwnd: WinHwnd(self.hwnd),
                                pixelSize: D2D_SIZE_U {
                                    width: client.right as u32,
                                    height: client.bottom as u32,
                                },
                                presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY,
                            },
                        )
                    }
                    .ok()?;
                    unsafe { hwnd_target.SetDpi(dpi, dpi) };
                    let target: ID2D1RenderTarget = hwnd_target.cast().ok()?;
                    (Backend::Hwnd(hwnd_target), target)
                }
            };
            let brush = unsafe { target.CreateSolidColorBrush(&white(1.0), None) }.ok()?;
            let logo = logo_bitmap(&target, 34.0, dpi);
            let logo_large = logo_bitmap(&target, 72.0, dpi);
            self.surface = Some(Surface {
                backend,
                tiles: TileCache::new(dpi),
                target,
                brush,
                logo,
                logo_large,
            });
        }
        Some(())
    }

    fn palette(&self) -> Palette {
        palette(self.dark, self.high_contrast)
    }

    fn sync_theme(&mut self) {
        self.high_contrast = system_high_contrast();
        self.dark = self.settings.resolved_dark(system_dark());
        self.still = reduced_motion();
        if !self.hwnd.is_null() {
            self.frame();
        }
        self.wake();
    }

    fn set_page(&mut self, page: usize) {
        if page != self.page {
            self.page = page;
            self.page_t = Spring::at(if self.still { 1.0 } else { 0.0 });
        }
        self.wake();
    }

    fn wake(&mut self) {
        if self.hwnd.is_null() || self.ticking {
            return;
        }
        self.ticking = true;
        self.frame_at = None;
        if let Some(clock) = &self.clock {
            clock.start();
        }
    }

    fn hover(&self, hit: Hit) -> f32 {
        self.hovers
            .iter()
            .find(|(id, _)| *id == hit)
            .map_or(0.0, |(_, spring)| spring.x.clamp(0.0, 1.0))
    }

    fn press(&self, hit: Hit) -> f32 {
        let depth = self
            .pressed
            .iter()
            .find(|(id, _)| *id == hit)
            .map_or(0.0, |(_, spring)| spring.x.clamp(-1.5, 1.2));
        1.0 - (1.0 - PRESS_SCALE) * depth
    }

    fn step(&mut self) -> bool {
        let now = Instant::now();
        let dt = self
            .frame_at
            .map_or(1.0 / 120.0, |at| now.duration_since(at).as_secs_f32())
            .min(0.05);
        self.frame_at = Some(now);
        let still = self.still;
        let unit = |spring: &mut Spring, target: f32, motion: Motion| {
            spring.toward_within(target, motion, dt, still, 0.002, 0.05)
        };
        let mut moving = unit(&mut self.arrive, 1.0, BOUNCE);
        moving |= unit(&mut self.page_t, 1.0, GLIDE);
        moving |= self.pill.toward(pill_top(self.page), PILL, dt, still);
        for (spring, target) in self.toggles.values_mut() {
            moving |= spring.toward_within(*target, BOUNCE, dt, still, 0.003, 0.06);
        }
        self.toggles
            .retain(|_, (spring, target)| spring.x != *target || spring.v != 0.0);
        if let Some(hit) = self.hovered
            && !self.hovers.iter().any(|(id, _)| *id == hit)
        {
            self.hovers.push((hit, Spring::at(0.0)));
        }
        if let Some(hit) = self.held
            && !self.pressed.iter().any(|(id, _)| *id == hit)
        {
            self.pressed.push((hit, Spring::at(0.0)));
        }
        let held = self.held;
        for (id, spring) in &mut self.pressed {
            let down = held == Some(*id);
            let (target, motion) = if down { (1.0, HOVER) } else { (0.0, BOUNCE) };
            moving |= spring.toward_within(target, motion, dt, still, 0.002, 0.05);
        }
        self.pressed
            .retain(|(id, spring)| held == Some(*id) || spring.x != 0.0 || spring.v != 0.0);
        let hovered = self.hovered;
        for (id, spring) in &mut self.hovers {
            let target = if hovered == Some(*id) { 1.0 } else { 0.0 };
            moving |= spring.toward_within(target, HOVER, dt, still, 0.004, 0.08);
        }
        self.hovers
            .retain(|(id, spring)| hovered == Some(*id) || spring.x != 0.0 || spring.v != 0.0);
        for (target, drawn) in [
            (self.search_scroll.get(), &self.search_drawn),
            (self.notes_scroll.get(), &self.notes_drawn),
        ] {
            let mut spring = drawn.get();
            moving |= spring.toward_within(target, SCROLL, dt, still, 0.05, 1.0);
            drawn.set(spring);
        }
        moving
    }

    fn tick(&mut self) {
        if let Some(clock) = &self.clock {
            clock.ack();
        }
        if !self.ticking {
            return;
        }
        let moving = self.step();
        unsafe { ValidateRect(self.hwnd, null()) };
        self.paint();
        if !moving {
            self.ticking = false;
            if let Some(clock) = &self.clock {
                clock.stop();
            }
        }
    }

    fn paint(&mut self) {
        let pal = self.palette();
        if self.ensure_surface().is_none() {
            return;
        }
        let Some(surface) = self.surface.as_ref() else {
            return;
        };
        let target = &surface.target;
        let painter = Painter {
            target,
            brush: &surface.brush,
            fonts: &self.fonts,
            tiles: &surface.tiles,
        };
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        unsafe {
            target.BeginDraw();
            target.Clear(Some(&pal.content));
        }
        let arriving = self.arrive != Spring::at(1.0);
        let zoom = ARRIVE_SCALE + (1.0 - ARRIVE_SCALE) * self.arrive.x;
        let centre = rect(0.0, 0.0, WIDTH, HEIGHT);
        let saved = painter.zoom(centre, if arriving { zoom } else { 1.0 });
        let layered = arriving && painter.fade(self.arrive.x.clamp(0.0, 1.0));
        self.draw(
            &painter,
            &pal,
            surface.logo.as_ref(),
            surface.logo_large.as_ref(),
            &mut hits,
        );
        if layered {
            painter.unfade();
        }
        painter.restore(&saved);
        if arriving {
            let (cx, cy) = (WIDTH / 2.0, HEIGHT / 2.0);
            for (_, area) in &mut hits {
                area.left = cx + (area.left - cx) * zoom;
                area.right = cx + (area.right - cx) * zoom;
                area.top = cy + (area.top - cy) * zoom;
                area.bottom = cy + (area.bottom - cy) * zoom;
            }
        }
        let result = unsafe { target.EndDraw(None, None) };
        let presented = match &surface.backend {
            Backend::Flip(flip) => result.is_ok() && flip.present(),
            _ => result.is_ok(),
        };
        if !presented {
            self.surface = None;
        }
        self.hits = hits;
    }

    fn draw(
        &self,
        painter: &Painter,
        pal: &Palette,
        logo: Option<&ID2D1Bitmap>,
        logo_large: Option<&ID2D1Bitmap>,
        hits: &mut Vec<(Hit, D2D_RECT_F)>,
    ) {
        let side = rect(10.0, 10.0, SIDE_W - 6.0, HEIGHT - 10.0);
        painter.round(side, 14.0, pal.side);
        painter.outline(side, 14.0, pal.border, 1.0);
        self.sidebar(painter, pal, logo, hits);
        let x0 = SIDE_W + 14.0;
        let x1 = WIDTH - 20.0;
        let arrival = self.page_t.x.clamp(0.0, 1.0);
        let rising = arrival < 1.0;
        let saved = painter.transform();
        let mut layered = false;
        let first = hits.len();
        if rising {
            painter.shift(0.0, (1.0 - arrival) * PAGE_SLIDE);
            layered = painter.fade(arrival);
        }
        painter.text(
            self.page_name(self.page),
            &self.fonts.title,
            rect(x0, 2.0, x1, TOOL_H),
            pal.text,
        );
        match self.page {
            0 => self.general(painter, pal, x0, x1, hits),
            1 => self.search(painter, pal, x0, x1, hits),
            PAGE_UPDATES => self.updates(painter, pal, x0, x1, hits),
            _ => self.about(painter, pal, logo_large.or(logo), x0, x1, hits),
        }
        if layered {
            painter.unfade();
        }
        if rising {
            painter.restore(&saved);
            let shift = (1.0 - arrival) * PAGE_SLIDE;
            for (_, area) in &mut hits[first..] {
                area.top += shift;
                area.bottom += shift;
            }
        }
    }

    fn sidebar(
        &self,
        painter: &Painter,
        pal: &Palette,
        logo: Option<&ID2D1Bitmap>,
        hits: &mut Vec<(Hit, D2D_RECT_F)>,
    ) {
        let top = 22.0;
        if let Some(logo) = logo {
            painter.bitmap(logo, rect(22.0, top, 56.0, top + 34.0));
        }
        painter.text(
            "Gonavo",
            &self.fonts.bold,
            rect(64.0, top, SIDE_W - 18.0, top + 18.0),
            pal.text,
        );
        let text = strings(self.lang());
        painter.text(
            &format!("{} {}", text.version_prefix, env!("CARGO_PKG_VERSION")),
            &self.fonts.body,
            rect(64.0, top + 17.0, SIDE_W - 18.0, top + 34.0),
            pal.text2,
        );
        painter.fill(rect(22.0, 67.5, SIDE_W - 18.0, 68.5), pal.line);
        let stretch = stretch(self.pill.v, 15.0);
        let pinch = stretch * PINCH;
        let middle = self.pill.x + SIDE_ROW / 2.0;
        let pill = rect(
            18.0 + pinch,
            middle - SIDE_ROW / 2.0 - stretch / 2.0,
            SIDE_W - 14.0 - pinch,
            middle + SIDE_ROW / 2.0 + stretch / 2.0,
        );
        let mut y = SIDE_TOP + 6.0;
        for (index, _) in PAGE_ICONS.iter().enumerate() {
            let near = (1.0 - (pill_top(index) - self.pill.x).abs() / SIDE_ROW).clamp(0.0, 1.0);
            let hover = self.hover(Hit::Page(index)) * (1.0 - near);
            if hover > 0.0 {
                let area = rect(18.0, y, SIDE_W - 14.0, y + SIDE_ROW);
                let saved = painter.zoom(area, self.press(Hit::Page(index)));
                painter.round(area, 9.0, faded(pal.hover, hover));
                painter.restore(&saved);
            }
            y += SIDE_ROW + 3.0;
        }
        let saved = painter.zoom(pill, self.press(Hit::Page(self.page)));
        painter.round(pill, 9.0, pal.accent);
        painter.restore(&saved);
        let mut y = SIDE_TOP + 6.0;
        for (index, (glyph, tint)) in PAGE_ICONS.iter().enumerate() {
            let area = rect(18.0, y, SIDE_W - 14.0, y + SIDE_ROW);
            let near = (1.0 - (pill_top(index) - self.pill.x).abs() / SIDE_ROW).clamp(0.0, 1.0);
            let selected = near > 0.5;
            let saved = painter.zoom(area, self.press(Hit::Page(index)));
            let tile_top = y + (SIDE_ROW - 20.0) / 2.0;
            painter.tile(rect(24.0, tile_top, 44.0, tile_top + 20.0), *glyph, *tint);
            let badge = index == PAGE_UPDATES && self.update_state.release().is_some();
            painter.text(
                self.page_name(index),
                &self.fonts.body,
                rect(
                    52.0,
                    y,
                    SIDE_W - if badge { 40.0 } else { 20.0 },
                    y + SIDE_ROW,
                ),
                mix(pal.text, pal.accent_text, near),
            );
            if badge {
                painter.circle(
                    SIDE_W - 29.0,
                    y + SIDE_ROW / 2.0,
                    4.0,
                    if selected {
                        pal.accent_text
                    } else {
                        color(0xFF3B30, 1.0)
                    },
                );
            }
            painter.restore(&saved);
            hits.push((Hit::Page(index), area));
            y += SIDE_ROW + 3.0;
        }
    }

    fn group(
        &self,
        painter: &Painter,
        pal: &Palette,
        x0: f32,
        x1: f32,
        y: f32,
        heights: &[f32],
    ) -> f32 {
        let total: f32 = heights.iter().sum();
        let card = rect(x0, y, x1, y + total);
        painter.round(card, GROUP_R, pal.group);
        painter.outline(card, GROUP_R, pal.border, 1.0);
        let mut line = y;
        for height in &heights[..heights.len().saturating_sub(1)] {
            line += height;
            painter.fill(rect(x0 + 12.0, line - 0.5, x1 - 12.0, line + 0.5), pal.line);
        }
        y + total
    }

    fn heading_height(&self, note: &str, width: f32) -> f32 {
        let mut h = 20.0;
        if !note.is_empty() {
            h += self
                .fonts
                .height(note, &self.fonts.small, width - 20.0)
                .ceil()
                .max(16.0)
                + 4.0;
        }
        h + 6.0
    }

    fn heading(
        &self,
        painter: &Painter,
        pal: &Palette,
        title: &str,
        note: &str,
        span: (f32, f32),
        y: f32,
    ) -> f32 {
        let (x0, x1) = span;
        painter.text(
            title,
            &self.fonts.bold,
            rect(x0 + 10.0, y, x1 - 10.0, y + 18.0),
            pal.text,
        );
        let mut y = y + 20.0;
        if !note.is_empty() {
            let note_h = self
                .fonts
                .height(note, &self.fonts.small, x1 - x0 - 20.0)
                .ceil()
                .max(16.0);
            painter.text(
                note,
                &self.fonts.small,
                rect(x0 + 10.0, y, x1 - 10.0, y + note_h + 2.0),
                pal.text2,
            );
            y += note_h + 4.0;
        }
        y + 6.0
    }

    fn general(
        &self,
        painter: &Painter,
        pal: &Palette,
        x0: f32,
        x1: f32,
        hits: &mut Vec<(Hit, D2D_RECT_F)>,
    ) {
        let lang = self.lang();
        let text = strings(lang);
        let mut y = CONTENT_TOP;
        let live_note_h = self
            .fonts
            .height(
                text.general_live_glass_note,
                &self.fonts.small,
                x1 - x0 - 20.0,
            )
            .ceil()
            .max(16.0);
        let live_h = ROW_H + live_note_h;
        let bottom = self.group(
            painter,
            pal,
            x0,
            x1,
            y,
            &[ROW_H, ROW_H, ROW_H, ROW_H, ROW_H, live_h, ROW_H],
        );
        let row = rect(x0, y, x1, y + ROW_H);
        let area = self.popup(painter, pal, row, &self.settings.hotkey, Hit::Hotkey);
        painter.text(
            text.general_hotkey,
            &self.fonts.body,
            rect(x0 + 10.0, row.top, area.left - 12.0, row.bottom),
            pal.text,
        );
        hits.push((Hit::Hotkey, area));
        y += ROW_H;
        let row = rect(x0, y, x1, y + ROW_H);
        let lang_label = self.settings.language.menu_label(lang);
        let area = self.popup(painter, pal, row, &lang_label, Hit::Language);
        painter.text(
            text.general_language,
            &self.fonts.body,
            rect(x0 + 10.0, row.top, area.left - 12.0, row.bottom),
            pal.text,
        );
        hits.push((Hit::Language, area));
        y += ROW_H;
        let row = rect(x0, y, x1, y + ROW_H);
        let theme_label = self.settings.theme_mode.label(lang);
        let area = self.popup(painter, pal, row, theme_label, Hit::Theme);
        painter.text(
            text.general_theme,
            &self.fonts.body,
            rect(x0 + 10.0, row.top, area.left - 12.0, row.bottom),
            pal.text,
        );
        hits.push((Hit::Theme, area));
        y += ROW_H;
        let row = rect(x0, y, x1, y + ROW_H);
        let style_label = self.settings.glass_style.label(lang);
        let area = self.popup(painter, pal, row, style_label, Hit::Appearance);
        painter.text(
            text.general_appearance,
            &self.fonts.body,
            rect(x0 + 10.0, row.top, area.left - 12.0, row.bottom),
            pal.text,
        );
        hits.push((Hit::Appearance, area));
        y += ROW_H;
        let row = rect(x0, y, x1, y + ROW_H);
        let glass_enabled = self.settings.glass_style != settings::GlassStyle::Lite;
        let slider_left = self.glass_slider(painter, pal, row, glass_enabled, hits);
        painter.text(
            text.general_glass_tint,
            &self.fonts.body,
            rect(x0 + 10.0, row.top, slider_left - 10.0, row.bottom),
            if glass_enabled { pal.text } else { pal.text2 },
        );
        y += ROW_H;
        let row = rect(x0, y, x1, y + ROW_H);
        let liquid = matches!(
            self.settings.glass_style,
            settings::GlassStyle::Liquid | settings::GlassStyle::Light
        );
        painter.text(
            text.general_live_glass,
            &self.fonts.body,
            rect(x0 + 10.0, row.top, x1 - 60.0, row.bottom),
            if liquid { pal.text } else { pal.text2 },
        );
        painter.text(
            text.general_live_glass_note,
            &self.fonts.small,
            rect(x0 + 10.0, row.bottom - 10.0, x1 - 10.0, y + live_h),
            pal.text2,
        );
        if liquid {
            let area = self.toggle(
                painter,
                pal,
                row,
                Switch::LiveGlass,
                self.settings.live_glass,
            );
            hits.push((Hit::Toggle(Switch::LiveGlass), area));
        }
        y += live_h;
        let row = rect(x0, y, x1, y + ROW_H);
        painter.text(
            text.general_startup,
            &self.fonts.body,
            rect(x0 + 10.0, row.top, x1 - 60.0, row.bottom),
            pal.text,
        );
        let area = self.toggle(painter, pal, row, Switch::Startup, self.startup);
        hits.push((Hit::Toggle(Switch::Startup), area));
        let note_h = self
            .fonts
            .height(text.general_note, &self.fonts.small, x1 - x0 - 20.0)
            .ceil()
            .max(16.0);
        painter.text(
            text.general_note,
            &self.fonts.small,
            rect(
                x0 + 10.0,
                bottom + 8.0,
                x1 - 10.0,
                bottom + 8.0 + note_h + 2.0,
            ),
            pal.text2,
        );
        let y = self.heading(
            painter,
            pal,
            text.general_actions_title,
            text.general_actions_note,
            (x0, x1),
            bottom + 8.0 + note_h + 20.0,
        );
        let actions_bottom = self.group(painter, pal, x0, x1, y, &[ROW_H]);
        let row = rect(x0, y, x1, actions_bottom);
        painter.text(
            text.general_confirm_actions,
            &self.fonts.body,
            rect(x0 + 10.0, row.top, x1 - 60.0, row.bottom),
            pal.text,
        );
        let area = self.toggle(
            painter,
            pal,
            row,
            Switch::ConfirmActions,
            self.settings.confirm_actions,
        );
        hits.push((Hit::Toggle(Switch::ConfirmActions), area));
    }

    fn search(
        &self,
        painter: &Painter,
        pal: &Palette,
        x0: f32,
        x1: f32,
        hits: &mut Vec<(Hit, D2D_RECT_F)>,
    ) {
        let lang = self.lang();
        let text = strings(lang);
        let ok_color = if self.dark { 0x30D158 } else { 0x248A3D };
        let warn_color = if self.dark { 0xFF9F0A } else { 0xC96A00 };
        let err_color = if self.dark { 0xFF453A } else { 0xD70015 };
        let (status, dot, note) = match self.service {
            Some(true) => (text.service_running, ok_color, ""),
            _ if settings::is_portable() && crate::pipe::process_elevated().unwrap_or(false) => {
                (text.service_portable_active, ok_color, "")
            }
            _ if settings::is_portable() => (
                text.service_portable,
                warn_color,
                text.service_portable_note,
            ),
            Some(false) => (text.service_stopped, warn_color, text.service_stopped_note),
            None => (text.service_missing, err_color, text.service_missing_note),
        };
        let width = x1 - x0;
        let drives_h = if self.drives.is_empty() {
            ROW_H
        } else {
            ICON_ROW_H * self.drives.len() as f32
        };
        let service_note_h = if note.is_empty() {
            0.0
        } else {
            8.0 + self
                .fonts
                .height(note, &self.fonts.small, width - 20.0)
                .ceil()
                .max(16.0)
                + 2.0
        };
        let start_y = CONTENT_TOP - 4.0;
        let total_h = self.heading_height(text.search_drives_note, width)
            + drives_h
            + 18.0
            + self.heading_height(text.search_web_note, width)
            + ICON_ROW_H * 2.0
            + 18.0
            + self.heading_height(text.search_dict_note, width)
            + ICON_ROW_H
            + 18.0
            + self.heading_height(text.search_dialog_note, width)
            + ICON_ROW_H
            + 18.0
            + self.heading_height("", width)
            + ROW_H
            + service_note_h;
        let view_top = TOOL_H + 2.0;
        let view_bottom = HEIGHT - 12.0;
        let visible_h = view_bottom - start_y;
        let max = (total_h - visible_h).max(0.0);
        self.search_max.set(max);
        self.search_scroll
            .set(self.search_scroll.get().clamp(0.0, max));
        let scroll = self.search_drawn.get().x.clamp(0.0, max);
        let push_visible = |hits: &mut Vec<(Hit, D2D_RECT_F)>, hit: Hit, area: D2D_RECT_F| {
            let top = area.top.max(view_top);
            let bottom = area.bottom.min(view_bottom);
            if bottom > top {
                hits.push((hit, rect(area.left, top, area.right, bottom)));
            }
        };
        painter.clip(rect(x0 - 4.0, view_top, WIDTH - 2.0, view_bottom + 4.0));
        let mut y = self.heading(
            painter,
            pal,
            text.search_drives_title,
            text.search_drives_note,
            (x0, x1),
            start_y - scroll,
        );
        if self.drives.is_empty() {
            let bottom = self.group(painter, pal, x0, x1, y, &[ROW_H]);
            painter.text(
                text.search_no_drives,
                &self.fonts.body,
                rect(x0 + 10.0, y, x1 - 10.0, bottom),
                pal.text2,
            );
            y = bottom;
        } else {
            let heights = vec![ICON_ROW_H; self.drives.len()];
            let bottom = self.group(painter, pal, x0, x1, y, &heights);
            for (letter, volume) in &self.drives {
                let row = rect(x0, y, x1, y + ICON_ROW_H);
                let middle = (row.top + row.bottom) / 2.0;
                let switch = Switch::Drive(*letter);
                let saved = painter.zoom(row, self.press(Hit::Toggle(switch)));
                painter.tile(
                    rect(x0 + 10.0, middle - 11.0, x0 + 32.0, middle + 11.0),
                    Symbol::Drive,
                    0x8E8E93,
                );
                let label = format_drive(lang, *letter, volume);
                painter.text(
                    &label,
                    &self.fonts.body,
                    rect(x0 + 42.0, row.top, x1 - 60.0, row.bottom),
                    pal.text,
                );
                painter.restore(&saved);
                let on = !self.settings.excluded.contains(*letter);
                let area = self.toggle(painter, pal, row, switch, on);
                push_visible(hits, Hit::Toggle(switch), area);
                y += ICON_ROW_H;
            }
            y = bottom;
        }
        y = self.heading(
            painter,
            pal,
            text.search_web_title,
            text.search_web_note,
            (x0, x1),
            y + 18.0,
        );
        let bottom = self.group(painter, pal, x0, x1, y, &[ICON_ROW_H, ICON_ROW_H]);
        let row = rect(x0, y, x1, y + ICON_ROW_H);
        let middle = (row.top + row.bottom) / 2.0;
        let saved = painter.zoom(row, self.press(Hit::Toggle(Switch::WebSuggestions)));
        painter.tile(
            rect(x0 + 10.0, middle - 11.0, x0 + 32.0, middle + 11.0),
            Symbol::Globe,
            0x0A84FF,
        );
        painter.text(
            text.search_web_toggle,
            &self.fonts.body,
            rect(x0 + 42.0, row.top, x1 - 60.0, row.bottom),
            pal.text,
        );
        painter.restore(&saved);
        let area = self.toggle(
            painter,
            pal,
            row,
            Switch::WebSuggestions,
            self.settings.web_suggestions,
        );
        push_visible(hits, Hit::Toggle(Switch::WebSuggestions), area);
        y += ICON_ROW_H;
        let row = rect(x0, y, x1, bottom);
        let middle = (row.top + row.bottom) / 2.0;
        let edit_w = (self
            .fonts
            .width(text.search_custom_sites_edit, &self.fonts.value)
            + 24.0)
            .max(58.0);
        let btn = rect(x1 - 12.0 - edit_w, middle - 13.0, x1 - 12.0, middle + 13.0);
        let hovered = self.hover(Hit::OpenSites);
        painter.tile(
            rect(x0 + 10.0, middle - 11.0, x0 + 32.0, middle + 11.0),
            Symbol::Bookmark,
            0x32ADE6,
        );
        painter.text(
            text.search_custom_sites,
            &self.fonts.body,
            rect(x0 + 42.0, row.top, btn.left - 12.0, row.bottom),
            pal.text,
        );
        let saved = painter.zoom(btn, self.press(Hit::OpenSites));
        painter.round(btn, 7.0, mix(pal.control, pal.control_hover, hovered));
        painter.outline(btn, 7.0, pal.border, 1.0);
        painter.text(
            text.search_custom_sites_edit,
            &self.fonts.centered,
            btn,
            pal.text,
        );
        painter.restore(&saved);
        push_visible(hits, Hit::OpenSites, btn);
        y = bottom;
        y = self.heading(
            painter,
            pal,
            text.search_dict_title,
            text.search_dict_note,
            (x0, x1),
            y + 18.0,
        );
        let bottom = self.group(painter, pal, x0, x1, y, &[ICON_ROW_H]);
        let row = rect(x0, y, x1, bottom);
        let middle = (row.top + row.bottom) / 2.0;
        let saved = painter.zoom(row, self.press(Hit::Toggle(Switch::Dictionary)));
        painter.tile(
            rect(x0 + 10.0, middle - 11.0, x0 + 32.0, middle + 11.0),
            Symbol::Book,
            0x5856D6,
        );
        painter.text(
            text.search_dict_toggle,
            &self.fonts.body,
            rect(x0 + 42.0, row.top, x1 - 60.0, row.bottom),
            pal.text,
        );
        painter.restore(&saved);
        let area = self.toggle(
            painter,
            pal,
            row,
            Switch::Dictionary,
            self.settings.dictionary,
        );
        push_visible(hits, Hit::Toggle(Switch::Dictionary), area);
        y = bottom;
        y = self.heading(
            painter,
            pal,
            text.search_dialog_title,
            text.search_dialog_note,
            (x0, x1),
            y + 18.0,
        );
        let bottom = self.group(painter, pal, x0, x1, y, &[ICON_ROW_H]);
        let row = rect(x0, y, x1, bottom);
        let middle = (row.top + row.bottom) / 2.0;
        let saved = painter.zoom(row, self.press(Hit::Toggle(Switch::FileDialogs)));
        painter.tile(
            rect(x0 + 10.0, middle - 11.0, x0 + 32.0, middle + 11.0),
            Symbol::Folder,
            0x34C759,
        );
        painter.text(
            text.search_dialog_toggle,
            &self.fonts.body,
            rect(x0 + 42.0, row.top, x1 - 60.0, row.bottom),
            pal.text,
        );
        painter.restore(&saved);
        let area = self.toggle(
            painter,
            pal,
            row,
            Switch::FileDialogs,
            self.settings.dialog_switch,
        );
        push_visible(hits, Hit::Toggle(Switch::FileDialogs), area);
        y = bottom;
        y = self.heading(
            painter,
            pal,
            text.search_service_title,
            "",
            (x0, x1),
            y + 18.0,
        );
        let bottom = self.group(painter, pal, x0, x1, y, &[ROW_H]);
        let status_w = self.fonts.width(status, &self.fonts.value);
        let pill_h = 22.0;
        let pill_y = (y + bottom - pill_h) / 2.0;
        let pill_right = x1 - 12.0;
        let pill_left = pill_right - status_w - 32.0;
        painter.text(
            text.search_service_status,
            &self.fonts.body,
            rect(x0 + 12.0, y, pill_left - 12.0, bottom),
            pal.text,
        );
        painter.round(
            rect(pill_left, pill_y, pill_right, pill_y + pill_h),
            pill_h / 2.0,
            color(dot, if self.dark { 0.20 } else { 0.13 }),
        );
        painter.circle(pill_left + 11.0, (y + bottom) / 2.0, 3.8, color(dot, 1.0));
        painter.text(
            status,
            &self.fonts.value,
            rect(pill_left + 20.0, y, pill_right - 10.0, bottom),
            color(dot, 1.0),
        );
        if !note.is_empty() {
            let note_h = self
                .fonts
                .height(note, &self.fonts.small, width - 20.0)
                .ceil()
                .max(16.0);
            painter.text(
                note,
                &self.fonts.small,
                rect(
                    x0 + 10.0,
                    bottom + 8.0,
                    x1 - 10.0,
                    bottom + 8.0 + note_h + 2.0,
                ),
                pal.text2,
            );
        }
        painter.unclip();
        if max > 0.0 {
            let track_top = view_top + 6.0;
            let track_h = view_bottom - 6.0 - track_top;
            let thumb_h = (track_h * visible_h / total_h).max(24.0);
            let thumb_top = track_top + (track_h - thumb_h) * (scroll / max);
            painter.round(
                rect(WIDTH - 10.0, thumb_top, WIDTH - 7.0, thumb_top + thumb_h),
                1.5,
                pal.off,
            );
        }
    }

    fn copied(&self) -> bool {
        self.copied
            .is_some_and(|at| at.elapsed().as_millis() < u128::from(COPY_MS))
    }

    fn about(
        &self,
        painter: &Painter,
        pal: &Palette,
        logo: Option<&ID2D1Bitmap>,
        x0: f32,
        x1: f32,
        hits: &mut Vec<(Hit, D2D_RECT_F)>,
    ) {
        let lang = self.lang();
        let text = strings(lang);
        let middle = (x0 + x1) / 2.0;
        let top = 58.0;
        if let Some(logo) = logo {
            painter.bitmap(logo, rect(middle - 36.0, top, middle + 36.0, top + 72.0));
        }
        painter.text(
            "Gonavo",
            &self.fonts.hero,
            rect(x0, top + 76.0, x1, top + 106.0),
            pal.text,
        );
        let version = format!("{} {}", text.version_prefix, env!("CARGO_PKG_VERSION"));
        let vw = self.fonts.width(&version, &self.fonts.centered) + 20.0;
        let vpill = rect(
            middle - vw / 2.0,
            top + 107.0,
            middle + vw / 2.0,
            top + 127.0,
        );
        painter.round(vpill, 10.0, pal.control);
        painter.text(&version, &self.fonts.centered, vpill, pal.text2);
        painter.text(
            text.about_desc,
            &self.fonts.centered_small,
            rect(middle - 180.0, top + 134.0, middle + 180.0, top + 168.0),
            pal.text2,
        );
        let card_top = top + 184.0;
        let card_bottom = self.group(painter, pal, x0, x1, card_top, &[ROW_H, ROW_H, ROW_H]);
        let author_row = rect(x0, card_top, x1, card_top + ROW_H);
        let author_hovered = self.hover(Hit::OpenAuthor);
        let saved = painter.zoom(author_row, self.press(Hit::OpenAuthor));
        if author_hovered > 0.0 {
            painter.round(
                rect(
                    author_row.left + 4.0,
                    author_row.top + 3.0,
                    author_row.right - 4.0,
                    author_row.bottom - 3.0,
                ),
                8.0,
                faded(pal.hover, author_hovered),
            );
        }
        let author_value = format!("{AUTHOR_NAME} \u{2197}");
        let author_w = self.fonts.width(&author_value, &self.fonts.value);
        let author_left = (x1 - 12.0 - author_w - 6.0).max(x0 + 110.0);
        painter.text(
            text.about_author,
            &self.fonts.body,
            rect(
                x0 + 12.0,
                author_row.top,
                author_left - 10.0,
                author_row.bottom,
            ),
            pal.accent,
        );
        painter.text(
            &author_value,
            &self.fonts.value,
            rect(author_left, author_row.top, x1 - 12.0, author_row.bottom),
            mix(pal.text2, pal.accent, author_hovered),
        );
        painter.restore(&saved);
        hits.push((Hit::OpenAuthor, author_row));
        let feedback_row = rect(x0, author_row.bottom, x1, author_row.bottom + ROW_H);
        let feedback_hovered = self.hover(Hit::OpenFeedback);
        let saved = painter.zoom(feedback_row, self.press(Hit::OpenFeedback));
        if feedback_hovered > 0.0 {
            painter.round(
                rect(
                    feedback_row.left + 4.0,
                    feedback_row.top + 3.0,
                    feedback_row.right - 4.0,
                    feedback_row.bottom - 3.0,
                ),
                8.0,
                faded(pal.hover, feedback_hovered),
            );
        }
        painter.text(
            text.about_feedback,
            &self.fonts.body,
            rect(x0 + 12.0, feedback_row.top, x1 - 60.0, feedback_row.bottom),
            pal.accent,
        );
        painter.text(
            "\u{2197}",
            &self.fonts.value,
            rect(x1 - 40.0, feedback_row.top, x1 - 12.0, feedback_row.bottom),
            mix(pal.text2, pal.accent, feedback_hovered),
        );
        painter.restore(&saved);
        hits.push((Hit::OpenFeedback, feedback_row));
        let email_row = rect(x0, feedback_row.bottom, x1, card_bottom);
        self.email_row(painter, pal, email_row, hits);
    }

    fn email_row(
        &self,
        painter: &Painter,
        pal: &Palette,
        row: D2D_RECT_F,
        hits: &mut Vec<(Hit, D2D_RECT_F)>,
    ) {
        let text = strings(self.lang());
        let copied = self.copied();
        let label = if copied {
            text.about_copied
        } else {
            text.about_copy
        };
        let label_w = self
            .fonts
            .width(text.about_copy, &self.fonts.body)
            .max(self.fonts.width(text.about_copied, &self.fonts.body));
        let pill_w = label_w + 46.0;
        let middle = (row.top + row.bottom) / 2.0;
        let pill = rect(
            row.right - 10.0 - pill_w,
            middle - 13.0,
            row.right - 10.0,
            middle + 13.0,
        );
        let link = rect(row.left, row.top, pill.left - 4.0, row.bottom);
        let link_hovered = self.hover(Hit::OpenEmail);
        let saved = painter.zoom(link, self.press(Hit::OpenEmail));
        if link_hovered > 0.0 {
            painter.round(
                rect(
                    link.left + 4.0,
                    link.top + 3.0,
                    link.right - 2.0,
                    link.bottom - 3.0,
                ),
                8.0,
                faded(pal.hover, link_hovered),
            );
        }
        let address_w = self.fonts.width(EMAIL_ADDRESS, &self.fonts.value);
        let address_right = pill.left - 12.0;
        let address_left = (address_right - address_w).max(row.left + 110.0);
        painter.text(
            text.about_email,
            &self.fonts.body,
            rect(row.left + 12.0, row.top, address_left - 10.0, row.bottom),
            pal.accent,
        );
        painter.text(
            EMAIL_ADDRESS,
            &self.fonts.value,
            rect(address_left, row.top, address_right, row.bottom),
            mix(pal.text2, pal.accent, link_hovered),
        );
        painter.restore(&saved);
        let success = if self.dark {
            color(0x30D158, 1.0)
        } else {
            color(0x248A3D, 1.0)
        };
        let saved = painter.zoom(pill, self.press(Hit::CopyEmail));
        if copied {
            painter.round(
                pill,
                7.0,
                color(0x34C759, if self.dark { 0.20 } else { 0.14 }),
            );
        } else {
            painter.round(
                pill,
                7.0,
                mix(pal.control, pal.control_hover, self.hover(Hit::CopyEmail)),
            );
            painter.outline(pill, 7.0, pal.border, 1.0);
        }
        let foreground = if copied { success } else { pal.text };
        let content_w = 20.0 + self.fonts.width(label, &self.fonts.body);
        let start = (pill.left + pill.right - content_w) / 2.0;
        let glyph = if copied { Symbol::Check } else { Symbol::Copy };
        painter.symbol(
            glyph,
            (start + 7.0, (pill.top + pill.bottom) / 2.0),
            15.0,
            foreground,
        );
        painter.text(
            label,
            &self.fonts.body,
            rect(start + 20.0, pill.top, pill.right - 4.0, pill.bottom),
            foreground,
        );
        painter.restore(&saved);
        hits.push((Hit::CopyEmail, pill));
        hits.push((Hit::OpenEmail, link));
    }

    fn update_status(&self, lang: Language) -> (String, u32, Symbol) {
        let text = strings(lang);
        let (message, tint, glyph) = match &self.update_state {
            UpdateState::Idle | UpdateState::UpToDate if self.just_updated => (
                format_update_done(lang, update::CURRENT_VERSION),
                0x34C759,
                Symbol::Check,
            ),
            UpdateState::Idle => (text.update_idle.to_owned(), 0x8E8E93, Symbol::Sync),
            UpdateState::Checking => (text.update_checking.to_owned(), 0x8E8E93, Symbol::Sync),
            UpdateState::UpToDate => (text.update_uptodate.to_owned(), 0x34C759, Symbol::Check),
            UpdateState::Available(release) => (
                format_update_available(lang, &release.version),
                0x0A84FF,
                Symbol::Download,
            ),
            UpdateState::Downloading(_) => (
                text.update_downloading.to_owned(),
                0x0A84FF,
                Symbol::Download,
            ),
            UpdateState::Launched => (text.update_launched.to_owned(), 0x0A84FF, Symbol::Download),
            UpdateState::CheckFailed => (text.update_failed.to_owned(), 0xFF9500, Symbol::Warning),
            UpdateState::InstallFailed(_) => (
                text.update_install_failed.to_owned(),
                0xFF9500,
                Symbol::Warning,
            ),
        };
        (
            message.trim_end_matches(['.', '\u{3002}']).to_owned(),
            tint,
            glyph,
        )
    }

    fn notes_target(&self) -> (String, String, Notes) {
        let lang = self.lang();
        match self.update_state.release() {
            Some(release) => (
                release.version.clone(),
                release.html_url.clone(),
                notes::for_language(&release.notes, lang),
            ),
            None => (
                update::CURRENT_VERSION.to_owned(),
                update::release_page(update::CURRENT_VERSION),
                notes::current(lang),
            ),
        }
    }

    fn updates(
        &self,
        painter: &Painter,
        pal: &Palette,
        x0: f32,
        x1: f32,
        hits: &mut Vec<(Hit, D2D_RECT_F)>,
    ) {
        let lang = self.lang();
        let text = strings(lang);
        let (status_text, tint, glyph) = self.update_status(lang);
        let checked_text = match self.update_state {
            UpdateState::UpToDate | UpdateState::Available(_) => self
                .update_checked
                .and_then(|unix| last_checked(lang, unix)),
            _ => None,
        };
        let (btn_label, btn_primary, btn_enabled) = match &self.update_state {
            UpdateState::Available(_) | UpdateState::InstallFailed(_) => {
                (text.update_btn_install, true, true)
            }
            UpdateState::Checking | UpdateState::Downloading(_) => {
                (text.update_btn_check, false, false)
            }
            _ => (text.update_btn_check, false, true),
        };
        let btn_w = (self.fonts.width(btn_label, &self.fonts.body) + 26.0).clamp(112.0, 170.0);
        let text_left = x0 + 52.0;
        let text_right = x1 - 12.0 - btn_w - 14.0;
        let title_h = self
            .fonts
            .height(&status_text, &self.fonts.strong, text_right - text_left);
        let small_h = checked_text.as_deref().map_or(0.0, |checked| {
            self.fonts
                .height(checked, &self.fonts.small, text_right - text_left)
                + 2.0
        });
        let block_h = title_h + small_h;
        let first_row = (block_h + 22.0).max(64.0);
        let top = CONTENT_TOP;
        let card_bottom = self.group(painter, pal, x0, x1, top, &[first_row, ROW_H]);
        let middle = top + first_row / 2.0;
        painter.tile(
            rect(x0 + 12.0, middle - 14.0, x0 + 40.0, middle + 14.0),
            glyph,
            tint,
        );
        let text_top = middle - block_h / 2.0;
        painter.text(
            &status_text,
            &self.fonts.strong,
            rect(text_left, text_top, text_right, text_top + title_h + 2.0),
            pal.text,
        );
        if let Some(checked_text) = &checked_text {
            painter.text(
                checked_text,
                &self.fonts.small,
                rect(
                    text_left,
                    text_top + title_h,
                    text_right,
                    text_top + block_h + 2.0,
                ),
                pal.text2,
            );
        }
        let btn_rect = rect(x1 - 12.0 - btn_w, middle - 14.0, x1 - 12.0, middle + 14.0);
        let btn_hover = if btn_enabled {
            self.hover(Hit::UpdateAction)
        } else {
            0.0
        };
        let btn_fill = if btn_primary {
            mix(pal.accent, pal.accent_hover, btn_hover)
        } else {
            mix(pal.control, pal.control_hover, btn_hover)
        };
        let btn_fg = if btn_primary {
            pal.accent_text
        } else if btn_enabled {
            pal.text
        } else {
            pal.text2
        };
        let saved = painter.zoom(btn_rect, self.press(Hit::UpdateAction));
        painter.round(btn_rect, 8.0, btn_fill);
        if !btn_primary {
            painter.outline(btn_rect, 8.0, pal.border, 1.0);
        }
        painter.text(btn_label, &self.fonts.centered, btn_rect, btn_fg);
        painter.restore(&saved);
        if btn_enabled {
            hits.push((Hit::UpdateAction, btn_rect));
        }
        let auto_row = rect(x0, top + first_row, x1, card_bottom);
        painter.text(
            text.update_auto,
            &self.fonts.body,
            rect(x0 + 12.0, auto_row.top, x1 - 60.0, auto_row.bottom),
            pal.text,
        );
        let area = self.toggle(
            painter,
            pal,
            auto_row,
            Switch::UpdateCheck,
            self.settings.update_check,
        );
        hits.push((Hit::Toggle(Switch::UpdateCheck), area));
        let (version, _, notes) = self.notes_target();
        let heading_top = card_bottom + 16.0;
        let link = format!("{} \u{2197}", text.update_btn_releases);
        let link_w = self.fonts.width(&link, &self.fonts.body) + 16.0;
        let link_rect = rect(x1 - link_w, heading_top - 4.0, x1, heading_top + 22.0);
        let link_hovered = self.hover(Hit::OpenReleases);
        let saved = painter.zoom(link_rect, self.press(Hit::OpenReleases));
        if link_hovered > 0.0 {
            painter.round(link_rect, 7.0, faded(pal.hover, link_hovered));
        }
        painter.text(
            &format_whats_new(lang, &version),
            &self.fonts.bold,
            rect(
                x0 + 10.0,
                heading_top,
                link_rect.left - 8.0,
                heading_top + 18.0,
            ),
            pal.text,
        );
        painter.text(
            &link,
            &self.fonts.body,
            rect(
                link_rect.left + 8.0,
                link_rect.top,
                link_rect.right,
                link_rect.bottom,
            ),
            mix(pal.accent, pal.accent_hover, link_hovered),
        );
        painter.restore(&saved);
        hits.push((Hit::OpenReleases, link_rect));
        let card = rect(x0, heading_top + 28.0, x1, HEIGHT - 14.0);
        painter.round(card, GROUP_R, pal.group);
        painter.outline(card, GROUP_R, pal.border, 1.0);
        self.release_notes(painter, pal, card, &version, &notes, text.whats_new_empty);
    }

    fn release_notes(
        &self,
        painter: &Painter,
        pal: &Palette,
        card: D2D_RECT_F,
        key: &str,
        notes: &Notes,
        empty: &str,
    ) {
        if *self.notes_key.borrow() != key {
            self.notes_key.replace(key.to_owned());
            self.notes_scroll.set(0.0);
            self.notes_drawn.set(Spring::at(0.0));
        }
        if notes.is_empty() {
            self.notes_max.set(0.0);
            painter.text(empty, &self.fonts.centered, card, pal.text2);
            return;
        }
        let (pad_x, pad_y, bullet_w, item_gap) = (16.0, 14.0, 14.0, 7.0);
        let left = card.left + pad_x;
        let right = card.right - pad_x;
        let width = right - left;
        let summary_h = if notes.summary.is_empty() {
            0.0
        } else {
            self.fonts
                .height(&notes.summary, &self.fonts.paragraph, width)
        };
        let heights: Vec<f32> = notes
            .details
            .iter()
            .map(|detail| {
                self.fonts
                    .height(detail, &self.fonts.note, width - bullet_w)
            })
            .collect();
        let summary_gap = if summary_h > 0.0 && !heights.is_empty() {
            12.0
        } else {
            0.0
        };
        let content_h = summary_h
            + summary_gap
            + heights.iter().sum::<f32>()
            + item_gap * heights.len().saturating_sub(1) as f32;
        let visible_h = card.bottom - card.top - pad_y * 2.0;
        let max = (content_h - visible_h).max(0.0);
        self.notes_max.set(max);
        self.notes_scroll
            .set(self.notes_scroll.get().clamp(0.0, max));
        let scroll = self.notes_drawn.get().x.clamp(0.0, max);
        let line_h = self.fonts.height("A", &self.fonts.note, 100.0);
        painter.clip(rect(
            card.left + 1.0,
            card.top + pad_y / 2.0,
            card.right - 1.0,
            card.bottom - pad_y / 2.0,
        ));
        let mut y = card.top + pad_y - scroll;
        if summary_h > 0.0 {
            painter.text(
                &notes.summary,
                &self.fonts.paragraph,
                rect(left, y, right, y + summary_h + 2.0),
                pal.text,
            );
            y += summary_h + summary_gap;
        }
        for (detail, height) in notes.details.iter().zip(&heights) {
            painter.circle(left + 3.5, y + line_h / 2.0 + 0.5, 2.2, pal.text2);
            painter.text(
                detail,
                &self.fonts.note,
                rect(left + bullet_w, y, right, y + height + 2.0),
                pal.text,
            );
            y += height + item_gap;
        }
        painter.unclip();
        if max > 0.0 {
            let track_top = card.top + 8.0;
            let track_h = card.bottom - 8.0 - track_top;
            let thumb_h = (track_h * visible_h / content_h).max(24.0);
            let thumb_top = track_top + (track_h - thumb_h) * (scroll / max);
            painter.round(
                rect(
                    card.right - 7.0,
                    thumb_top,
                    card.right - 4.0,
                    thumb_top + thumb_h,
                ),
                1.5,
                pal.off,
            );
        }
    }

    fn wheel(&mut self, delta: f32) {
        let (slot, drawn, max) = match self.page {
            1 => (
                &self.search_scroll,
                &self.search_drawn,
                self.search_max.get(),
            ),
            PAGE_UPDATES => (&self.notes_scroll, &self.notes_drawn, self.notes_max.get()),
            _ => return,
        };
        if max <= 0.0 {
            return;
        }
        let current = slot.get();
        let mut spring = drawn.get();
        let next = wheel_target(&mut spring, current, delta, max);
        if (next - current).abs() > f32::EPSILON {
            slot.set(next);
            if self.hwnd.is_null() || self.still {
                drawn.set(Spring::at(next));
                self.invalidate();
            } else {
                drawn.set(spring);
                self.wake();
            }
        }
    }

    fn select_page(&mut self, page: usize) {
        let page = page.min(PAGE_ICONS.len().saturating_sub(1));
        self.set_page(page);
        if page == 1 {
            self.service = crate::service::running();
            self.refresh_drives();
            self.search_scroll.set(0.0);
            self.search_drawn.set(Spring::at(0.0));
        }
        self.invalidate();
    }

    fn handle_key(&mut self, key: u16) -> bool {
        let control = unsafe { GetKeyState(VK_CONTROL as i32) } < 0
            && unsafe { GetKeyState(VK_MENU as i32) } >= 0;
        let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
        match key {
            VK_TAB if control => {
                let count = PAGE_ICONS.len();
                let next = if shift {
                    (self.page + count - 1) % count
                } else {
                    (self.page + 1) % count
                };
                self.select_page(next);
                true
            }
            0x31..=0x34 if control => {
                self.select_page((key - 0x31) as usize);
                true
            }
            VK_UP => {
                self.wheel(120.0);
                true
            }
            VK_DOWN => {
                self.wheel(-120.0);
                true
            }
            VK_PRIOR => {
                self.wheel(120.0 * 4.0);
                true
            }
            VK_NEXT => {
                self.wheel(-120.0 * 4.0);
                true
            }
            VK_HOME => {
                self.wheel(120.0 * 100.0);
                true
            }
            VK_END => {
                self.wheel(-120.0 * 100.0);
                true
            }
            _ => false,
        }
    }

    fn toggle(
        &self,
        painter: &Painter,
        pal: &Palette,
        row: D2D_RECT_F,
        key: Switch,
        on: bool,
    ) -> D2D_RECT_F {
        let (width, height) = (36.0, 16.0);
        let x = row.right - 10.0 - width;
        let y = (row.top + row.bottom) / 2.0 - height / 2.0;
        let (position, speed) = self
            .toggles
            .get(&key)
            .map_or((if on { 1.0 } else { 0.0 }, 0.0), |(spring, _)| {
                (spring.x, spring.v)
            });
        let track = mix(pal.off, pal.accent, position);
        let saved = painter.zoom(
            rect(x, y, x + width, y + height),
            self.press(Hit::Toggle(key)),
        );
        painter.round(rect(x, y, x + width, y + height), height / 2.0, track);
        let knob = 20.0;
        let stretch = (speed.abs() * 1.5).min(7.0);
        let mut left = x + 2.0 + position * (width - 4.0 - knob);
        let mut right = left + knob;
        if speed >= 0.0 {
            right += stretch;
        } else {
            left -= stretch;
        }
        let (left, right) = (left.max(x + 1.0), right.min(x + width - 1.0));
        let radius = (height - 4.0) / 2.0;
        painter.round(
            rect(left, y + 2.6, right, y + height - 1.4),
            radius,
            pal.knob_shadow,
        );
        painter.round(
            rect(left, y + 2.0, right, y + height - 2.0),
            radius,
            white(1.0),
        );
        painter.restore(&saved);
        rect(x - 6.0, row.top, row.right, row.bottom)
    }

    fn popup(
        &self,
        painter: &Painter,
        pal: &Palette,
        row: D2D_RECT_F,
        value: &str,
        id: Hit,
    ) -> D2D_RECT_F {
        let middle = (row.top + row.bottom) / 2.0;
        let width = self.fonts.width(value, &self.fonts.value);
        let pill_right = row.right - 10.0;
        let pill_left = pill_right - width - 38.0;
        let pill = rect(pill_left, middle - 13.0, pill_right, middle + 13.0);
        let hovered = self.hover(id);
        let saved = painter.zoom(pill, self.press(id));
        if hovered > 0.0 {
            painter.round(pill, 7.0, faded(pal.hover, hovered));
            painter.outline(pill, 7.0, faded(pal.border, hovered), 1.0);
        }
        let cx = pill_right - 13.0;
        painter.circle(
            cx,
            middle,
            9.5,
            mix(pal.control, pal.control_hover, hovered),
        );
        painter.chevrons(cx, middle, pal.text);
        let text_right = cx - 15.0;
        painter.text(
            value,
            &self.fonts.value,
            rect(pill_left + 8.0, row.top, text_right, row.bottom),
            pal.text,
        );
        painter.restore(&saved);
        pill
    }

    fn glass_slider(
        &self,
        painter: &Painter,
        pal: &Palette,
        row: D2D_RECT_F,
        enabled: bool,
        hits: &mut Vec<(Hit, D2D_RECT_F)>,
    ) -> f32 {
        let text = strings(self.lang());
        let middle = (row.top + row.bottom) / 2.0;
        let pct_label = format!("{}%", self.settings.glass_tint.min(100));
        let pct_w = 34.0;
        let pct_right = row.right - 10.0;
        let pct_left = pct_right - pct_w;
        let right_w = self
            .fonts
            .width(text.general_glass_tinted, &self.fonts.small)
            .ceil();
        let left_w = self
            .fonts
            .width(text.general_glass_clear, &self.fonts.small)
            .ceil();
        let right_label_right = pct_left - 6.0;
        let right_label_left = right_label_right - right_w;
        let track_right = right_label_left - 8.0;
        let track_w = 104.0;
        let track_left = track_right - track_w;
        let left_label_right = track_left - 8.0;
        let left_label_left = left_label_right - left_w;

        let caption_color = if enabled {
            pal.text2
        } else {
            faded(pal.text2, 0.5)
        };
        painter.text(
            text.general_glass_clear,
            &self.fonts.caption,
            rect(left_label_left, row.top, left_label_right + 2.0, row.bottom),
            caption_color,
        );
        painter.text(
            text.general_glass_tinted,
            &self.fonts.caption,
            rect(
                right_label_left,
                row.top,
                right_label_right + 2.0,
                row.bottom,
            ),
            caption_color,
        );
        painter.text(
            &pct_label,
            &self.fonts.value,
            rect(pct_left, row.top, pct_right, row.bottom),
            caption_color,
        );

        let frac = (self.settings.glass_tint.min(100) as f32) / 100.0;
        let thumb_x = track_left + track_w * frac;
        let track_rect = rect(track_left, middle - 2.0, track_right, middle + 2.0);
        painter.round(
            track_rect,
            2.0,
            if enabled {
                pal.off
            } else {
                faded(pal.off, 0.5)
            },
        );
        if enabled && frac > 0.0 {
            painter.round(
                rect(
                    track_left,
                    middle - 2.0,
                    thumb_x.max(track_left + 4.0),
                    middle + 2.0,
                ),
                2.0,
                pal.accent,
            );
        }
        let hovered = if enabled {
            self.hover(Hit::GlassTint)
        } else {
            0.0
        };
        let dragging = enabled && self.held == Some(Hit::GlassTint);
        let radius = 7.0 + hovered * 0.8 + if dragging { 0.6 } else { 0.0 };
        painter.circle(thumb_x, middle + 1.0, radius, pal.knob_shadow);
        painter.circle(
            thumb_x,
            middle,
            radius,
            if enabled {
                white(1.0)
            } else {
                faded(white(1.0), 0.55)
            },
        );
        if !self.dark && enabled {
            painter.outline(
                rect(
                    thumb_x - radius,
                    middle - radius,
                    thumb_x + radius,
                    middle + radius,
                ),
                radius,
                pal.border,
                1.0,
            );
        }

        if enabled {
            self.slider_track.set(Some((track_left, track_right)));
            hits.push((
                Hit::GlassTint,
                rect(track_left - 10.0, row.top, track_right + 10.0, row.bottom),
            ));
        } else {
            self.slider_track.set(None);
        }
        left_label_left
    }

    fn set_glass_tint_from_x(&mut self, x: i32) -> bool {
        let Some((left, right)) = self.slider_track.get() else {
            return false;
        };
        let scale = if self.hwnd.is_null() {
            1.0
        } else {
            unsafe { GetDpiForWindow(self.hwnd) as f32 / 96.0 }
        };
        let x_dip = x as f32 / scale;
        let frac = ((x_dip - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
        let next = (frac * 100.0).round() as u8;
        if next != self.settings.glass_tint {
            self.settings.glass_tint = next;
            return true;
        }
        false
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        let scale = unsafe { GetDpiForWindow(self.hwnd) } as f32 / 96.0;
        let (x, y) = (x as f32 / scale, y as f32 / scale);
        self.hits
            .iter()
            .find(|(_, area)| inside(area, x, y))
            .map(|(hit, _)| *hit)
    }

    fn popup_anchor(&self, target: Hit) -> Option<D2D_RECT_F> {
        self.hits
            .iter()
            .find(|(hit, _)| *hit == target)
            .map(|(_, area)| *area)
    }

    fn apply_language(&mut self) {
        let lang = self.lang();
        if let Ok(fonts) = Fonts::new(lang) {
            self.fonts = fonts;
        }
        if !self.hwnd.is_null() {
            unsafe { SetWindowTextW(self.hwnd, wide(strings(lang).settings_title).as_ptr()) };
        }
    }

    fn receive_updates(&mut self) {
        let events: Vec<UpdateEvent> = self.update_rx.try_iter().collect();
        let mut changed_status = false;
        for event in events {
            self.update_state = match (event, &self.update_state) {
                (UpdateEvent::Drives(drives), _) => {
                    self.listing_drives = false;
                    if std::mem::take(&mut self.drives_pending) {
                        self.refresh_drives();
                    }
                    if self.drives != drives {
                        self.drives = drives;
                        self.hovered = None;
                        self.hits.clear();
                        self.invalidate();
                    }
                    continue;
                }
                (UpdateEvent::Checked(true), _) => UpdateState::settled(&update::status()),
                (UpdateEvent::Checked(false), _) => UpdateState::CheckFailed,
                (UpdateEvent::Installed(true), _) => UpdateState::Launched,
                (UpdateEvent::Installed(false), UpdateState::Downloading(release)) => {
                    UpdateState::InstallFailed(release.clone())
                }
                (UpdateEvent::Installed(false), state) => state.clone(),
            };
            changed_status = true;
        }
        if changed_status {
            self.sync_update();
        }
    }

    fn sync_update(&mut self) {
        let status = update::status();
        self.update_checked = status.checked;
        let finished =
            matches!(self.update_state, UpdateState::Downloading(_)) && !update::installing();
        if finished || self.update_state.follows_status() {
            self.update_state = UpdateState::settled(&status);
        }
        self.invalidate();
    }

    fn invalidate(&self) {
        if !self.hwnd.is_null() {
            unsafe { InvalidateRect(self.hwnd, null(), 0) };
        }
    }

    fn switch_on(&self, key: Switch) -> bool {
        match key {
            Switch::Startup => self.startup,
            Switch::ConfirmActions => self.settings.confirm_actions,
            Switch::LiveGlass => self.settings.live_glass,
            Switch::Drive(letter) => !self.settings.excluded.contains(letter),
            Switch::WebSuggestions => self.settings.web_suggestions,
            Switch::Dictionary => self.settings.dictionary,
            Switch::FileDialogs => self.settings.dialog_switch,
            Switch::UpdateCheck => self.settings.update_check,
        }
    }

    fn animate(&mut self, key: Switch) {
        let target = if self.switch_on(key) { 1.0 } else { 0.0 };
        let from = self
            .toggles
            .get(&key)
            .map_or(Spring::at(1.0 - target), |(spring, _)| *spring);
        self.toggles.insert(key, (from, target));
        self.wake();
        self.invalidate();
    }
}

fn premultiplied(mut pixels: Vec<u8>) -> Vec<u8> {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = pixel[3] as u32;
        for channel in &mut pixel[..3] {
            *channel = ((*channel as u32 * alpha + 127) / 255) as u8;
        }
    }
    pixels
}

fn logo_bitmap(target: &ID2D1RenderTarget, logical: f32, dpi: f32) -> Option<ID2D1Bitmap> {
    let size = (logical * dpi / 96.0).round() as u32;
    let pixels = premultiplied(crate::logo::pixels(size));
    unsafe {
        target.CreateBitmap(
            D2D_SIZE_U {
                width: size,
                height: size,
            },
            Some(pixels.as_ptr().cast()),
            size * 4,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
            },
        )
    }
    .ok()
}

fn wheel_target(drawn: &mut Spring, current: f32, delta: f32, max: f32) -> f32 {
    let step = -delta / 120.0 * WHEEL_STEP;
    let mut next = current + step;
    if (next - drawn.x) * step < 0.0 {
        next = drawn.x + step;
    }
    if step * drawn.v < 0.0 {
        drawn.v = 0.0;
    }
    next.clamp(0.0, max)
}

struct TileCache {
    scale: f32,
    images: RefCell<HashMap<(Symbol, u32, u32), ID2D1Bitmap>>,
}

impl TileCache {
    fn new(dpi: f32) -> Self {
        Self {
            scale: dpi / 96.0,
            images: RefCell::default(),
        }
    }

    fn get(
        &self,
        target: &ID2D1RenderTarget,
        symbol: Symbol,
        tint: u32,
        size: f32,
    ) -> windows::core::Result<ID2D1Bitmap> {
        let key = (symbol, tint, size.to_bits());
        if let Some(bitmap) = self.images.borrow().get(&key) {
            return Ok(bitmap.clone());
        }
        let pixels = (size * self.scale).round() as u32;
        let extent = D2D_SIZE_U {
            width: pixels,
            height: pixels,
        };
        let pixel_format = D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        };
        let offscreen = unsafe {
            target.CreateCompatibleRenderTarget(
                None,
                Some(&extent),
                Some(&pixel_format),
                D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
            )
        }?;
        let brush = unsafe { offscreen.CreateSolidColorBrush(&white(1.0), None) }?;
        unsafe {
            offscreen.BeginDraw();
            offscreen.Clear(Some(&black(0.0)));
        }
        let size = pixels as f32 / self.scale;
        let result = symbols::tile(
            &offscreen,
            &brush,
            symbol,
            rect(0.0, 0.0, size, size),
            color(tint, 1.0),
        );
        unsafe { offscreen.EndDraw(None, None) }?;
        result?;
        let bitmap = unsafe { offscreen.GetBitmap() }?;
        self.images.borrow_mut().insert(key, bitmap.clone());
        Ok(bitmap)
    }
}

struct Painter<'a> {
    target: &'a ID2D1RenderTarget,
    brush: &'a ID2D1SolidColorBrush,
    fonts: &'a Fonts,
    tiles: &'a TileCache,
}

impl Painter<'_> {
    fn set(&self, color: D2D1_COLOR_F) {
        unsafe { self.brush.SetColor(&color) };
    }

    fn fill(&self, area: D2D_RECT_F, color: D2D1_COLOR_F) {
        self.set(color);
        unsafe { self.target.FillRectangle(&area, self.brush) };
    }

    fn round(&self, area: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
        self.set(color);
        unsafe {
            self.target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: area,
                    radiusX: radius,
                    radiusY: radius,
                },
                self.brush,
            )
        };
    }

    fn outline(&self, area: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F, width: f32) {
        self.set(color);
        unsafe {
            self.target.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: area,
                    radiusX: radius,
                    radiusY: radius,
                },
                self.brush,
                width,
                None,
            )
        };
    }

    fn circle(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F) {
        self.set(color);
        unsafe {
            self.target.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: x, Y: y },
                    radiusX: radius,
                    radiusY: radius,
                },
                self.brush,
            )
        };
    }

    fn line(&self, from: (f32, f32), to: (f32, f32), width: f32) {
        unsafe {
            self.target.DrawLine(
                Vector2 {
                    X: from.0,
                    Y: from.1,
                },
                Vector2 { X: to.0, Y: to.1 },
                self.brush,
                width,
                None,
            )
        };
    }

    fn chevrons(&self, x: f32, y: f32, color: D2D1_COLOR_F) {
        self.set(color);
        self.line((x - 3.0, y - 1.8), (x, y - 4.6), 1.25);
        self.line((x, y - 4.6), (x + 3.0, y - 1.8), 1.25);
        self.line((x - 3.0, y + 1.8), (x, y + 4.6), 1.25);
        self.line((x, y + 4.6), (x + 3.0, y + 1.8), 1.25);
    }

    fn text(&self, text: &str, format: &IDWriteTextFormat, area: D2D_RECT_F, color: D2D1_COLOR_F) {
        self.set(color);
        if let Ok(layout) =
            self.fonts
                .layout(text, format, area.right - area.left, area.bottom - area.top)
        {
            unsafe {
                self.target.DrawTextLayout(
                    Vector2 {
                        X: area.left,
                        Y: area.top,
                    },
                    &layout,
                    self.brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                )
            };
            return;
        }
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.target.DrawText(
                &text,
                format,
                &area,
                self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            )
        };
    }

    fn tile(&self, area: D2D_RECT_F, symbol: Symbol, tint: u32) {
        if let Ok(tile) = self
            .tiles
            .get(self.target, symbol, tint, area.right - area.left)
        {
            let scale = self.tiles.scale;
            let left = (area.left * scale).round() / scale;
            let top = (area.top * scale).round() / scale;
            let size = unsafe { tile.GetSize() };
            self.bitmap(&tile, rect(left, top, left + size.width, top + size.height));
            return;
        }
        if symbols::tile(self.target, self.brush, symbol, area, color(tint, 1.0)).is_err() {
            self.round(area, (area.right - area.left) * 0.24, color(tint, 1.0));
        }
    }

    fn symbol(&self, symbol: Symbol, center: (f32, f32), size: f32, tint: D2D1_COLOR_F) {
        let _ = symbols::draw(self.target, self.brush, symbol, center, size, tint);
    }

    fn clip(&self, area: D2D_RECT_F) {
        unsafe {
            self.target
                .PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_ALIASED)
        };
    }

    fn unclip(&self) {
        unsafe { self.target.PopAxisAlignedClip() };
    }

    fn zoom(&self, area: D2D_RECT_F, factor: f32) -> Matrix3x2 {
        let saved = self.transform();
        if (factor - 1.0).abs() > f32::EPSILON {
            let centre = Vector2 {
                X: (area.left + area.right) / 2.0,
                Y: (area.top + area.bottom) / 2.0,
            };
            let scaled = Matrix3x2::scale_around(factor, factor, centre) * saved;
            unsafe { self.target.SetTransform(&scaled) };
        }
        saved
    }

    fn transform(&self) -> Matrix3x2 {
        let mut matrix = Matrix3x2::identity();
        unsafe { self.target.GetTransform(&mut matrix) };
        matrix
    }

    fn shift(&self, dx: f32, dy: f32) {
        let moved = Matrix3x2::translation(dx, dy) * self.transform();
        unsafe { self.target.SetTransform(&moved) };
    }

    fn restore(&self, matrix: &Matrix3x2) {
        unsafe { self.target.SetTransform(matrix) };
    }

    fn fade(&self, opacity: f32) -> bool {
        let Ok(layer) = (unsafe { self.target.CreateLayer(None) }) else {
            return false;
        };
        let parameters = D2D1_LAYER_PARAMETERS {
            contentBounds: D2D_RECT_F {
                left: -1e7,
                top: -1e7,
                right: 1e7,
                bottom: 1e7,
            },
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe { self.target.PushLayer(&parameters, &layer) };
        true
    }

    fn unfade(&self) {
        unsafe { self.target.PopLayer() };
    }

    fn bitmap(&self, bitmap: &ID2D1Bitmap, area: D2D_RECT_F) {
        unsafe {
            self.target.DrawBitmap(
                bitmap,
                Some(&area),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            )
        };
    }
}

fn commit(settings: &Settings, owner: HWND) -> bool {
    let lang = settings.resolved_language();
    match settings.save() {
        Ok(()) => {
            unsafe { PostMessageW(owner, APPLY, 0, 0) };
            true
        }
        Err(error) => {
            crate::launcher_window::alert(&format!(
                "{} {error}",
                strings(lang).settings_save_error
            ));
            false
        }
    }
}

fn click(hwnd: HWND, x: i32, y: i32) {
    let Some(hit) = with(|window| window.hit(x, y)).flatten() else {
        return;
    };
    match hit {
        Hit::Page(page) => {
            with(|window| window.select_page(page));
        }
        Hit::Toggle(Switch::Startup) => {
            let Some((enabled, lang)) = with(|window| (!window.startup, window.lang())) else {
                return;
            };
            match settings::set_startup(enabled) {
                Ok(()) => {
                    with(|window| {
                        window.startup = enabled;
                        window.animate(Switch::Startup);
                    });
                }
                Err(error) => crate::launcher_window::alert(&format!(
                    "{} {error}",
                    strings(lang).settings_startup_error
                )),
            }
        }
        Hit::Toggle(Switch::ConfirmActions) => {
            let Some((mut settings, owner)) =
                with(|window| (window.settings.clone(), window.owner))
            else {
                return;
            };
            settings.confirm_actions = !settings.confirm_actions;
            if commit(&settings, owner) {
                with(|window| {
                    window.settings = settings;
                    window.animate(Switch::ConfirmActions);
                });
            }
        }
        Hit::Toggle(Switch::LiveGlass) => {
            let Some((mut settings, owner)) =
                with(|window| (window.settings.clone(), window.owner))
            else {
                return;
            };
            settings.live_glass = !settings.live_glass;
            if commit(&settings, owner) {
                with(|window| {
                    window.settings = settings;
                    window.animate(Switch::LiveGlass);
                });
            }
        }
        Hit::Toggle(Switch::Drive(letter)) => {
            let Some((mut settings, owner)) =
                with(|window| (window.settings.clone(), window.owner))
            else {
                return;
            };
            if settings.excluded.contains(letter) {
                settings.excluded.retain(|existing| existing != letter);
            } else {
                settings.excluded.push(letter);
            }
            if commit(&settings, owner) {
                with(|window| {
                    window.settings = settings;
                    window.animate(Switch::Drive(letter));
                });
            }
        }
        Hit::Toggle(Switch::WebSuggestions) => {
            let Some((mut settings, owner)) =
                with(|window| (window.settings.clone(), window.owner))
            else {
                return;
            };
            settings.web_suggestions = !settings.web_suggestions;
            if commit(&settings, owner) {
                with(|window| {
                    window.settings = settings;
                    window.animate(Switch::WebSuggestions);
                });
            }
        }
        Hit::Toggle(Switch::Dictionary) => {
            let Some((mut settings, owner)) =
                with(|window| (window.settings.clone(), window.owner))
            else {
                return;
            };
            settings.dictionary = !settings.dictionary;
            if commit(&settings, owner) {
                with(|window| {
                    window.settings = settings;
                    window.animate(Switch::Dictionary);
                });
            }
        }
        Hit::Toggle(Switch::FileDialogs) => {
            let Some((mut settings, owner)) =
                with(|window| (window.settings.clone(), window.owner))
            else {
                return;
            };
            settings.dialog_switch = !settings.dialog_switch;
            if commit(&settings, owner) {
                with(|window| {
                    window.settings = settings;
                    window.animate(Switch::FileDialogs);
                });
            }
        }
        Hit::Toggle(Switch::UpdateCheck) => {
            let Some((mut settings, owner)) =
                with(|window| (window.settings.clone(), window.owner))
            else {
                return;
            };
            settings.update_check = !settings.update_check;
            if commit(&settings, owner) {
                with(|window| {
                    window.settings = settings;
                    window.animate(Switch::UpdateCheck);
                });
            }
        }
        Hit::Hotkey => choose_hotkey(hwnd),
        Hit::Language => choose_language(hwnd),
        Hit::Theme => choose_theme(hwnd),
        Hit::Appearance => choose_appearance(hwnd),
        Hit::GlassTint => {}
        Hit::OpenSites => open_custom_sites(),
        Hit::UpdateAction => trigger_update_action(),
        Hit::OpenReleases => open_releases_page(),
        Hit::OpenAuthor => open_url(AUTHOR_URL),
        Hit::OpenFeedback => open_url(FEEDBACK_URL),
        Hit::OpenEmail => open_url(EMAIL_URL),
        Hit::CopyEmail => copy_email(hwnd),
    }
}

fn open_custom_sites() {
    use std::os::windows::ffi::OsStrExt;
    let Ok(path) = crate::web::ensure_sites_file() else {
        return;
    };
    let wide_path: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide_path.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

fn copy_email(hwnd: HWND) {
    let copied = (0..5).any(|attempt| {
        if attempt > 0 {
            thread::sleep(std::time::Duration::from_millis(25));
        }
        crate::launcher_window::copy_to_clipboard(hwnd, EMAIL_ADDRESS)
    });
    if !copied {
        return;
    }
    with(|window| {
        window.copied = Some(Instant::now());
        unsafe { SetTimer(window.hwnd, COPY_TIMER, COPY_MS, None) };
        window.invalidate();
    });
}

fn local_system_time(unix: u64) -> Option<SYSTEMTIME> {
    let ticks = unix.checked_add(11_644_473_600)?.checked_mul(10_000_000)?;
    let file_time = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    if unsafe { FileTimeToSystemTime(&file_time, &mut utc) } == 0
        || unsafe { SystemTimeToTzSpecificLocalTime(null(), &utc, &mut local) } == 0
    {
        return None;
    }
    Some(local)
}

fn format_local(time: &SYSTEMTIME, date: bool) -> Option<String> {
    let mut buffer = [0u16; 80];
    let len = unsafe {
        if date {
            GetDateFormatEx(
                null(),
                DATE_SHORTDATE,
                time,
                null(),
                buffer.as_mut_ptr(),
                buffer.len() as i32,
                null(),
            )
        } else {
            GetTimeFormatEx(
                null(),
                TIME_NOSECONDS,
                time,
                null(),
                buffer.as_mut_ptr(),
                buffer.len() as i32,
            )
        }
    };
    (len > 1).then(|| String::from_utf16_lossy(&buffer[..len as usize - 1]))
}

fn day_number(time: &SYSTEMTIME) -> i64 {
    let month = i64::from(time.wMonth);
    let year = i64::from(time.wYear) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + i64::from(time.wDay) - 1;
    era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year
}

fn checked_day(checked: &SYSTEMTIME, today: &SYSTEMTIME) -> CheckedDay {
    match day_number(today) - day_number(checked) {
        0 => CheckedDay::Today,
        1 => CheckedDay::Yesterday,
        _ => CheckedDay::Earlier,
    }
}

fn last_checked(lang: Language, unix: u64) -> Option<String> {
    let checked = local_system_time(unix)?;
    let today = local_system_time(update::now())?;
    let time = format_local(&checked, false)?;
    let day = checked_day(&checked, &today);
    let when = if day == CheckedDay::Earlier {
        format!("{} {time}", format_local(&checked, true)?)
    } else {
        time
    };
    Some(format_update_last_checked(lang, day, &when))
}

fn post_update_done() {
    let class = wide(CLASS);
    let hwnd = unsafe { FindWindowW(class.as_ptr(), null()) };
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, UPDATE_DONE, 0, 0) };
    }
}

fn trigger_update_action() {
    let Some((state, tx, owner)) = with(|window| {
        (
            window.update_state.clone(),
            window.update_tx.clone(),
            window.owner as usize,
        )
    }) else {
        return;
    };
    match state {
        UpdateState::Available(release) | UpdateState::InstallFailed(release) => {
            with(|window| {
                window.update_state = UpdateState::Downloading(release.clone());
                window.invalidate();
            });
            thread::spawn(move || {
                let installed = update::install_release(&release).is_ok();
                let _ = tx.send(UpdateEvent::Installed(installed));
                post_update_done();
            });
        }
        UpdateState::Checking | UpdateState::Downloading(_) => {}
        _ => {
            update::clear_just_updated();
            with(|window| {
                window.update_state = UpdateState::Checking;
                window.just_updated = false;
                window.invalidate();
            });
            thread::spawn(move || {
                let checked = update::check()
                    .map(|outcome| update::record(&outcome, true))
                    .is_ok();
                let _ = tx.send(UpdateEvent::Checked(checked));
                post_update_done();
                if checked {
                    unsafe { PostMessageW(owner as HWND, UPDATE_CHANGED, 0, 0) };
                }
            });
        }
    }
}

fn open_releases_page() {
    let url = with(|window| match window.update_state.release() {
        Some(release) => release.html_url.clone(),
        None => update::release_page(update::CURRENT_VERSION),
    })
    .unwrap_or_else(|| update::RELEASES_URL.to_owned());
    open_url(&url);
}

fn open_url(url: &str) {
    if crate::pipe::process_elevated().unwrap_or(false)
        && crate::shell::open_unelevated(std::ffi::OsStr::new(url))
    {
        return;
    }
    let open = wide("open");
    let target = wide(url);
    unsafe {
        ShellExecuteW(
            null_mut(),
            open.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

fn popup_origin(hwnd: HWND, anchor: &D2D_RECT_F, scale: f32) -> (POINT, RECT) {
    let mut near = POINT {
        x: (anchor.left * scale) as i32,
        y: (anchor.top * scale) as i32,
    };
    let mut far = POINT {
        x: (anchor.right * scale) as i32,
        y: (anchor.bottom * scale) as i32,
    };
    unsafe {
        ClientToScreen(hwnd, &mut near);
        ClientToScreen(hwnd, &mut far);
    }
    let button = RECT {
        left: near.x,
        top: near.y,
        right: far.x,
        bottom: far.y,
    };
    (far, button)
}

fn choose_theme(hwnd: HWND) {
    let Some((anchor, current, active, scale, dark)) = with(|window| {
        (
            window.popup_anchor(Hit::Theme),
            window.settings.theme_mode,
            window.lang(),
            unsafe { GetDpiForWindow(window.hwnd) } as f32 / 96.0,
            window.dark,
        )
    }) else {
        return;
    };
    let Some(anchor) = anchor else { return };
    let entries: Vec<crate::menu::Entry> = ALL_THEME_MODES
        .iter()
        .enumerate()
        .map(|(index, option)| {
            crate::menu::Entry::checked_item(index + 1, option.label(active), *option == current)
        })
        .collect();
    let (point, button) = popup_origin(hwnd, &anchor, scale);
    let chosen = crate::menu::show(
        hwnd,
        entries,
        crate::menu::Options {
            x: point.x,
            y: point.y + 4,
            right_align: true,
            dark: Some(dark),
            initial_hover: false,
            anchor: Some(button),
        },
    );
    let Some(&picked) = chosen
        .checked_sub(1)
        .and_then(|index| ALL_THEME_MODES.get(index))
    else {
        return;
    };
    if picked == current {
        return;
    }
    let Some((mut settings, owner)) = with(|window| (window.settings.clone(), window.owner)) else {
        return;
    };
    settings.theme_mode = picked;
    if commit(&settings, owner) {
        with(|window| {
            window.settings = settings;
            window.sync_theme();
            window.invalidate();
        });
    }
}

fn choose_appearance(hwnd: HWND) {
    let Some((anchor, current, active, scale, dark)) = with(|window| {
        (
            window.popup_anchor(Hit::Appearance),
            window.settings.glass_style,
            window.lang(),
            unsafe { GetDpiForWindow(window.hwnd) } as f32 / 96.0,
            window.dark,
        )
    }) else {
        return;
    };
    let Some(anchor) = anchor else { return };
    let entries: Vec<crate::menu::Entry> = ALL_GLASS_STYLES
        .iter()
        .enumerate()
        .map(|(index, option)| {
            crate::menu::Entry::checked_item(index + 1, option.label(active), *option == current)
        })
        .collect();
    let (point, button) = popup_origin(hwnd, &anchor, scale);
    let chosen = crate::menu::show(
        hwnd,
        entries,
        crate::menu::Options {
            x: point.x,
            y: point.y + 4,
            right_align: true,
            dark: Some(dark),
            initial_hover: false,
            anchor: Some(button),
        },
    );
    let Some(&picked) = chosen
        .checked_sub(1)
        .and_then(|index| ALL_GLASS_STYLES.get(index))
    else {
        return;
    };
    if picked == current {
        return;
    }
    let Some((mut settings, owner)) = with(|window| (window.settings.clone(), window.owner)) else {
        return;
    };
    settings.glass_style = picked;
    if commit(&settings, owner) {
        with(|window| {
            window.settings = settings;
            window.invalidate();
        });
    }
}

fn choose_language(hwnd: HWND) {
    let Some((anchor, current, active, scale, dark)) = with(|window| {
        (
            window.popup_anchor(Hit::Language),
            window.settings.language,
            window.lang(),
            unsafe { GetDpiForWindow(window.hwnd) } as f32 / 96.0,
            window.dark,
        )
    }) else {
        return;
    };
    let Some(anchor) = anchor else { return };
    let entries: Vec<crate::menu::Entry> = ALL_SETTINGS
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let label = option.menu_label(active);
            crate::menu::Entry::checked_item(index + 1, &label, *option == current)
        })
        .collect();
    let (point, button) = popup_origin(hwnd, &anchor, scale);
    let chosen = crate::menu::show(
        hwnd,
        entries,
        crate::menu::Options {
            x: point.x,
            y: point.y + 4,
            right_align: true,
            dark: Some(dark),
            initial_hover: false,
            anchor: Some(button),
        },
    );
    let Some(&picked) = chosen
        .checked_sub(1)
        .and_then(|index| ALL_SETTINGS.get(index))
    else {
        return;
    };
    if picked == current {
        return;
    }
    let Some((mut settings, owner)) = with(|window| (window.settings.clone(), window.owner)) else {
        return;
    };
    settings.language = picked;
    if commit(&settings, owner) {
        with(|window| {
            window.settings = settings;
            window.apply_language();
            window.invalidate();
        });
    }
}

fn choose_hotkey(hwnd: HWND) {
    let Some((anchor, current, scale, dark)) = with(|window| {
        (
            window.popup_anchor(Hit::Hotkey),
            window.settings.hotkey.clone(),
            unsafe { GetDpiForWindow(window.hwnd) } as f32 / 96.0,
            window.dark,
        )
    }) else {
        return;
    };
    let Some(anchor) = anchor else { return };
    let mut options: Vec<String> = HOTKEYS.iter().map(|label| label.to_string()).collect();
    if !options.contains(&current) {
        options.push(current.clone());
    }
    let entries: Vec<crate::menu::Entry> = options
        .iter()
        .enumerate()
        .map(|(index, label)| crate::menu::Entry::checked_item(index + 1, label, *label == current))
        .collect();
    let (point, button) = popup_origin(hwnd, &anchor, scale);
    let chosen = crate::menu::show(
        hwnd,
        entries,
        crate::menu::Options {
            x: point.x,
            y: point.y + 4,
            right_align: true,
            dark: Some(dark),
            initial_hover: false,
            anchor: Some(button),
        },
    );
    let Some(label) = chosen.checked_sub(1).and_then(|index| options.get(index)) else {
        return;
    };
    if *label == current || crate::launcher::Hotkey::parse(label).is_none() {
        return;
    }
    let Some((mut settings, owner)) = with(|window| (window.settings.clone(), window.owner)) else {
        return;
    };
    settings.hotkey = label.clone();
    if commit(&settings, owner) {
        with(|window| {
            window.settings = settings;
            window.invalidate();
        });
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_CREATE => {
            with(|window| window.create(hwnd));
            0
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            unsafe { BeginPaint(hwnd, &mut paint) };
            with(|window| window.paint());
            unsafe { EndPaint(hwnd, &paint) };
            0
        }
        WM_ERASEBKGND => 1,
        FRAME_TICK => {
            with(|window| window.tick());
            0
        }
        WM_DEVICECHANGE => {
            unsafe { SetTimer(hwnd, DRIVE_TIMER, 450, None) };
            1
        }
        WM_TIMER if w == DRIVE_TIMER => {
            unsafe { KillTimer(hwnd, DRIVE_TIMER) };
            with(|window| window.refresh_drives());
            0
        }
        WM_TIMER if w == COPY_TIMER => {
            unsafe { KillTimer(hwnd, COPY_TIMER) };
            with(|window| {
                window.copied = None;
                window.invalidate();
            });
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((w >> 16) & 0xffff) as u16 as i16 as f32;
            with(|window| window.wheel(delta));
            0
        }
        UPDATE_DONE => {
            with(|window| window.receive_updates());
            0
        }
        WM_MOUSEMOVE => {
            let x = (l & 0xffff) as i16 as i32;
            let y = ((l >> 16) & 0xffff) as i16 as i32;
            with(|window| {
                if !window.tracking {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe { TrackMouseEvent(&mut track) };
                    window.tracking = true;
                }
                if window.held == Some(Hit::GlassTint) {
                    if window.set_glass_tint_from_x(x) {
                        window.invalidate();
                    }
                    return;
                }
                let next = window.hit(x, y);
                if next != window.hovered {
                    window.hovered = next;
                    if window.still {
                        window.invalidate();
                    } else {
                        window.wake();
                    }
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            with(|window| {
                window.tracking = false;
                if window.hovered.take().is_some() {
                    if window.still {
                        window.invalidate();
                    } else {
                        window.wake();
                    }
                }
            });
            0
        }
        WM_SETCURSOR => {
            if (l & 0xffff) as u32 == HTCLIENT {
                let interactive = with(|window| window.hovered.is_some()).unwrap_or(false);
                let cursor = if interactive { IDC_HAND } else { IDC_ARROW };
                unsafe { SetCursor(LoadCursorW(null_mut(), cursor)) };
                return 1;
            }
            unsafe { DefWindowProcW(hwnd, message, w, l) }
        }
        WM_LBUTTONDOWN => {
            let x = (l & 0xffff) as i16 as i32;
            let y = ((l >> 16) & 0xffff) as i16 as i32;
            let pressed = with(|window| {
                window.held = window.hit(x, y);
                if window.held == Some(Hit::GlassTint) {
                    window.set_glass_tint_from_x(x);
                    window.invalidate();
                } else {
                    window.wake();
                }
                window.held.is_some()
            })
            .unwrap_or(false);
            if pressed {
                unsafe { SetCapture(hwnd) };
            }
            0
        }
        WM_CAPTURECHANGED => {
            with(|window| {
                if window.held.take().is_some() {
                    window.wake();
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let x = (l & 0xffff) as i16 as i32;
            let y = ((l >> 16) & 0xffff) as i16 as i32;
            let released = with(|window| {
                let held = window.held.take();
                if held == Some(Hit::GlassTint) {
                    window.set_glass_tint_from_x(x);
                    window.invalidate();
                    return (held, Some((window.settings.clone(), window.owner)));
                }
                window.wake();
                (held, None)
            });
            if let Some((Some(held), slider_commit)) = released {
                unsafe { ReleaseCapture() };
                if held == Hit::GlassTint {
                    if let Some((settings, owner)) = slider_commit {
                        let _ = commit(&settings, owner);
                    }
                } else {
                    click(hwnd, x, y);
                }
            }
            0
        }
        WM_ACTIVATE => {
            with(|window| {
                window.service = crate::service::running();
                window.invalidate();
            });
            0
        }
        WM_DPICHANGED => {
            let suggested = unsafe { &*(l as *const RECT) };
            unsafe {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
            with(|window| {
                window.surface = None;
                window.invalidate();
            });
            0
        }
        WM_SIZE => {
            with(|window| {
                let width = (l & 0xffff) as u32;
                let height = ((l >> 16) & 0xffff) as u32;
                if width == 0 || height == 0 {
                    return;
                }
                let dpi = unsafe { GetDpiForWindow(window.hwnd) } as f32;
                let healthy = match window.surface.as_mut().map(|surface| &mut surface.backend) {
                    Some(Backend::Hwnd(target)) => {
                        let _ = unsafe { target.Resize(&D2D_SIZE_U { width, height }) };
                        true
                    }
                    Some(Backend::Flip(flip)) => flip.resize(width, height, dpi),
                    None => true,
                };
                if !healthy {
                    window.surface = None;
                    window.invalidate();
                }
            });
            0
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            with(|window| {
                let (dark, high_contrast, still) =
                    (window.dark, window.high_contrast, window.still);
                window.sync_theme();
                if dark != window.dark
                    || high_contrast != window.high_contrast
                    || still != window.still
                {
                    window.invalidate();
                }
            });
            0
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_KEYDOWN => {
            let handled = with(|window| window.handle_key(w as u16)).unwrap_or(false);
            if handled {
                0
            } else {
                unsafe { DefWindowProcW(hwnd, message, w, l) }
            }
        }
        WM_COMMAND if (w & 0xffff) as i32 == IDCANCEL => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_CLOSE => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            STATE.with(|state| {
                if let Ok(mut state) = state.try_borrow_mut() {
                    *state = None;
                }
            });
            crate::broker::compact_heap();
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: u16, month: u16, day: u16) -> SYSTEMTIME {
        SYSTEMTIME {
            wYear: year,
            wMonth: month,
            wDay: day,
            ..Default::default()
        }
    }

    fn sample_release(notes: &str) -> Release {
        Release {
            tag: "v9.9.9".to_owned(),
            version: "9.9.9".to_owned(),
            html_url: update::release_page("9.9.9"),
            asset_url: None,
            asset_name: None,
            checksums_url: None,
            notes: notes.to_owned(),
        }
    }

    fn overlaps(a: &D2D_RECT_F, b: &D2D_RECT_F) -> bool {
        a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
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
    fn settings_pages_stay_inside_the_window_in_every_language_and_state() {
        use windows::Win32::Foundation::RECT as WinRect;
        use windows::Win32::Graphics::Gdi::HDC as WinHdc;
        use windows_sys::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
        };

        let snapshot_dir = std::env::var("GONAVO_UI_SNAPSHOT_DIR")
            .ok()
            .map(std::path::PathBuf::from);
        if let Some(dir) = &snapshot_dir {
            std::fs::create_dir_all(dir).unwrap();
        }

        let long_notes = format!(
            "### English\n\nA long summary that wraps across several lines of the notes card so the layout has to handle more than one line of text.\n\n{}",
            (1..=24)
                .map(|n| format!(
                    "- Change number {n} has enough words to wrap onto a second line inside the card.\n"
                ))
                .collect::<String>()
        );
        let two_drives = vec![('C', "Windows".to_owned()), ('D', "Projects".to_owned())];
        let six_drives = vec![
            ('C', "Windows".to_owned()),
            ('D', "Projects".to_owned()),
            ('E', "Media Archive".to_owned()),
            ('F', "Backup 2026".to_owned()),
            ('G', "Games".to_owned()),
            ('H', String::new()),
        ];

        for dpi in [96.0f32, 120.0, 144.0, 192.0] {
            let scale = dpi / 96.0;
            let px_w = (WIDTH * scale).round() as i32;
            let px_h = (HEIGHT * scale).round() as i32;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let hdc = unsafe { CreateCompatibleDC(null_mut()) };
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: px_w,
                    biHeight: -px_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = null_mut();
            let hbm =
                unsafe { CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
            let old = unsafe { SelectObject(hdc, hbm) };
            let sub = WinRect {
                left: 0,
                top: 0,
                right: px_w,
                bottom: px_h,
            };

            let languages: &[crate::i18n::LanguageSetting] = if dpi == 144.0 {
                &ALL_SETTINGS
            } else {
                &[
                    crate::i18n::LanguageSetting::Fixed(Language::Vi),
                    crate::i18n::LanguageSetting::Fixed(Language::Ru),
                ]
            };

            for &language in languages {
                let settings = Settings {
                    language,
                    hotkey: "Ctrl+Shift+Space".to_owned(),
                    ..Settings::default()
                };
                let mut window = Window::new(null_mut(), 0, settings).unwrap();
                window.update_checked = Some(update::now());
                let dc_target = unsafe { window.factory.CreateDCRenderTarget(&props) }.unwrap();
                unsafe { dc_target.BindDC(WinHdc(hdc), &sub) }.unwrap();
                let target: ID2D1RenderTarget = windows::core::Interface::cast(&dc_target).unwrap();
                let brush = unsafe { target.CreateSolidColorBrush(&white(1.0), None) }.unwrap();
                let tiles = TileCache::new(dpi);
                let logo = logo_bitmap(&target, 34.0, dpi);
                let logo_large = logo_bitmap(&target, 72.0, dpi);
                assert!(logo.is_some() && logo_large.is_some());
                let lang = window.lang();
                let text = strings(lang);
                let x0 = SIDE_W + 14.0;
                let x1 = WIDTH - 20.0;

                let render = |window: &Window, dark: bool, hc: bool| -> Vec<(Hit, D2D_RECT_F)> {
                    let pal = palette(dark, hc);
                    let painter = Painter {
                        target: &target,
                        brush: &brush,
                        fonts: &window.fonts,
                        tiles: &tiles,
                    };
                    let mut hits = Vec::new();
                    unsafe {
                        target.BeginDraw();
                        target.Clear(Some(&pal.content));
                    }
                    window.draw(
                        &painter,
                        &pal,
                        logo.as_ref(),
                        logo_large.as_ref(),
                        &mut hits,
                    );
                    unsafe { target.EndDraw(None, None) }.unwrap();
                    for (_, area) in &hits {
                        assert!(
                            area.left >= 0.0
                                && area.top >= 0.0
                                && area.right <= WIDTH
                                && area.bottom <= HEIGHT
                                && area.right > area.left
                                && area.bottom > area.top,
                            "hit out of bounds for {lang:?} page {} dpi {dpi}: {area:?}",
                            window.page
                        );
                    }
                    assert_eq!(
                        hits.iter()
                            .filter(|(hit, _)| matches!(hit, Hit::Page(_)))
                            .count(),
                        PAGE_ICONS.len()
                    );
                    hits
                };

                let dump = |name: &str| {
                    if let Some(dir) = &snapshot_dir {
                        let slice = unsafe {
                            std::slice::from_raw_parts(
                                bits as *const u8,
                                (px_w * px_h * 4) as usize,
                            )
                        };
                        write_bmp(&dir.join(name), px_w, px_h, slice);
                    }
                };

                window.page = 0;
                for (dark, hc) in [(false, false), (true, false), (true, true)] {
                    window.dark = dark;
                    window.high_contrast = hc;
                    let hits = render(&window, dark, hc);
                    let find = |wanted: Hit| {
                        hits.iter()
                            .find(|(hit, _)| *hit == wanted)
                            .map(|(_, area)| *area)
                    };
                    let hotkey = find(Hit::Hotkey).unwrap();
                    let lang_hit = find(Hit::Language).unwrap();
                    let theme_hit = find(Hit::Theme).unwrap();
                    let style_hit = find(Hit::Appearance).unwrap();
                    let tint_hit = find(Hit::GlassTint).unwrap();
                    let startup_hit = find(Hit::Toggle(Switch::Startup)).unwrap();
                    let confirm_hit = find(Hit::Toggle(Switch::ConfirmActions)).unwrap();
                    let live_hit = find(Hit::Toggle(Switch::LiveGlass)).unwrap();
                    let clear_w = window
                        .fonts
                        .width(text.general_glass_clear, &window.fonts.small)
                        .ceil();
                    assert!(
                        window
                            .fonts
                            .width(text.general_glass_tint, &window.fonts.body)
                            <= tint_hit.left - clear_w - (x0 + 10.0) - 6.0,
                        "general_glass_tint overflows in {lang:?}"
                    );
                    assert!(
                        window
                            .fonts
                            .width(text.general_live_glass, &window.fonts.body)
                            <= live_hit.left - (x0 + 10.0) - 8.0,
                        "general_live_glass overflows in {lang:?}"
                    );
                    assert!(
                        window.fonts.width(text.general_hotkey, &window.fonts.body)
                            <= hotkey.left - (x0 + 10.0) - 8.0,
                        "general_hotkey overflows in {lang:?}"
                    );
                    assert!(
                        window
                            .fonts
                            .width(text.general_language, &window.fonts.body)
                            <= lang_hit.left - (x0 + 10.0) - 8.0,
                        "general_language overflows in {lang:?}"
                    );
                    assert!(
                        window.fonts.width(text.general_theme, &window.fonts.body)
                            <= theme_hit.left - (x0 + 10.0) - 8.0,
                        "general_theme overflows in {lang:?}"
                    );
                    assert!(
                        window
                            .fonts
                            .width(text.general_appearance, &window.fonts.body)
                            <= style_hit.left - (x0 + 10.0) - 8.0,
                        "general_appearance overflows in {lang:?}"
                    );
                    assert!(
                        window.fonts.width(text.general_startup, &window.fonts.body)
                            <= startup_hit.left - (x0 + 10.0) - 8.0,
                        "general_startup overflows in {lang:?}"
                    );
                    assert!(
                        window
                            .fonts
                            .width(text.general_confirm_actions, &window.fonts.body)
                            <= confirm_hit.left - (x0 + 10.0) - 8.0,
                        "general_confirm_actions overflows in {lang:?}"
                    );
                    assert!(
                        confirm_hit.bottom + (ROW_H - 16.0) / 2.0 <= HEIGHT - 8.0,
                        "general page overflows in {lang:?}"
                    );
                    if dpi == 144.0 && !hc {
                        if language == crate::i18n::LanguageSetting::Fixed(Language::Vi) {
                            dump(if dark {
                                "settings_vi_dark_general.bmp"
                            } else {
                                "settings_vi_light_general.bmp"
                            });
                        } else if dark
                            && language == crate::i18n::LanguageSetting::Fixed(Language::Ru)
                        {
                            dump("settings_ru_dark_general.bmp");
                        }
                    }
                }

                window.page = 1;
                window.pill = Spring::at(pill_top(window.page));
                window.high_contrast = false;
                for (drive_list, service) in [
                    (Vec::new(), Some(true)),
                    (two_drives.clone(), Some(false)),
                    (six_drives.clone(), None),
                ] {
                    window.drives = drive_list;
                    window.service = service;
                    window.search_scroll.set(0.0);
                    window.dark = true;
                    let hits = render(&window, true, false);
                    let status_label = match service {
                        Some(true) => text.service_running,
                        Some(false) => text.service_stopped,
                        None => text.service_missing,
                    };
                    let status_pill_w =
                        window.fonts.width(status_label, &window.fonts.value) + 32.0;
                    let status_label_w = window
                        .fonts
                        .width(text.search_service_status, &window.fonts.body);
                    assert!(
                        x0 + 12.0 + status_label_w <= x1 - 12.0 - status_pill_w - 8.0,
                        "service status row overflows in {lang:?} ({status_label})"
                    );
                    if window.drives.len() == 6 {
                        assert!(
                            window.search_max.get() > 0.0,
                            "6-drive search page should scroll in {lang:?}"
                        );
                        if dpi == 144.0
                            && language == crate::i18n::LanguageSetting::Fixed(Language::Vi)
                        {
                            dump("settings_vi_dark_search6_top.bmp");
                        }
                        window.wheel(-120.0 * 100.0);
                        assert_eq!(window.search_scroll.get(), window.search_max.get());
                        let scrolled_hits = render(&window, true, false);
                        assert!(
                            scrolled_hits
                                .iter()
                                .any(|(hit, _)| *hit == Hit::Toggle(Switch::FileDialogs)),
                            "scrolled 6-drive search page should expose DialogSwitch toggle"
                        );
                        assert!(
                            window
                                .fonts
                                .width(text.search_dialog_toggle, &window.fonts.body)
                                <= (x1 - 60.0) - (x0 + 42.0) - 4.0,
                            "search_dialog_toggle overflows in {lang:?}"
                        );
                        if dpi == 144.0
                            && language == crate::i18n::LanguageSetting::Fixed(Language::Vi)
                        {
                            dump("settings_vi_dark_search6_bottom.bmp");
                        }
                        window.wheel(120.0 * 100.0);
                        assert_eq!(window.search_scroll.get(), 0.0);
                    } else if window.drives.len() == 2 {
                        assert!(
                            hits.iter()
                                .any(|(hit, _)| *hit == Hit::Toggle(Switch::Drive('C')))
                        );
                        if dpi == 144.0
                            && language == crate::i18n::LanguageSetting::Fixed(Language::Ru)
                        {
                            dump("settings_ru_dark_search2.bmp");
                        }
                    }
                }

                let cases = [
                    (PAGE_ABOUT, UpdateState::Idle, false, false),
                    (PAGE_ABOUT, UpdateState::Idle, false, true),
                    (PAGE_UPDATES, UpdateState::Idle, false, false),
                    (PAGE_UPDATES, UpdateState::UpToDate, true, false),
                    (PAGE_UPDATES, UpdateState::UpToDate, false, false),
                    (
                        PAGE_UPDATES,
                        UpdateState::Available(sample_release(&long_notes)),
                        false,
                        false,
                    ),
                    (
                        PAGE_UPDATES,
                        UpdateState::Available(sample_release("")),
                        false,
                        false,
                    ),
                    (PAGE_UPDATES, UpdateState::Checking, false, false),
                    (PAGE_UPDATES, UpdateState::CheckFailed, false, false),
                    (
                        PAGE_UPDATES,
                        UpdateState::InstallFailed(sample_release(&long_notes)),
                        false,
                        false,
                    ),
                    (
                        PAGE_ABOUT,
                        UpdateState::Available(sample_release(&long_notes)),
                        false,
                        false,
                    ),
                ];

                for (page, state, just_updated, copied) in &cases {
                    window.page = *page;
                    window.pill = Spring::at(pill_top(window.page));
                    window.update_state = state.clone();
                    window.just_updated = *just_updated;
                    window.copied = copied.then(Instant::now);
                    window.notes_key.replace(String::new());
                    window.dark = false;
                    let hits = render(&window, false, false);
                    let find = |wanted: Hit| {
                        hits.iter()
                            .find(|(hit, _)| *hit == wanted)
                            .map(|(_, area)| *area)
                    };
                    if *page == PAGE_ABOUT {
                        let copy = find(Hit::CopyEmail).unwrap();
                        let email = find(Hit::OpenEmail).unwrap();
                        assert!(find(Hit::OpenAuthor).is_some());
                        assert!(!overlaps(&copy, &email));
                        if dpi == 144.0 && !*copied && matches!(state, UpdateState::Idle) {
                            if language == crate::i18n::LanguageSetting::Fixed(Language::Vi) {
                                dump("settings_vi_light_about.bmp");
                            } else if language == crate::i18n::LanguageSetting::Fixed(Language::Ja)
                            {
                                window.dark = true;
                                render(&window, true, false);
                                dump("settings_ja_dark_about.bmp");
                            }
                        }
                        continue;
                    }
                    let releases = find(Hit::OpenReleases).unwrap();
                    assert!(find(Hit::Toggle(Switch::UpdateCheck)).is_some());
                    let whats_new = format_whats_new(lang, update::CURRENT_VERSION);
                    assert!(
                        window.fonts.width(&whats_new, &window.fonts.bold)
                            <= releases.left - (x0 + 10.0) - 4.0,
                        "whats_new collides with OpenReleases in {lang:?}"
                    );
                    if dpi == 144.0 && *just_updated {
                        if language == crate::i18n::LanguageSetting::Fixed(Language::Vi) {
                            dump("settings_vi_light_updates.bmp");
                            window.dark = true;
                            render(&window, true, false);
                            dump("settings_vi_dark_updates.bmp");
                        } else if language == crate::i18n::LanguageSetting::Fixed(Language::De) {
                            dump("settings_de_light_updates.bmp");
                        }
                    }
                    let long = state
                        .release()
                        .is_some_and(|release| !release.notes.is_empty());
                    if long {
                        assert!(window.notes_max.get() > 0.0);
                        window.wheel(-120.0 * 100.0);
                        assert_eq!(window.notes_scroll.get(), window.notes_max.get());
                        window.wheel(120.0 * 100.0);
                        assert_eq!(window.notes_scroll.get(), 0.0);
                    }
                }
            }

            unsafe {
                SelectObject(hdc, old);
                DeleteObject(hbm);
                DeleteDC(hdc);
            }
        }
    }

    #[test]
    fn wheel_reverses_from_the_visible_position_and_keeps_fractional_steps() {
        let mut spring = Spring { x: 73.0, v: 170.0 };
        let up = wheel_target(&mut spring, 160.0, 30.0, 200.0);
        assert_eq!(up, 61.0);
        assert_eq!(spring.v, 0.0);
        assert_eq!(wheel_target(&mut spring, up, 30.0, 200.0), 49.0);
        spring.v = -200.0;
        let down = wheel_target(&mut spring, 0.0, -120.0, 200.0);
        assert_eq!(down, 121.0);
        assert_eq!(spring.v, 0.0);
        assert_eq!(wheel_target(&mut spring, down, -360.0, 200.0), 200.0);
    }

    #[test]
    fn opposite_wheel_steps_return_to_the_same_target_while_moving() {
        let mut spring = Spring { x: 17.9, v: -170.0 };
        let down = wheel_target(&mut spring, 0.0, -120.0, 200.0);
        assert_eq!(down, WHEEL_STEP);
        spring = Spring { x: 31.2, v: 105.0 };
        assert_eq!(wheel_target(&mut spring, down, 120.0, 200.0), 0.0);
        assert_eq!(spring.v, 0.0);
    }

    #[test]
    fn scrolling_reuses_layouts_without_mixing_fonts_or_wrapping_widths() {
        let fonts = Fonts::new(Language::Vi).unwrap();
        let note = strings(Language::Vi).search_dialog_note;
        let first = fonts.layout(note, &fonts.small, 400.0, 40.0).unwrap();
        let shifted = fonts.layout(note, &fonts.small, 400.0, 39.99997).unwrap();
        assert_eq!(first.as_raw(), shifted.as_raw());
        let narrow = fonts.layout(note, &fonts.small, 280.0, 40.0).unwrap();
        let label = fonts.layout(note, &fonts.body, 400.0, 40.0).unwrap();
        assert_ne!(first.as_raw(), narrow.as_raw());
        assert_ne!(first.as_raw(), label.as_raw());
    }

    #[test]
    fn drive_updates_preserve_search_page_and_exclusions() {
        let settings = Settings {
            excluded: "E".to_owned(),
            ..Settings::default()
        };
        let mut window = Window::new(null_mut(), 0, settings).unwrap();
        window.select_page(1);
        let fixed = ('C', "Windows".to_owned());
        let usb = ('E', "USB".to_owned());
        for drives in [
            vec![fixed.clone(), usb.clone()],
            vec![fixed.clone()],
            vec![fixed, usb],
        ] {
            window.listing_drives = true;
            assert!(
                window
                    .update_tx
                    .send(UpdateEvent::Drives(drives.clone()))
                    .is_ok()
            );
            window.receive_updates();
            assert_eq!(window.drives, drives);
            assert!(!window.listing_drives);
            assert_eq!(window.page, 1);
            assert!(window.switch_on(Switch::Drive('C')));
            assert!(!window.switch_on(Switch::Drive('E')));
        }
    }

    #[test]
    fn settings_page_selection_and_scroll_clamp_cleanly() {
        let mut window = Window::new(null_mut(), 0, Settings::default()).unwrap();
        window.select_page(2);
        assert_eq!(window.page, 2);
        window.select_page(99);
        assert_eq!(window.page, PAGE_ICONS.len() - 1);
        window.select_page(1);
        assert_eq!(window.page, 1);
        window.search_max.set(120.0);
        window.wheel(-120.0);
        assert_eq!(window.search_scroll.get(), WHEEL_STEP);
        window.wheel(-120.0 * 10.0);
        assert_eq!(window.search_scroll.get(), 120.0);
        window.select_page(1);
        assert_eq!(window.search_scroll.get(), 0.0);
    }

    #[test]
    fn names_today_and_yesterday_across_month_and_year_ends() {
        let day = |a: SYSTEMTIME, b: SYSTEMTIME| checked_day(&a, &b);
        assert_eq!(day(date(2026, 12, 6), date(2026, 12, 6)), CheckedDay::Today);
        assert_eq!(
            day(date(2026, 12, 5), date(2026, 12, 6)),
            CheckedDay::Yesterday
        );
        assert_eq!(
            day(date(2026, 11, 30), date(2026, 12, 1)),
            CheckedDay::Yesterday
        );
        assert_eq!(
            day(date(2024, 2, 29), date(2024, 3, 1)),
            CheckedDay::Yesterday
        );
        assert_eq!(
            day(date(2026, 12, 31), date(2027, 1, 1)),
            CheckedDay::Yesterday
        );
        assert_eq!(
            day(date(2026, 12, 4), date(2026, 12, 6)),
            CheckedDay::Earlier
        );
        assert_eq!(
            day(date(2026, 12, 7), date(2026, 12, 6)),
            CheckedDay::Earlier
        );
        assert_eq!(
            day_number(&date(2000, 3, 1)) - day_number(&date(2000, 2, 28)),
            2
        );
        assert_eq!(
            day_number(&date(2100, 3, 1)) - day_number(&date(2100, 2, 28)),
            1
        );
        assert_eq!(
            day_number(&date(2027, 1, 1)) - day_number(&date(2026, 1, 1)),
            365
        );
    }
}

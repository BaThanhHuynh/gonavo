use crate::glass::{Scene, Shape};
use crate::motion::{BOUNCE, GLIDE, PILL, Spring, ease, reduced_motion, stretch};
use crate::pipe::wide;
use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows::Win32::Foundation::HWND as WinHwnd;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ROUNDED_RECT, ID2D1DeviceContext,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_REGULAR, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
};
use windows::core::{BOOL, PCWSTR};
use windows_numerics::Vector2;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, EndPaint,
    GetMonitorInfoW, GetSysColor, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    PAINTSTRUCT, PtInRect, SYS_COLOR_INDEX,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_RETURN,
    VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "GonavoPopupMenu";
const USE_HOST_BACKDROP: u32 = 17;
const CORNER_PREFERENCE: u32 = 33;
const CORNER_DO_NOT_ROUND: u32 = 1;
const MARGIN: f32 = 12.0;
const RADIUS: f32 = 11.5;
const PAD_Y: f32 = 5.5;
const ROW_H: f32 = 26.0;
const SEP_H: f32 = 11.0;
const INSET_X: f32 = 5.5;
const HOVER_R: f32 = 6.5;
const TEXT_L_PLAIN: f32 = 14.0;
const TEXT_L_CHECK: f32 = 26.0;
const TEXT_R: f32 = 14.0;
const SHORTCUT_GAP: f32 = 32.0;
const MIN_WIDTH: f32 = 160.0;
const MENU_TIMER: usize = 1;
const FRAME_MS: u32 = 8;
const OPEN_SCALE: f32 = 0.92;
const CLOSE_SCALE: f32 = 0.96;
const CLOSE_S: f32 = 0.11;
const FAMILIES: [&str; 4] = ["SF Pro Text", "Inter", "Segoe UI Variable Text", "Segoe UI"];

#[derive(Clone)]
pub struct Entry {
    pub id: usize,
    pub label: String,
    pub shortcut: String,
    pub checked: bool,
    pub separator: bool,
}

impl Entry {
    pub fn item(id: usize, raw: &str) -> Self {
        let (label, shortcut) = raw.split_once('\t').unwrap_or((raw, ""));
        Self {
            id,
            label: label.to_owned(),
            shortcut: shortcut.to_owned(),
            checked: false,
            separator: false,
        }
    }

    pub fn checked_item(id: usize, raw: &str, checked: bool) -> Self {
        let mut entry = Self::item(id, raw);
        entry.checked = checked;
        entry
    }

    pub fn separator() -> Self {
        Self {
            id: 0,
            label: String::new(),
            shortcut: String::new(),
            checked: false,
            separator: true,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Options {
    pub x: i32,
    pub y: i32,
    pub right_align: bool,
    pub dark: Option<bool>,
    pub initial_hover: bool,
    pub anchor: Option<RECT>,
}

struct Row {
    entry: Entry,
    top: f32,
    bottom: f32,
}

struct State {
    scene: Scene,
    factory: IDWriteFactory,
    left_fmt: IDWriteTextFormat,
    right_fmt: IDWriteTextFormat,
    rows: Vec<Row>,
    card_w: f32,
    card_h: f32,
    text_l: f32,
    scale: f32,
    dark: bool,
    high_contrast: bool,
    hover: Option<usize>,
    still: bool,
    ticking: bool,
    frame_at: Option<Instant>,
    present: Spring,
    origin: Vector2,
    pill_y: Spring,
    pill_a: Spring,
    leaving: Option<Instant>,
    tracking: bool,
    opened: Instant,
    done: bool,
    dismissed_by_blur: bool,
    chosen: usize,
    anchor: Option<RECT>,
}

thread_local! {
    static ACTIVE: RefCell<Option<State>> = const { RefCell::new(None) };
}

pub fn system_dark() -> bool {
    let mut light = 1u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut light as *mut u32).cast(),
            &mut size,
        )
    };
    light == 0
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn pick_family(factory: &IDWriteFactory) -> &'static str {
    let mut collection: Option<IDWriteFontCollection> = None;
    if unsafe { factory.GetSystemFontCollection(&mut collection, false) }.is_ok()
        && let Some(collection) = collection
    {
        for name in FAMILIES {
            let mut index = 0;
            let mut exists = BOOL(0);
            let wide_name = wide(name);
            if unsafe {
                collection.FindFamilyName(PCWSTR(wide_name.as_ptr()), &mut index, &mut exists)
            }
            .is_ok()
                && exists.as_bool()
            {
                return name;
            }
        }
    }
    "Segoe UI"
}

fn make_format(
    factory: &IDWriteFactory,
    family: &str,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) -> windows::core::Result<IDWriteTextFormat> {
    let format = unsafe {
        factory.CreateTextFormat(
            PCWSTR(wide(family).as_ptr()),
            None,
            DWRITE_FONT_WEIGHT_REGULAR,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            13.0,
            PCWSTR(wide("").as_ptr()),
        )
    }?;
    unsafe {
        format.SetTextAlignment(align)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        format.SetTrimming(
            &DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            },
            None,
        )?;
    }
    Ok(format)
}

fn measure_width(factory: &IDWriteFactory, format: &IDWriteTextFormat, text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let Ok(layout) = (unsafe { factory.CreateTextLayout(&units, format, 1200.0, ROW_H) }) else {
        return text.chars().count() as f32 * 7.2;
    };
    let mut metrics = DWRITE_TEXT_METRICS::default();
    if unsafe { layout.GetMetrics(&mut metrics) }.is_ok() {
        metrics.widthIncludingTrailingWhitespace.ceil()
    } else {
        text.chars().count() as f32 * 7.2
    }
}

fn system_color(index: SYS_COLOR_INDEX) -> D2D1_COLOR_F {
    let value = unsafe { GetSysColor(index) };
    rgba(
        (value & 0xff) as f32 / 255.0,
        ((value >> 8) & 0xff) as f32 / 255.0,
        ((value >> 16) & 0xff) as f32 / 255.0,
        1.0,
    )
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

pub(crate) fn show(owner: HWND, entries: Vec<Entry>, options: Options) -> usize {
    if entries.is_empty() {
        return 0;
    }
    let Ok(factory) =
        (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) })
    else {
        return 0;
    };
    let family = pick_family(&factory);
    let Ok(left_fmt) = make_format(&factory, family, DWRITE_TEXT_ALIGNMENT_LEADING) else {
        return 0;
    };
    let Ok(right_fmt) = make_format(&factory, family, DWRITE_TEXT_ALIGNMENT_TRAILING) else {
        return 0;
    };

    let any_checked = entries.iter().any(|e| !e.separator && e.checked);
    let text_l = if any_checked {
        TEXT_L_CHECK
    } else {
        TEXT_L_PLAIN
    };
    let mut max_label = 0.0f32;
    let mut max_shortcut = 0.0f32;
    for entry in entries.iter().filter(|e| !e.separator) {
        max_label = max_label.max(measure_width(&factory, &left_fmt, &entry.label));
        if !entry.shortcut.is_empty() {
            max_shortcut = max_shortcut.max(measure_width(&factory, &right_fmt, &entry.shortcut));
        }
    }
    let shortcut_span = if max_shortcut > 0.0 {
        SHORTCUT_GAP + max_shortcut
    } else {
        0.0
    };
    let card_w = (text_l + max_label + shortcut_span + TEXT_R).max(MIN_WIDTH);
    let mut y = PAD_Y;
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let h = if entry.separator { SEP_H } else { ROW_H };
        rows.push(Row {
            entry,
            top: y,
            bottom: y + h,
        });
        y += h;
    }
    let card_h = y + PAD_Y;

    let instance = unsafe { GetModuleHandleW(null()) };
    let class = wide(CLASS);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(menu_proc),
        hInstance: instance,
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    unsafe { RegisterClassW(&wc) };

    let dpi = if !owner.is_null() {
        let d = unsafe { GetDpiForWindow(owner) };
        if d > 0 { d } else { 96 }
    } else {
        96
    };
    let scale = dpi as f32 / 96.0;
    let margin_px = (MARGIN * scale).round() as i32;
    let card_w_px = (card_w * scale).ceil() as i32;
    let card_h_px = (card_h * scale).ceil() as i32;
    let total_w_px = card_w_px + margin_px * 2;
    let total_h_px = card_h_px + margin_px * 2;

    let anchor = POINT {
        x: options.x,
        y: options.y,
    };
    let mut work = RECT {
        left: 0,
        top: 0,
        right: unsafe { GetSystemMetrics(SM_CXSCREEN) },
        bottom: unsafe { GetSystemMetrics(SM_CYSCREEN) },
    };
    let monitor = unsafe { MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST) };
    if !monitor.is_null() {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 {
            work = info.rcWork;
        }
    }

    let mut card_x = if options.right_align {
        options.x - card_w_px
    } else {
        options.x
    };
    let mut card_y = options.y;
    if card_x + card_w_px > work.right - 6 {
        card_x = work.right - 6 - card_w_px;
    }
    if card_x < work.left + 6 {
        card_x = work.left + 6;
    }
    if card_y + card_h_px > work.bottom - 6 {
        card_y = (options.y - card_h_px).max(work.top + 6);
    }
    if card_y < work.top + 6 {
        card_y = work.top + 6;
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            class.as_ptr(),
            wide("").as_ptr(),
            WS_POPUP | WS_CLIPSIBLINGS,
            card_x - margin_px,
            card_y - margin_px,
            total_w_px,
            total_h_px,
            owner,
            null_mut(),
            instance,
            null::<c_void>(),
        )
    };
    if hwnd.is_null() {
        return 0;
    }
    let enable: BOOL = true.into();
    let no_round = CORNER_DO_NOT_ROUND;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            USE_HOST_BACKDROP,
            (&enable as *const BOOL).cast(),
            size_of::<BOOL>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            CORNER_PREFERENCE,
            (&no_round as *const u32).cast(),
            size_of::<u32>() as u32,
        );
    }

    let Ok(mut scene) = Scene::new(WinHwnd(hwnd), total_w_px, total_h_px, 1) else {
        unsafe { DestroyWindow(hwnd) };
        return 0;
    };
    let dark = options.dark.unwrap_or_else(system_dark);
    let high_contrast = system_high_contrast();
    let tint = if dark {
        rgba(0.15, 0.15, 0.17, 0.84)
    } else {
        rgba(0.95, 0.95, 0.96, 0.86)
    };
    if !high_contrast {
        let _ = scene.set_frost(18.0, 1.5);
        let _ = scene.set_glass(
            0,
            Some(Shape {
                left: margin_px as f32,
                top: margin_px as f32,
                width: card_w_px as f32,
                height: card_h_px as f32,
                radius: RADIUS * scale,
            }),
        );
        let _ = scene.set_tint(0, tint);
        let _ = scene.set_opacity(0, 1.0);
    } else {
        let _ = scene.set_glass(0, None);
    }

    let initial_hover = options
        .initial_hover
        .then(|| rows.iter().position(|r| !r.entry.separator))
        .flatten();
    let still = reduced_motion();
    let origin = Vector2 {
        X: margin_px as f32 + ((options.x - card_x).clamp(0, card_w_px)) as f32,
        Y: margin_px as f32
            + if card_y < options.y {
                card_h_px as f32
            } else {
                0.0
            },
    };
    let pill_top = initial_hover.map_or(0.0, |index| rows[index].top);
    let state = State {
        scene,
        factory,
        left_fmt,
        right_fmt,
        rows,
        card_w,
        card_h,
        text_l,
        scale,
        dark,
        high_contrast,
        hover: initial_hover,
        still,
        ticking: false,
        frame_at: None,
        present: Spring::at(if still { 1.0 } else { 0.0 }),
        origin,
        pill_y: Spring::at(pill_top),
        pill_a: Spring::at(if initial_hover.is_some() { 1.0 } else { 0.0 }),
        leaving: None,
        tracking: false,
        opened: Instant::now(),
        done: false,
        dismissed_by_blur: false,
        chosen: 0,
        anchor: options.anchor,
    };
    ACTIVE.with(|cell| *cell.borrow_mut() = Some(state));
    paint_active();
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
    kick(hwnd);

    let mut message = MSG::default();
    loop {
        let done = ACTIVE.with(|cell| cell.borrow().as_ref().is_none_or(|s| s.done));
        if done {
            break;
        }
        let status = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
        if status <= 0 {
            if status == 0 {
                unsafe { PostQuitMessage(message.wParam as i32) };
            }
            break;
        }
        if swallow_anchor_click(hwnd, &message) {
            continue;
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    let (chosen, blurred) = with_active(|s| (s.chosen, s.dismissed_by_blur)).unwrap_or((0, false));
    if !blurred && !owner.is_null() {
        unsafe { SetForegroundWindow(owner) };
    }
    fade_out(hwnd);
    ACTIVE.with(|cell| cell.borrow_mut().take());
    unsafe { DestroyWindow(hwnd) };
    chosen
}

fn fade_out(hwnd: HWND) {
    let animate = with_active(|state| {
        if state.still {
            return false;
        }
        state.leaving = Some(Instant::now());
        true
    })
    .unwrap_or(false);
    if !animate {
        return;
    }
    unsafe { SetTimer(hwnd, MENU_TIMER, FRAME_MS, None) };
    let mut message = MSG::default();
    while with_active(|state| state.leaving.is_some()).unwrap_or(false)
        && unsafe { IsWindow(hwnd) } != 0
    {
        let status = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
        if status <= 0 {
            if status == 0 {
                unsafe { PostQuitMessage(message.wParam as i32) };
            }
            break;
        }
        if swallow_anchor_click(hwnd, &message) {
            continue;
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    unsafe { KillTimer(hwnd, MENU_TIMER) };
}

fn swallow_anchor_click(menu: HWND, message: &MSG) -> bool {
    if message.hwnd == menu || !matches!(message.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) {
        return false;
    }
    let Some(anchor) = with_active(|state| state.anchor).flatten() else {
        return false;
    };
    if unsafe { PtInRect(&anchor, message.pt) } == 0 {
        return false;
    }
    with_active(|state| state.done = true);
    true
}

fn kick(hwnd: HWND) {
    let start = with_active(|state| {
        if state.ticking {
            return false;
        }
        state.ticking = true;
        state.frame_at = None;
        true
    })
    .unwrap_or(false);
    if start {
        unsafe { SetTimer(hwnd, MENU_TIMER, FRAME_MS, None) };
    }
}

fn advance(state: &mut State) -> (bool, bool) {
    let now = Instant::now();
    let dt = state
        .frame_at
        .map_or(1.0 / 120.0, |at| now.duration_since(at).as_secs_f32())
        .min(0.05);
    state.frame_at = Some(now);
    let still = state.still;
    let opening = state
        .present
        .toward_within(1.0, BOUNCE, dt, still, 0.002, 0.05);
    let (target, alpha) = match state.hover {
        Some(index) => (state.rows[index].top, 1.0),
        None => (state.pill_y.x, 0.0),
    };
    let sliding = state
        .pill_y
        .toward_within(target, PILL, dt, still, 0.05, 1.0);
    let fading = state
        .pill_a
        .toward_within(alpha, GLIDE, dt, still, 0.01, 0.1);
    (opening || sliding || fading, sliding || fading)
}

fn focus(state: &mut State, next: Option<usize>) {
    if let Some(index) = next
        && (state.pill_a.x < 0.05 || state.still)
    {
        state.pill_y = Spring::at(state.rows[index].top);
    }
    state.hover = next;
}

fn mix(a: D2D1_COLOR_F, b: D2D1_COLOR_F, t: f32) -> D2D1_COLOR_F {
    let t = t.clamp(0.0, 1.0);
    rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

fn with_active<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    ACTIVE.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn present(state: &State) {
    let (opacity, zoom) = match state.leaving {
        Some(at) => {
            let out = ease((at.elapsed().as_secs_f32() / CLOSE_S).min(1.0));
            (1.0 - out, 1.0 - (1.0 - CLOSE_SCALE) * out)
        }
        None => (
            (state.present.x * 1.6).clamp(0.0, 1.0),
            OPEN_SCALE + (1.0 - OPEN_SCALE) * state.present.x,
        ),
    };
    let _ = state.scene.set_presence(opacity, zoom, state.origin);
}

fn paint_active() {
    let _ = with_active(|state| {
        present(state);
        let _ = state.scene.draw(state.scale, None, |dc| {
            draw_menu(dc, state);
            Ok(())
        });
    });
}

fn draw_menu(dc: &ID2D1DeviceContext, state: &State) {
    let dark = state.dark;
    let hc = state.high_contrast;
    let x0 = MARGIN;
    let y0 = MARGIN;
    let x1 = x0 + state.card_w;
    let y1 = y0 + state.card_h;

    let Ok(brush) = (unsafe { dc.CreateSolidColorBrush(&rgba(0.0, 0.0, 0.0, 1.0), None) }) else {
        return;
    };

    if hc {
        let card = D2D1_ROUNDED_RECT {
            rect: rect(x0, y0, x1, y1),
            radiusX: RADIUS,
            radiusY: RADIUS,
        };
        unsafe {
            brush.SetColor(&system_color(COLOR_WINDOW));
            dc.FillRoundedRectangle(&card, &brush);
        }
    } else {
        let shadow_layers: [(f32, f32, f32); 4] = if dark {
            [
                (1.0, 1.5, 0.14),
                (2.5, 2.5, 0.08),
                (4.5, 3.5, 0.045),
                (7.0, 4.5, 0.02),
            ]
        } else {
            [
                (1.0, 1.0, 0.085),
                (2.5, 2.0, 0.05),
                (4.5, 3.0, 0.025),
                (7.0, 4.0, 0.012),
            ]
        };
        for (spread, dy, alpha) in shadow_layers {
            unsafe { brush.SetColor(&rgba(0.0, 0.0, 0.0, alpha)) };
            let rr = D2D1_ROUNDED_RECT {
                rect: rect(x0 - spread, y0 - spread + dy, x1 + spread, y1 + spread + dy),
                radiusX: RADIUS + spread * 0.65,
                radiusY: RADIUS + spread * 0.65,
            };
            unsafe { dc.DrawRoundedRectangle(&rr, &brush, 2.0, None) };
        }
    }

    let text_color = if hc {
        system_color(COLOR_WINDOWTEXT)
    } else if dark {
        rgba(1.0, 1.0, 1.0, 0.92)
    } else {
        rgba(0.0, 0.0, 0.0, 0.88)
    };
    let shortcut_color = if hc {
        system_color(COLOR_WINDOWTEXT)
    } else if dark {
        rgba(1.0, 1.0, 1.0, 0.48)
    } else {
        rgba(0.0, 0.0, 0.0, 0.45)
    };
    let sep_color = if hc {
        system_color(COLOR_WINDOWTEXT)
    } else if dark {
        rgba(1.0, 1.0, 1.0, 0.12)
    } else {
        rgba(0.0, 0.0, 0.0, 0.10)
    };
    let hover_color = if hc {
        system_color(COLOR_HIGHLIGHT)
    } else if dark {
        rgba(0.04, 0.52, 1.0, 1.0)
    } else {
        rgba(0.0, 0.48, 1.0, 1.0)
    };
    let active_text = if hc {
        system_color(COLOR_HIGHLIGHTTEXT)
    } else {
        rgba(1.0, 1.0, 1.0, 1.0)
    };

    let glow = state.pill_a.x.clamp(0.0, 1.0);
    if glow > 0.0 {
        let stretch = stretch(state.pill_y.v, 10.0);
        let pill = D2D1_ROUNDED_RECT {
            rect: rect(
                x0 + INSET_X,
                y0 + state.pill_y.x - stretch / 2.0,
                x1 - INSET_X,
                y0 + state.pill_y.x + ROW_H + stretch / 2.0,
            ),
            radiusX: HOVER_R,
            radiusY: HOVER_R,
        };
        let mut color = hover_color;
        color.a *= glow;
        unsafe {
            brush.SetColor(&color);
            dc.FillRoundedRectangle(&pill, &brush);
        }
    }

    for row in &state.rows {
        let top = y0 + row.top;
        let bottom = y0 + row.bottom;
        if row.entry.separator {
            let line_y = ((top + bottom) / 2.0).floor() + 0.5;
            unsafe {
                brush.SetColor(&sep_color);
                dc.DrawLine(
                    Vector2 {
                        X: x0 + INSET_X + 6.0,
                        Y: line_y,
                    },
                    Vector2 {
                        X: x1 - INSET_X - 6.0,
                        Y: line_y,
                    },
                    &brush,
                    1.0,
                    None,
                );
            }
            continue;
        }
        let near = (1.0 - (row.top - state.pill_y.x).abs() / ROW_H).clamp(0.0, 1.0)
            * state.pill_a.x.clamp(0.0, 1.0);
        let fg = mix(text_color, active_text, near);
        unsafe { brush.SetColor(&fg) };
        if row.entry.checked {
            let cy = (top + bottom) / 2.0;
            unsafe {
                dc.DrawLine(
                    Vector2 {
                        X: x0 + 10.5,
                        Y: cy + 0.2,
                    },
                    Vector2 {
                        X: x0 + 13.3,
                        Y: cy + 3.2,
                    },
                    &brush,
                    1.6,
                    None,
                );
                dc.DrawLine(
                    Vector2 {
                        X: x0 + 13.3,
                        Y: cy + 3.2,
                    },
                    Vector2 {
                        X: x0 + 18.5,
                        Y: cy - 3.6,
                    },
                    &brush,
                    1.6,
                    None,
                );
            }
        }
        let label_units: Vec<u16> = row.entry.label.encode_utf16().collect();
        let label_rect = rect(x0 + state.text_l, top, x1 - TEXT_R, bottom);
        unsafe {
            dc.DrawText(
                &label_units,
                &state.left_fmt,
                &label_rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        if !row.entry.shortcut.is_empty() {
            unsafe { brush.SetColor(&mix(shortcut_color, active_text, near)) };
            let sc_units: Vec<u16> = row.entry.shortcut.encode_utf16().collect();
            let sc_rect = rect(x0 + state.text_l, top, x1 - TEXT_R, bottom);
            unsafe {
                dc.DrawText(
                    &sc_units,
                    &state.right_fmt,
                    &sc_rect,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }

    let border_color = if hc {
        system_color(COLOR_WINDOWTEXT)
    } else if dark {
        rgba(1.0, 1.0, 1.0, 0.16)
    } else {
        rgba(0.0, 0.0, 0.0, 0.12)
    };
    let stroke = if hc { 1.5 } else { 1.0 / state.scale };
    let half = stroke * 0.5;
    let border = D2D1_ROUNDED_RECT {
        rect: rect(x0 + half, y0 + half, x1 - half, y1 - half),
        radiusX: RADIUS - half,
        radiusY: RADIUS - half,
    };
    unsafe {
        brush.SetColor(&border_color);
        dc.DrawRoundedRectangle(&border, &brush, stroke, None);
    }
    let _ = &state.factory;
}

fn hit_row(state: &State, x_px: i32, y_px: i32) -> Option<usize> {
    let x = x_px as f32 / state.scale - MARGIN;
    let y = y_px as f32 / state.scale - MARGIN;
    if x < 0.0 || x > state.card_w || y < 0.0 || y > state.card_h {
        return None;
    }
    state
        .rows
        .iter()
        .position(|row| !row.entry.separator && y >= row.top && y < row.bottom)
}

fn step_hover(state: &mut State, forward: bool) {
    let selectable: Vec<usize> = state
        .rows
        .iter()
        .enumerate()
        .filter_map(|(i, row)| (!row.entry.separator).then_some(i))
        .collect();
    if selectable.is_empty() {
        return;
    }
    let next = match state
        .hover
        .and_then(|cur| selectable.iter().position(|&i| i == cur))
    {
        Some(pos) if forward => selectable[(pos + 1) % selectable.len()],
        Some(pos) => selectable[(pos + selectable.len() - 1) % selectable.len()],
        None if forward => selectable[0],
        None => *selectable.last().unwrap(),
    };
    focus(state, Some(next));
}

unsafe extern "system" fn menu_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            unsafe {
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
            }
            paint_active();
            0
        }
        WM_ERASEBKGND => 1,
        WM_TIMER if wparam == MENU_TIMER => {
            let stop = with_active(|state| {
                if state
                    .leaving
                    .is_some_and(|at| at.elapsed().as_secs_f32() >= CLOSE_S)
                {
                    state.leaving = None;
                    return true;
                }
                let (moving, redraw) = advance(state);
                present(state);
                if redraw {
                    let _ = state.scene.draw(state.scale, None, |dc| {
                        draw_menu(dc, state);
                        Ok(())
                    });
                }
                if !moving && state.leaving.is_none() {
                    state.ticking = false;
                    return true;
                }
                false
            })
            .unwrap_or(true);
            if stop {
                unsafe { KillTimer(hwnd, MENU_TIMER) };
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let changed = with_active(|state| {
                if !state.tracking {
                    state.tracking = true;
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe { TrackMouseEvent(&mut track) };
                }
                let next = hit_row(state, x, y);
                if !state.done && next != state.hover {
                    focus(state, next);
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
            if changed {
                kick(hwnd);
            }
            0
        }
        WM_MOUSELEAVE => {
            let changed = with_active(|state| {
                state.tracking = false;
                !state.done && state.hover.take().is_some()
            })
            .unwrap_or(false);
            if changed {
                kick(hwnd);
            }
            0
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            with_active(|state| {
                if state.done {
                    return;
                }
                if message == WM_RBUTTONUP && state.opened.elapsed().as_millis() < 140 {
                    return;
                }
                if let Some(index) = hit_row(state, x, y) {
                    state.chosen = state.rows[index].entry.id;
                    state.done = true;
                } else {
                    state.done = true;
                }
            });
            0
        }
        WM_KEYDOWN => {
            let key = wparam as u16;
            let repaint = with_active(|state| match key {
                _ if state.done => false,
                VK_ESCAPE => {
                    state.done = true;
                    false
                }
                VK_RETURN => {
                    let target = state
                        .hover
                        .or_else(|| state.rows.iter().position(|r| !r.entry.separator));
                    if let Some(index) = target {
                        state.chosen = state.rows[index].entry.id;
                    }
                    state.done = true;
                    false
                }
                VK_DOWN => {
                    step_hover(state, true);
                    true
                }
                VK_UP => {
                    step_hover(state, false);
                    true
                }
                VK_HOME => {
                    let first = state.rows.iter().position(|r| !r.entry.separator);
                    focus(state, first);
                    true
                }
                VK_END => {
                    let last = state.rows.iter().rposition(|r| !r.entry.separator);
                    focus(state, last);
                    true
                }
                _ => false,
            })
            .unwrap_or(false);
            if repaint {
                kick(hwnd);
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE as usize {
                with_active(|state| {
                    state.dismissed_by_blur = true;
                    state.done = true;
                });
            }
            0
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => {
            with_active(|state| {
                state.done = true;
            });
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

use crate::menu::system_high_contrast;
use crate::motion::{ARRIVE, FrameClock, GLIDE, GROW, Spring, reduced_motion};
use crate::page;
use std::ffi::c_void;
use std::mem::size_of;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::thread;
use std::time::Instant;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
    ExifOrientationMode,
};
use windows::Storage::StorageFile;
use windows::Storage::Streams::InMemoryRandomAccessStream;
use windows::Win32::Foundation::SIZE as ShellSize;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_INCACHEONLY,
    SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY,
};
use windows::core::HSTRING;
use windows_sys::Win32::Foundation::{
    HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, AlphaBlend, BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BLENDFUNCTION, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_GRAYTEXT, COLOR_WINDOW,
    COLOR_WINDOWTEXT, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DeleteDC, DeleteObject, DrawTextW, FF_SWISS, FW_SEMIBOLD, FillRect, GdiFlush, GetDC, GetDIBits,
    GetMonitorInfoW, GetObjectW, GetSysColor, HBITMAP, HDC, HGDIOBJ, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromRect, OUT_DEFAULT_PRECIS, ReleaseDC, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT, VARIABLE_PITCH,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN, FindClose, FindFirstFileW,
    WIN32_FIND_DATAW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_TOPMOST, IsWindowVisible, KillTimer, PostMessageW,
    RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetTimer,
    SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_APP, WM_NCHITTEST, WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};

const DELAY_MS: u32 = 450;
const SHOW_TIMER: usize = 1;
const SWITCH_MS: u32 = 140;
const READY: u32 = WM_APP + 41;
const FRAME: u32 = WM_APP + 42;
const MAX_LOADS: usize = 2;
const DIM: f32 = 35.0;
const CLOSE_SCALE: f32 = 0.94;
const RADIUS: f32 = 10.0;
const SHADOW: f32 = 18.0;
const SHADOW_ALPHA: f32 = 0.26;
const SHADOW_STEPS: usize = 256;
const HTTRANSPARENT: LRESULT = -1;
const IMAGE_SIDE: f32 = 320.0;
const PAD: f32 = 12.0;
const HEADER: f32 = 24.0;
const GAP: f32 = 8.0;

const TEXT_EXTENSIONS: &[&str] = &[
    "txt",
    "md",
    "markdown",
    "log",
    "csv",
    "tsv",
    "json",
    "jsonc",
    "xml",
    "yaml",
    "yml",
    "toml",
    "ini",
    "cfg",
    "conf",
    "rs",
    "py",
    "js",
    "mjs",
    "ts",
    "jsx",
    "tsx",
    "c",
    "h",
    "cpp",
    "hpp",
    "cc",
    "cs",
    "java",
    "kt",
    "go",
    "rb",
    "php",
    "html",
    "htm",
    "css",
    "scss",
    "sql",
    "sh",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "lua",
    "r",
    "swift",
    "dart",
    "vue",
    "svelte",
    "env",
    "properties",
    "gradle",
    "tex",
    "srt",
    "hlsl",
];

#[derive(Clone, Copy)]
pub struct Anchor {
    pub row: RECT,
    pub window: RECT,
    pub dpi: u32,
    pub dark: bool,
}

enum Content {
    Image {
        width: i32,
        height: i32,
        pixels: Vec<u8>,
    },
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Frame {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Hidden,
    Open,
    Closing,
}

struct Card {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
    background: [f32; 3],
    border: [f32; 3],
    shadow: f32,
}

struct Surface {
    dc: usize,
    bitmap: usize,
    previous: usize,
    bits: usize,
    width: i32,
    height: i32,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc as HDC, self.previous as HGDIOBJ);
            DeleteObject(self.bitmap as HGDIOBJ);
            DeleteDC(self.dc as HDC);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Springs {
    x: Spring,
    y: Spring,
    w: Spring,
    h: Spring,
    opacity: Spring,
    reveal: Spring,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub opened: u64,
    pub switched: u64,
    pub loads: u64,
    pub frames: u64,
    pub render_us: u64,
    pub max_render_us: u64,
    pub last_load_ms: f32,
    pub last_settle_ms: f32,
    pub visible: bool,
}

struct State {
    hwnd: usize,
    generation: u64,
    path: Option<PathBuf>,
    failed: Option<PathBuf>,
    anchor: Option<Anchor>,
    content: Option<Content>,
    loaded_at: Option<Instant>,
    requested_at: Option<Instant>,
    card: Option<Card>,
    surface: Option<Surface>,
    clock: Option<FrameClock>,
    phase: Phase,
    springs: Springs,
    target: Frame,
    reveal_target: f32,
    scale: f32,
    still: bool,
    last_frame: Option<Instant>,
    settle_from: Option<Instant>,
    stats: Stats,
}

static STATE: Mutex<State> = Mutex::new(State {
    hwnd: 0,
    generation: 0,
    path: None,
    failed: None,
    anchor: None,
    content: None,
    loaded_at: None,
    requested_at: None,
    card: None,
    surface: None,
    clock: None,
    phase: Phase::Hidden,
    springs: Springs {
        x: Spring { x: 0.0, v: 0.0 },
        y: Spring { x: 0.0, v: 0.0 },
        w: Spring { x: 0.0, v: 0.0 },
        h: Spring { x: 0.0, v: 0.0 },
        opacity: Spring { x: 0.0, v: 0.0 },
        reveal: Spring { x: 0.0, v: 0.0 },
    },
    target: Frame {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    },
    reveal_target: 0.0,
    scale: 1.0,
    still: false,
    last_frame: None,
    settle_from: None,
    stats: Stats {
        opened: 0,
        switched: 0,
        loads: 0,
        frames: 0,
        render_us: 0,
        max_render_us: 0,
        last_load_ms: 0.0,
        last_settle_ms: 0.0,
        visible: false,
    },
});

pub fn stats() -> Stats {
    let state = STATE.lock().unwrap();
    Stats {
        visible: state.phase != Phase::Hidden,
        ..state.stats
    }
}

pub fn is_settled() -> bool {
    let state = STATE.lock().unwrap();
    state.settle_from.is_none() && state.phase != Phase::Closing
}

pub fn hover(owner: HWND, path: Option<PathBuf>, anchor: Anchor) {
    let mut state = STATE.lock().unwrap();
    if path.is_none() || path == state.failed {
        close(&mut state);
        return;
    }
    if state.path == path {
        state.anchor = Some(anchor);
        return;
    }
    let hwnd = ensure_window(&mut state, owner);
    state.generation = state.generation.wrapping_add(1);
    state.path = path;
    state.anchor = Some(anchor);
    state.content = None;
    if hwnd.is_null() {
        return;
    }
    let delay = if state.phase == Phase::Open {
        state.reveal_target = DIM;
        animate(&mut state);
        SWITCH_MS
    } else {
        DELAY_MS
    };
    unsafe {
        KillTimer(hwnd, SHOW_TIMER);
        SetTimer(hwnd, SHOW_TIMER, delay, None);
    }
}

pub fn hide() {
    let mut state = STATE.lock().unwrap();
    state.failed = None;
    close(&mut state);
}

fn close(state: &mut State) {
    state.generation = state.generation.wrapping_add(1);
    state.path = None;
    state.content = None;
    let hwnd = state.hwnd as HWND;
    if !hwnd.is_null() {
        unsafe { KillTimer(hwnd, SHOW_TIMER) };
    }
    if state.phase != Phase::Open {
        return;
    }
    state.phase = Phase::Closing;
    let current = current_frame(&state.springs);
    state.target = shrink(current, CLOSE_SCALE);
    state.settle_from = None;
    animate(state);
}

fn ensure_window(state: &mut State, owner: HWND) -> HWND {
    if state.hwnd != 0 {
        return state.hwnd as HWND;
    }
    let class = wide("GonavoPreview");
    let instance = unsafe { GetModuleHandleW(null()) };
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassW(&wc) };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            owner,
            null_mut(),
            instance,
            null(),
        )
    };
    if !hwnd.is_null() {
        state.clock = Some(FrameClock::new(hwnd, FRAME));
    }
    state.hwnd = hwnd as usize;
    hwnd
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_TIMER if w == SHOW_TIMER => {
            unsafe { KillTimer(hwnd, SHOW_TIMER) };
            start_loading(hwnd);
            0
        }
        READY => {
            let mut state = STATE.lock().unwrap();
            if state.generation == w as u64 {
                if l != 0 {
                    present(&mut state);
                } else {
                    state.failed = state.path.clone();
                    close(&mut state);
                }
            }
            0
        }
        FRAME => {
            let mut state = STATE.lock().unwrap();
            if let Some(clock) = state.clock.as_ref() {
                clock.ack();
            }
            step(&mut state);
            0
        }
        WM_NCHITTEST => HTTRANSPARENT,
        _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

fn animate(state: &mut State) {
    if state.last_frame.is_none() {
        state.last_frame = Some(Instant::now());
    }
    if let Some(clock) = state.clock.as_ref() {
        clock.start();
    }
}

fn current_frame(springs: &Springs) -> Frame {
    Frame {
        x: springs.x.x,
        y: springs.y.x,
        w: springs.w.x.max(1.0),
        h: springs.h.x.max(1.0),
    }
}

fn shrink(frame: Frame, factor: f32) -> Frame {
    let w = frame.w * factor;
    let h = frame.h * factor;
    Frame {
        x: frame.x + (frame.w - w) / 2.0,
        y: frame.y + (frame.h - h) / 2.0,
        w,
        h,
    }
}

fn present(state: &mut State) {
    let (Some(anchor), Some(content)) = (state.anchor, state.content.take()) else {
        return;
    };
    let title = state
        .path
        .as_deref()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let scale = scale_of(&anchor);
    let Some(card) = render_card(&anchor, &content, &title) else {
        return;
    };
    let target = target_frame(&anchor, card.width, card.height);
    state.scale = scale;
    state.still = reduced_motion();
    if let (Some(requested), Some(loaded)) = (state.requested_at, state.loaded_at) {
        state.stats.last_load_ms = loaded.duration_since(requested).as_secs_f32() * 1000.0;
    }
    if state.phase == Phase::Open {
        state.stats.switched += 1;
    } else {
        state.stats.opened += 1;
        let start = start_frame(&anchor, &target);
        state.springs = Springs {
            x: Spring::at(start.x),
            y: Spring::at(start.y),
            w: Spring::at(start.w),
            h: Spring::at(start.h),
            opacity: Spring::at(0.0),
            reveal: Spring::at(0.0),
        };
    }
    state.springs.reveal = Spring::at(0.0);
    state.card = Some(card);
    state.target = target;
    state.reveal_target = 100.0;
    state.phase = Phase::Open;
    state.settle_from = Some(Instant::now());
    state.last_frame = None;
    animate(state);
    step(state);
}

fn step(state: &mut State) {
    if state.phase == Phase::Hidden {
        if let Some(clock) = state.clock.as_ref() {
            clock.stop();
        }
        return;
    }
    let now = Instant::now();
    let dt = state
        .last_frame
        .map_or(0.0, |last| now.duration_since(last).as_secs_f32().min(0.05));
    state.last_frame = Some(now);
    let closing = state.phase == Phase::Closing;
    let shape = if closing { GLIDE } else { GROW };
    let still = state.still;
    let target = state.target;
    let springs = &mut state.springs;
    let mut moving = springs.x.toward(target.x, shape, dt, still);
    moving |= springs.y.toward(target.y, shape, dt, still);
    moving |= springs.w.toward(target.w, shape, dt, still);
    moving |= springs.h.toward(target.h, shape, dt, still);
    let opacity = if closing { 0.0 } else { 100.0 };
    moving |= springs
        .opacity
        .toward(opacity, if closing { GLIDE } else { ARRIVE }, dt, still);
    moving |= springs
        .reveal
        .toward(state.reveal_target, ARRIVE, dt, still);
    if closing && springs.opacity.x <= 0.5 {
        finish_close(state);
        return;
    }
    let began = Instant::now();
    render(state);
    let spent = began.elapsed().as_micros() as u64;
    state.stats.frames += 1;
    state.stats.render_us += spent;
    state.stats.max_render_us = state.stats.max_render_us.max(spent);
    if !moving {
        if let Some(clock) = state.clock.as_ref() {
            clock.stop();
        }
        state.last_frame = None;
        if let Some(from) = state.settle_from.take() {
            state.stats.last_settle_ms = from.elapsed().as_secs_f32() * 1000.0;
        }
    }
}

fn finish_close(state: &mut State) {
    if let Some(clock) = state.clock.as_ref() {
        clock.stop();
    }
    state.phase = Phase::Hidden;
    state.last_frame = None;
    state.settle_from = None;
    state.card = None;
    state.surface = None;
    state.springs = Springs::default();
    let hwnd = state.hwnd as HWND;
    if !hwnd.is_null() {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
}

fn scale_of(anchor: &Anchor) -> f32 {
    anchor.dpi.max(96) as f32 / 96.0
}

struct Loads<T> {
    active: usize,
    waiting: Option<T>,
}

struct Request {
    hwnd: usize,
    path: PathBuf,
    scale: f32,
    generation: u64,
}

static LOADS: Mutex<Loads<Request>> = Mutex::new(Loads {
    active: 0,
    waiting: None,
});

fn submit<T: Send + 'static>(loads: &'static Mutex<Loads<T>>, request: T, run: fn(T)) {
    let mut queue = loads.lock().unwrap();
    queue.waiting = Some(request);
    if queue.active == MAX_LOADS {
        return;
    }
    queue.active += 1;
    drop(queue);
    thread::spawn(move || {
        loop {
            let mut queue = loads.lock().unwrap();
            let Some(request) = queue.waiting.take() else {
                queue.active -= 1;
                return;
            };
            drop(queue);
            let _ = catch_unwind(AssertUnwindSafe(|| run(request)));
        }
    });
}

fn start_loading(hwnd: HWND) {
    let mut state = STATE.lock().unwrap();
    let (Some(path), Some(anchor)) = (state.path.clone(), state.anchor) else {
        return;
    };
    state.requested_at = Some(Instant::now());
    let request = Request {
        hwnd: hwnd as usize,
        path,
        scale: scale_of(&anchor),
        generation: state.generation,
    };
    drop(state);
    submit(&LOADS, request, run_load);
}

fn run_load(request: Request) {
    let mut state = STATE.lock().unwrap();
    if state.generation != request.generation {
        return;
    }
    state.stats.loads += 1;
    drop(state);
    let content = load(&request.path, request.scale);
    let mut state = STATE.lock().unwrap();
    if state.generation != request.generation {
        return;
    }
    let found = content.is_some();
    state.content = content;
    state.loaded_at = Some(Instant::now());
    drop(state);
    unsafe {
        PostMessageW(
            request.hwnd as HWND,
            READY,
            request.generation as WPARAM,
            LPARAM::from(found),
        )
    };
}

fn is_text(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            TEXT_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(ext))
        })
}

fn attributes(path: &Path) -> Option<u32> {
    let text = path.to_string_lossy().replace('/', "\\");
    let text = if text.as_bytes().get(1) == Some(&b':') {
        format!(r"\\?\{text}")
    } else {
        text
    };
    let mut data = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(wide(&text).as_ptr(), &mut data) };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    unsafe { FindClose(handle) };
    Some(data.dwFileAttributes)
}

fn needs_download(attributes: u32) -> bool {
    attributes & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN) != 0
}

fn load(path: &Path, scale: f32) -> Option<Content> {
    let remote = needs_download(attributes(path)?);
    let side = (IMAGE_SIDE * scale).round() as i32;
    let pdf = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
    let apartment = if pdf {
        COINIT_MULTITHREADED
    } else {
        COINIT_APARTMENTTHREADED
    };
    let initialized = unsafe { CoInitializeEx(None, apartment) }.is_ok();
    let image = if remote {
        thumbnail(path, side, SIIGBF_INCACHEONLY)
    } else if pdf {
        pdf_page(path, side)
            .ok()
            .or_else(|| thumbnail(path, side, SIIGBF::default()))
    } else if let Some(document) = page::read(path, is_text(path)) {
        page::render(&document, scale).or_else(|| thumbnail(path, side, SIIGBF::default()))
    } else {
        thumbnail(path, side, SIIGBF::default())
    };
    if initialized {
        unsafe { CoUninitialize() };
    }
    image.map(|(width, height, pixels)| Content::Image {
        width,
        height,
        pixels,
    })
}

fn native(path: &Path) -> HSTRING {
    HSTRING::from(path.to_string_lossy().replace('/', "\\").as_str())
}

fn pdf_page(path: &Path, side: i32) -> windows::core::Result<(i32, i32, Vec<u8>)> {
    let file = StorageFile::GetFileFromPathAsync(&native(path))?.join()?;
    let document = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let page = document.GetPage(0)?;
    let size = page.Size()?;
    let (width, height) = fit(size.Width, size.Height, side as f32);
    let options = PdfPageRenderOptions::new()?;
    options.SetDestinationWidth(width)?;
    options.SetDestinationHeight(height)?;
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .join()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let provider = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &BitmapTransform::new()?,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?;
    let pixels = provider.DetachPixelData()?.to_vec();
    let (width, height) = (decoder.PixelWidth()? as i32, decoder.PixelHeight()? as i32);
    if width <= 0 || height <= 0 || pixels.len() != (width * height * 4) as usize {
        return Err(windows::core::Error::empty());
    }
    Ok((width, height, pixels))
}

fn fit(width: f32, height: f32, side: f32) -> (u32, u32) {
    if width <= 0.0 || height <= 0.0 {
        return (side as u32, side as u32);
    }
    let ratio = (side / width).min(side / height);
    (
        (width * ratio).round().max(1.0) as u32,
        (height * ratio).round().max(1.0) as u32,
    )
}

fn thumbnail(path: &Path, side: i32, extra: SIIGBF) -> Option<(i32, i32, Vec<u8>)> {
    let wide_path = native(path);
    let factory: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(&wide_path, None) }.ok()?;
    let flags = SIIGBF(SIIGBF_RESIZETOFIT.0 | SIIGBF_THUMBNAILONLY.0 | extra.0);
    let bitmap = unsafe { factory.GetImage(ShellSize { cx: side, cy: side }, flags) }.ok()?;
    let handle = bitmap.0 as HBITMAP;
    let pixels = bitmap_pixels(handle);
    unsafe { DeleteObject(handle as HGDIOBJ) };
    pixels
}

fn bitmap_pixels(bitmap: HBITMAP) -> Option<(i32, i32, Vec<u8>)> {
    let mut info: BITMAP = unsafe { std::mem::zeroed() };
    let read = unsafe {
        GetObjectW(
            bitmap as HGDIOBJ,
            size_of::<BITMAP>() as i32,
            (&mut info as *mut BITMAP).cast(),
        )
    };
    if read == 0 || info.bmWidth <= 0 || info.bmHeight == 0 {
        return None;
    }
    let (width, height) = (info.bmWidth, info.bmHeight.abs());
    let mut header = dib_header(width, height);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let screen = unsafe { GetDC(null_mut()) };
    let lines = unsafe {
        GetDIBits(
            screen,
            bitmap,
            0,
            height as u32,
            pixels.as_mut_ptr().cast(),
            &mut header,
            DIB_RGB_COLORS,
        )
    };
    unsafe { ReleaseDC(null_mut(), screen) };
    if lines == 0 {
        return None;
    }
    premultiply(&mut pixels);
    Some((width, height, pixels))
}

fn premultiply(pixels: &mut [u8]) {
    let opaque = pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        if opaque {
            pixel[3] = 255;
        } else if pixel[0].max(pixel[1]).max(pixel[2]) > pixel[3] {
            let alpha = u16::from(pixel[3]);
            for channel in &mut pixel[..3] {
                *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
            }
        }
    }
}

fn dib_header(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { std::mem::zeroed() }
        },
        ..unsafe { std::mem::zeroed() }
    }
}

fn work_area(anchor: &Anchor) -> RECT {
    let mut monitor_info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let monitor = unsafe { MonitorFromRect(&anchor.window, MONITOR_DEFAULTTONEAREST) };
    if unsafe { GetMonitorInfoW(monitor, &mut monitor_info) } == 0 {
        return RECT {
            left: i32::MIN / 2,
            top: i32::MIN / 2,
            right: i32::MAX / 2,
            bottom: i32::MAX / 2,
        };
    }
    monitor_info.rcWork
}

fn card_size(anchor: &Anchor, content: &Content) -> (i32, i32) {
    let scale = scale_of(anchor);
    let px = |dip: f32| (dip * scale).round() as i32;
    match content {
        Content::Image { width, height, .. } => (
            (*width + 2 * px(PAD)).max(px(200.0)),
            *height + px(HEADER) + 2 * px(PAD),
        ),
    }
}

fn target_frame(anchor: &Anchor, width: i32, height: i32) -> Frame {
    place_beside(anchor, &work_area(anchor), width, height)
}

fn place_beside(anchor: &Anchor, work: &RECT, width: i32, height: i32) -> Frame {
    let gap = (GAP * scale_of(anchor)).round() as i32;
    let right = anchor.window.right + gap;
    let x = if right + width <= work.right {
        right
    } else {
        (anchor.window.left - gap - width).max(work.left)
    };
    let y = anchor.row.top.min(work.bottom - height).max(work.top);
    Frame {
        x: x as f32,
        y: y as f32,
        w: width as f32,
        h: height as f32,
    }
}

fn start_frame(anchor: &Anchor, target: &Frame) -> Frame {
    let row = (anchor.row.bottom - anchor.row.top).max(1) as f32;
    let w = (target.w * 0.42).max(row * 3.0).min(target.w);
    let edge = if target.x >= anchor.window.right as f32 {
        anchor.window.right as f32
    } else {
        anchor.window.left as f32
    };
    Frame {
        x: edge - w / 2.0,
        y: anchor.row.top as f32,
        w,
        h: row.min(target.h),
    }
}

struct Colors {
    background: u32,
    border: u32,
    muted: u32,
}

fn colors(dark: bool, contrast: bool) -> Colors {
    if contrast {
        let system = |index| unsafe { GetSysColor(index) };
        return Colors {
            background: system(COLOR_WINDOW),
            border: system(COLOR_WINDOWTEXT),
            muted: system(COLOR_GRAYTEXT),
        };
    }
    if dark {
        Colors {
            background: 0x002B_2B2B,
            border: 0x0050_5050,
            muted: 0x00A8_A8A8,
        }
    } else {
        Colors {
            background: 0x00FB_FBFB,
            border: 0x00D4_D4D4,
            muted: 0x0060_6060,
        }
    }
}

fn rgb(color: u32) -> [f32; 3] {
    [
        (color & 0xff) as f32,
        ((color >> 8) & 0xff) as f32,
        ((color >> 16) & 0xff) as f32,
    ]
}

fn render_card(anchor: &Anchor, content: &Content, title: &str) -> Option<Card> {
    let (width, height) = card_size(anchor, content);
    let header = dib_header(width, height);
    let mut bits: *mut c_void = null_mut();
    let contrast = system_high_contrast();
    let palette = colors(anchor.dark, contrast);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        ReleaseDC(null_mut(), screen);
        let dib = CreateDIBSection(dc, &header, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            DeleteDC(dc);
            return None;
        }
        let previous = SelectObject(dc, dib as HGDIOBJ);
        let client = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        draw(dc, &client, anchor, content, title);
        GdiFlush();
        std::ptr::copy_nonoverlapping(bits.cast::<u8>(), pixels.as_mut_ptr(), pixels.len());
        SelectObject(dc, previous);
        DeleteObject(dib as HGDIOBJ);
        DeleteDC(dc);
    }
    Some(Card {
        width,
        height,
        pixels,
        background: rgb(palette.background),
        border: rgb(palette.border),
        shadow: if contrast { 0.0 } else { SHADOW_ALPHA },
    })
}

fn draw(hdc: HDC, client: &RECT, anchor: &Anchor, content: &Content, title: &str) {
    let palette = colors(anchor.dark, system_high_contrast());
    let scale = scale_of(anchor);
    let px = |dip: f32| (dip * scale).round() as i32;
    unsafe {
        let background = CreateSolidBrush(palette.background);
        FillRect(hdc, client, background);
        DeleteObject(background as HGDIOBJ);
        SetBkMode(hdc, TRANSPARENT as i32);
    }
    let pad = px(PAD);
    let mut header = RECT {
        left: client.left + pad,
        top: client.top + pad / 2,
        right: client.right - pad,
        bottom: client.top + pad / 2 + px(HEADER),
    };
    let heading = font(px(13.0), FW_SEMIBOLD as i32, "Segoe UI");
    let mut label = wide_text(title);
    unsafe {
        let previous = SelectObject(hdc, heading as HGDIOBJ);
        SetTextColor(hdc, palette.muted);
        DrawTextW(
            hdc,
            label.as_mut_ptr(),
            label.len() as i32,
            &mut header,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(hdc, previous);
        DeleteObject(heading as HGDIOBJ);
    }
    let body = RECT {
        left: client.left + pad,
        top: header.bottom + pad / 2,
        right: client.right - pad,
        bottom: client.bottom - pad,
    };
    match content {
        Content::Image {
            width,
            height,
            pixels,
        } => draw_image(hdc, &body, *width, *height, pixels),
    }
}

fn draw_image(hdc: HDC, body: &RECT, width: i32, height: i32, pixels: &[u8]) {
    let header = dib_header(width, height);
    let mut bits: *mut c_void = null_mut();
    unsafe {
        let source = CreateCompatibleDC(hdc);
        let dib = CreateDIBSection(hdc, &header, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !dib.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len());
            let previous = SelectObject(source, dib as HGDIOBJ);
            let x = body.left + ((body.right - body.left) - width).max(0) / 2;
            let y = body.top + ((body.bottom - body.top) - height).max(0) / 2;
            AlphaBlend(
                hdc,
                x,
                y,
                width,
                height,
                source,
                0,
                0,
                width,
                height,
                BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                },
            );
            SelectObject(source, previous);
            DeleteObject(dib as HGDIOBJ);
        }
        DeleteDC(source);
    }
}

fn ensure_surface(slot: &mut Option<Surface>, width: i32, height: i32) -> Option<&Surface> {
    let fits = slot
        .as_ref()
        .is_some_and(|surface| surface.width >= width && surface.height >= height);
    if !fits {
        let (width, height) = match slot.as_ref() {
            Some(old) => (old.width.max(width), old.height.max(height)),
            None => (width, height),
        };
        *slot = None;
        let header = dib_header(width, height);
        let mut bits: *mut c_void = null_mut();
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(null_mut(), screen);
            let bitmap = CreateDIBSection(dc, &header, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap as HGDIOBJ);
            *slot = Some(Surface {
                dc: dc as usize,
                bitmap: bitmap as usize,
                previous: previous as usize,
                bits: bits as usize,
                width,
                height,
            });
        }
    }
    slot.as_ref()
}

fn render(state: &mut State) {
    let Some(card) = state.card.as_ref() else {
        return;
    };
    let frame = current_frame(&state.springs);
    let scale = state.scale;
    let margin = (SHADOW * scale).ceil();
    let origin_x = (frame.x - margin).floor();
    let origin_y = (frame.y - margin).floor();
    let width = (frame.x + frame.w + margin - origin_x).ceil() as i32;
    let height = (frame.y + frame.h + margin - origin_y).ceil() as i32;
    let Some(surface) = ensure_surface(&mut state.surface, width, height) else {
        return;
    };
    let stride = surface.width as usize * 4;
    let out = unsafe {
        std::slice::from_raw_parts_mut(surface.bits as *mut u8, stride * surface.height as usize)
    };
    let look = Look {
        left: frame.x - origin_x,
        top: frame.y - origin_y,
        w: frame.w,
        h: frame.h,
        scale,
        opacity: (state.springs.opacity.x / 100.0).clamp(0.0, 1.0),
        reveal: (state.springs.reveal.x / 100.0).clamp(0.0, 1.0),
    };
    compose(out, stride, width, height, &look, card);
    let hwnd = state.hwnd as HWND;
    let destination = POINT {
        x: origin_x as i32,
        y: origin_y as i32,
    };
    let size = SIZE {
        cx: width,
        cy: height,
    };
    let source = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        GdiFlush();
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &destination,
            &size,
            surface.dc as HDC,
            &source,
            0,
            &blend,
            ULW_ALPHA,
        );
        if IsWindowVisible(hwnd) == 0 {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

struct Look {
    left: f32,
    top: f32,
    w: f32,
    h: f32,
    scale: f32,
    opacity: f32,
    reveal: f32,
}

fn rounded_distance(x: f32, y: f32, left: f32, top: f32, w: f32, h: f32, radius: f32) -> f32 {
    let half_w = w / 2.0;
    let half_h = h / 2.0;
    let radius = radius.min(half_w).min(half_h).max(0.0);
    let qx = (x - (left + half_w)).abs() - (half_w - radius);
    let qy = (y - (top + half_h)).abs() - (half_h - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

fn compose(out: &mut [u8], stride: usize, width: i32, height: i32, look: &Look, card: &Card) {
    let radius = RADIUS * look.scale;
    let border = look.scale.max(1.0);
    let lift = 3.0 * look.scale;
    let falloff = (SHADOW * look.scale * 0.42).max(1.0);
    let reach = falloff * 6.0;
    let step = reach / SHADOW_STEPS as f32;
    let mut table = [0.0f32; SHADOW_STEPS + 1];
    for (index, value) in table.iter_mut().enumerate() {
        *value = card.shadow * (-(index as f32 * step) / falloff).exp();
    }
    let shadow_at = |distance: f32| {
        if distance <= 0.0 {
            card.shadow
        } else {
            let index = (distance / step) as usize;
            if index >= SHADOW_STEPS {
                0.0
            } else {
                table[index]
            }
        }
    };
    let card_x = look.left.round() as i32;
    let card_y = look.top.round() as i32;
    let background = card.background;
    let opacity = look.opacity;
    let reveal = look.reveal;
    let full = reveal >= 1.0 && opacity >= 1.0;
    let solid_inset = radius.max(border + 1.0);
    let solid_top = look.top + solid_inset;
    let solid_bottom = look.top + look.h - solid_inset;
    let inner_left = look.left + border + 1.0;
    let inner_right = look.left + look.w - border - 1.0;
    let back = [
        (background[2] * opacity).round() as u8,
        (background[1] * opacity).round() as u8,
        (background[0] * opacity).round() as u8,
        (opacity * 255.0).round() as u8,
    ];
    for y in 0..height {
        let row = &mut out[y as usize * stride..y as usize * stride + width as usize * 4];
        let pixels = row.as_chunks_mut::<4>().0;
        let cy = y as f32 + 0.5;
        let card_row = y - card_y;
        let (fast_from, fast_to) = if cy >= solid_top && cy <= solid_bottom {
            (
                ((inner_left - 0.5).ceil() as i32).max(0),
                ((inner_right - 0.5).floor() as i32).min(width - 1),
            )
        } else {
            (1, 0)
        };
        let card_line = (card_row >= 0 && card_row < card.height).then(|| {
            let start = card_row as usize * card.width as usize * 4;
            &card.pixels[start..start + card.width as usize * 4]
        });
        if fast_from <= fast_to {
            let span = &mut pixels[fast_from as usize..=fast_to as usize];
            let card_from = (card_x - fast_from).clamp(0, span.len() as i32) as usize;
            let card_to = (card_x + card.width - fast_from).clamp(0, span.len() as i32) as usize;
            let (left, rest) = span.split_at_mut(card_from);
            let (middle, right) = rest.split_at_mut(card_to.saturating_sub(card_from));
            left.fill(back);
            right.fill(back);
            match card_line {
                None => middle.fill(back),
                Some(line) => {
                    let skip = (fast_from + card_from as i32 - card_x) as usize;
                    let source = &line.as_chunks::<4>().0[skip..skip + middle.len()];
                    if full {
                        for (pixel, source) in middle.iter_mut().zip(source) {
                            *pixel = [source[0], source[1], source[2], 255];
                        }
                    } else {
                        let factor = reveal * opacity;
                        let base = [
                            background[2] * (1.0 - reveal) * opacity,
                            background[1] * (1.0 - reveal) * opacity,
                            background[0] * (1.0 - reveal) * opacity,
                        ];
                        for (pixel, source) in middle.iter_mut().zip(source) {
                            *pixel = [
                                (base[0] + f32::from(source[0]) * factor + 0.5) as u8,
                                (base[1] + f32::from(source[1]) * factor + 0.5) as u8,
                                (base[2] + f32::from(source[2]) * factor + 0.5) as u8,
                                back[3],
                            ];
                        }
                    }
                }
            }
        }
        let outside_rows = cy < look.top - 0.5 || cy > look.top + look.h + 0.5;
        for x in 0..width {
            if x >= fast_from && x <= fast_to {
                continue;
            }
            let pixel = &mut pixels[x as usize];
            let cx = x as f32 + 0.5;
            let outside = outside_rows || cx < look.left - 0.5 || cx > look.left + look.w + 0.5;
            let d = if outside {
                1.0
            } else {
                rounded_distance(cx, cy, look.left, look.top, look.w, look.h, radius)
            };
            let coverage = (0.5 - d).clamp(0.0, 1.0);
            let mut color = background;
            if coverage > 0.0 {
                let card_col = x - card_x;
                if let Some(line) = card_line
                    && card_col >= 0
                    && card_col < card.width
                {
                    let at = card_col as usize * 4;
                    for channel in 0..3 {
                        let sample = f32::from(line[at + 2 - channel]);
                        color[channel] =
                            background[channel] + (sample - background[channel]) * reveal;
                    }
                }
                let edge = (1.0 + d / border).clamp(0.0, 1.0);
                if edge > 0.0 {
                    for channel in 0..3 {
                        color[channel] += (card.border[channel] - color[channel]) * edge;
                    }
                }
            }
            let shadow = if coverage < 1.0 {
                let ds =
                    rounded_distance(cx, cy - lift, look.left, look.top, look.w, look.h, radius);
                if ds > reach {
                    0.0
                } else {
                    shadow_at(ds) * (1.0 - coverage)
                }
            } else {
                0.0
            };
            let alpha = (coverage + shadow) * opacity;
            let solid = coverage * opacity;
            *pixel = [
                (color[2] * solid + 0.5) as u8,
                (color[1] * solid + 0.5) as u8,
                (color[0] * solid + 0.5) as u8,
                (alpha * 255.0 + 0.5).min(255.0) as u8,
            ];
        }
    }
}

fn font(height: i32, weight: i32, face: &str) -> windows_sys::Win32::Graphics::Gdi::HFONT {
    let face = wide(face);
    let pitch = VARIABLE_PITCH | FF_SWISS;
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            u32::from(OUT_DEFAULT_PRECIS),
            u32::from(CLIP_DEFAULT_PRECIS),
            u32::from(CLEARTYPE_QUALITY),
            u32::from(pitch),
            face.as_ptr(),
        )
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_text(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Condvar;
    use std::time::Duration;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, PM_REMOVE, PeekMessageW,
    };

    #[test]
    fn slow_loads_are_bounded_and_only_the_latest_request_waits() {
        static QUEUE: Mutex<Loads<usize>> = Mutex::new(Loads {
            active: 0,
            waiting: None,
        });
        static GATE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
        static SEEN: Mutex<(usize, usize, Vec<usize>)> = Mutex::new((0, 0, Vec::new()));
        fn slow(id: usize) {
            {
                let mut seen = SEEN.lock().unwrap();
                seen.0 += 1;
                seen.1 = seen.1.max(seen.0);
                seen.2.push(id);
            }
            let mut open = GATE.0.lock().unwrap();
            while !*open {
                open = GATE.1.wait(open).unwrap();
            }
            SEEN.lock().unwrap().0 -= 1;
        }
        let wait = |done: &dyn Fn() -> bool| {
            let started = Instant::now();
            while !done() {
                assert!(started.elapsed() < Duration::from_secs(10));
                thread::sleep(Duration::from_millis(2));
            }
        };
        for id in 0..MAX_LOADS {
            submit(&QUEUE, id, slow);
            wait(&|| SEEN.lock().unwrap().0 == id + 1);
        }
        for id in MAX_LOADS..20 {
            submit(&QUEUE, id, slow);
        }
        *GATE.0.lock().unwrap() = true;
        GATE.1.notify_all();
        wait(&|| QUEUE.lock().unwrap().active == 0);
        let seen = SEEN.lock().unwrap();
        assert_eq!(seen.1, MAX_LOADS);
        assert_eq!(seen.2, [0, 1, 19]);
    }

    #[test]
    fn a_file_that_cannot_be_previewed_loads_once_per_visit() {
        let pump = |time: u64| {
            let started = Instant::now();
            let mut message = MSG::default();
            while started.elapsed() < Duration::from_millis(time) {
                while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
                    unsafe { DispatchMessageW(&message) };
                }
                thread::sleep(Duration::from_millis(5));
            }
        };
        let missing = std::env::temp_dir().join("gonavo-preview-missing.bin");
        let visit = || {
            for _ in 0..3 {
                hover(null_mut(), Some(missing.clone()), anchor());
                pump(u64::from(DELAY_MS) + 250);
            }
        };
        visit();
        assert_eq!(stats().loads, 1);
        hide();
        visit();
        assert_eq!(stats().loads, 2);
        hide();
    }

    #[test]
    fn online_only_files_are_detected_without_opening_them() {
        assert!(needs_download(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS));
        assert!(needs_download(FILE_ATTRIBUTE_RECALL_ON_OPEN | 0x20));
        assert!(!needs_download(0x20));
        let local = std::env::current_exe().unwrap();
        assert!(!needs_download(attributes(&local).unwrap()));
        assert_eq!(attributes(&local.with_extension("missing")), None);
    }

    #[test]
    fn premultiply_marks_opaque_thumbnails_and_fixes_straight_alpha() {
        let mut opaque = vec![10, 20, 30, 0, 40, 50, 60, 0];
        premultiply(&mut opaque);
        assert_eq!(opaque, [10, 20, 30, 255, 40, 50, 60, 255]);
        let mut straight = vec![200, 100, 50, 128, 10, 10, 10, 255];
        premultiply(&mut straight);
        assert_eq!(straight, [100, 50, 25, 128, 10, 10, 10, 255]);
    }

    #[test]
    fn text_like_files_are_recognised() {
        assert!(is_text(Path::new("notes.TXT")));
        assert!(is_text(Path::new("main.rs")));
        assert!(!is_text(Path::new("photo.jpg")));
    }

    fn anchor() -> Anchor {
        Anchor {
            row: RECT {
                left: 100,
                top: 300,
                right: 700,
                bottom: 340,
            },
            window: RECT {
                left: 100,
                top: 200,
                right: 700,
                bottom: 700,
            },
            dpi: 96,
            dark: true,
        }
    }

    fn work(right: i32) -> RECT {
        RECT {
            left: 0,
            top: 0,
            right,
            bottom: 1040,
        }
    }

    #[test]
    fn card_sits_beside_the_launcher_and_stays_on_screen() {
        let anchor = anchor();
        let right = place_beside(&anchor, &work(1920), 420, 300);
        assert_eq!((right.x, right.y), (708.0, 300.0));
        assert_eq!(place_beside(&anchor, &work(1000), 420, 300).x, 0.0);
        let centered = Anchor {
            window: RECT {
                left: 500,
                right: 900,
                ..anchor.window
            },
            ..anchor
        };
        assert_eq!(
            place_beside(&centered, &work(1000), 420, 300).x,
            500.0 - 8.0 - 420.0
        );
        let low = Anchor {
            row: RECT {
                top: 900,
                bottom: 940,
                ..anchor.row
            },
            ..anchor
        };
        assert_eq!(place_beside(&low, &work(1920), 420, 300).y, 740.0);
    }

    #[test]
    fn morph_starts_from_the_hovered_row_at_the_launcher_edge() {
        let anchor = anchor();
        let target = place_beside(&anchor, &work(1920), 420, 300);
        let start = start_frame(&anchor, &target);
        assert_eq!(start.y, 300.0);
        assert_eq!(start.h, 40.0);
        assert!(start.w < target.w);
        assert_eq!(start.x + start.w / 2.0, 700.0);
        let left_target = place_beside(&anchor, &work(1000), 420, 300);
        let left_start = start_frame(&anchor, &left_target);
        assert_eq!(left_start.x + left_start.w / 2.0, 100.0);
    }

    #[test]
    fn grow_spring_settles_quickly_with_a_small_overshoot() {
        let mut width = Spring::at(176.0);
        let mut elapsed = 0.0;
        let mut peak: f32 = 0.0;
        let dt = 1.0 / 60.0;
        while width.toward(420.0, GROW, dt, false) {
            elapsed += dt;
            peak = peak.max(width.x);
            assert!(elapsed < 1.0, "spring never settled");
        }
        assert!(elapsed < 0.6, "settled after {elapsed}s");
        assert!(peak > 420.0 && peak < 420.0 * 1.04, "peak {peak}");
        let mut still = Spring::at(0.0);
        assert!(!still.toward(100.0, GROW, dt, true));
        assert_eq!(still.x, 100.0);
    }

    fn card(width: i32, height: i32, value: u8) -> Card {
        Card {
            width,
            height,
            pixels: vec![value; (width * height * 4) as usize],
            background: [40.0, 40.0, 40.0],
            border: [80.0, 80.0, 80.0],
            shadow: SHADOW_ALPHA,
        }
    }

    fn compose_into(look: &Look, card: &Card, width: i32, height: i32) -> Vec<u8> {
        let mut out = vec![0u8; (width * height * 4) as usize];
        compose(&mut out, width as usize * 4, width, height, look, card);
        out
    }

    #[test]
    fn composed_frame_is_premultiplied_rounded_and_shadowed() {
        let card = card(100, 80, 200);
        let look = Look {
            left: 18.0,
            top: 18.0,
            w: 100.0,
            h: 80.0,
            scale: 1.0,
            opacity: 1.0,
            reveal: 1.0,
        };
        let (width, height) = (136, 116);
        let out = compose_into(&look, &card, width, height);
        let at = |x: i32, y: i32| {
            let i = ((y * width + x) * 4) as usize;
            [out[i], out[i + 1], out[i + 2], out[i + 3]]
        };
        assert_eq!(at(68, 58), [200, 200, 200, 255]);
        assert!(at(18, 18)[3] < 255);
        assert!(at(0, 0)[3] <= 2);
        assert!(at(68, 104)[3] > at(68, 10)[3]);
        assert!(
            out.as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3])
        );
        let hidden = compose_into(
            &Look {
                reveal: 0.0,
                ..look
            },
            &card,
            width,
            height,
        );
        let i = ((58 * width + 68) * 4) as usize;
        assert_eq!(&hidden[i..i + 4], [40, 40, 40, 255]);
        let half = compose_into(
            &Look {
                reveal: 0.5,
                opacity: 0.5,
                ..look
            },
            &card,
            width,
            height,
        );
        assert_eq!(&half[i..i + 4], [60, 60, 60, 128]);
        let faded = compose_into(
            &Look {
                opacity: 0.0,
                ..look
            },
            &card,
            width,
            height,
        );
        assert!(faded.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn rounded_distance_is_negative_inside_and_positive_outside() {
        assert!(rounded_distance(50.0, 40.0, 0.0, 0.0, 100.0, 80.0, 10.0) < -30.0);
        assert!(rounded_distance(0.5, 0.5, 0.0, 0.0, 100.0, 80.0, 10.0) > 0.0);
        assert!(rounded_distance(-5.0, 40.0, 0.0, 0.0, 100.0, 80.0, 10.0) > 4.9);
    }
}

use gonavo::preview::{self, Anchor};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources, GetProcessHandleCount,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetSystemMetrics, MSG,
    PM_REMOVE, PeekMessageW, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, TranslateMessage, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_POPUP,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn owner_proc(hwnd: HWND, message: u32, w: usize, l: isize) -> isize {
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

fn owner() -> HWND {
    let class = wide("GonavoPreviewBenchOwner");
    let instance = unsafe { GetModuleHandleW(null()) };
    let wc = WNDCLASSW {
        lpfnWndProc: Some(owner_proc),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassW(&wc) };
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    }
}

fn anchor(row: i32) -> Anchor {
    let (screen_w, screen_h) =
        unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let left = (screen_w / 2 - 420).max(0);
    let top = (screen_h / 5).max(0);
    Anchor {
        row: RECT {
            left,
            top: top + 120 + row * 44,
            right: left + 640,
            bottom: top + 160 + row * 44,
        },
        window: RECT {
            left,
            top,
            right: left + 640,
            bottom: top + 520,
        },
        dpi: 96,
        dark: true,
    }
}

fn pump_until(timeout: Duration, done: impl Fn() -> bool) -> Option<Duration> {
    let start = Instant::now();
    let mut message: MSG = unsafe { std::mem::zeroed() };
    while start.elapsed() < timeout {
        while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        if done() {
            return Some(start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}

fn shown() -> bool {
    preview::stats().visible && preview::is_settled()
}

fn hidden() -> bool {
    !preview::stats().visible
}

fn resources() -> (u32, u32, u32) {
    let process = unsafe { GetCurrentProcess() };
    let mut handles = 0;
    unsafe { GetProcessHandleCount(process, &mut handles) };
    unsafe {
        (
            GetGuiResources(process, GR_GDIOBJECTS),
            GetGuiResources(process, GR_USEROBJECTS),
            handles,
        )
    }
}

fn private_mib() -> f64 {
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "(Get-Process -Id {}).PrivateMemorySize64",
                std::process::id()
            ),
        ])
        .output();
    output
        .ok()
        .and_then(|out| {
            String::from_utf8_lossy(&out.stdout)
                .trim()
                .parse::<f64>()
                .ok()
        })
        .map_or(0.0, |bytes| bytes / (1024.0 * 1024.0))
}

fn samples() -> Vec<PathBuf> {
    std::env::var("GONAVO_PREVIEW_SAMPLES")
        .map(|list| list.split(';').map(PathBuf::from).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|path| Path::new(path).is_file())
        .collect()
}

#[test]
#[ignore]
fn preview_open_switch_close_and_leaks() {
    let files = samples();
    assert!(
        !files.is_empty(),
        "set GONAVO_PREVIEW_SAMPLES to ;-separated file paths"
    );
    let owner = owner();
    println!("file,open_ms,load_ms,settle_ms,frames,avg_render_us,max_render_us");
    for (index, file) in files.iter().enumerate() {
        let before = preview::stats();
        preview::hover(owner, Some(file.clone()), anchor(index as i32 % 6));
        let open = pump_until(Duration::from_secs(15), shown);
        let after = preview::stats();
        let frames = after.frames - before.frames;
        let render = after.render_us - before.render_us;
        println!(
            "{},{},{:.1},{:.1},{},{},{}",
            file.file_name().unwrap().to_string_lossy(),
            open.map_or("timeout".to_owned(), |d| format!(
                "{:.1}",
                d.as_secs_f64() * 1000.0
            )),
            after.last_load_ms,
            after.last_settle_ms,
            frames,
            render / frames.max(1),
            after.max_render_us
        );
        preview::hide();
        let closed = pump_until(Duration::from_secs(3), hidden);
        assert!(closed.is_some(), "preview did not close");
    }
    if files.len() >= 2 {
        preview::hover(owner, Some(files[0].clone()), anchor(0));
        pump_until(Duration::from_secs(15), shown).expect("first preview");
        let before = preview::stats();
        preview::hover(owner, Some(files[1].clone()), anchor(1));
        let switched = pump_until(Duration::from_secs(15), || {
            let stats = preview::stats();
            stats.switched > before.switched && preview::is_settled()
        });
        let after = preview::stats();
        println!(
            "switch_ms,{:.1},settle_ms,{:.1},still_visible,{}",
            switched.map_or(-1.0, |d| d.as_secs_f64() * 1000.0),
            after.last_settle_ms,
            after.visible
        );
        assert!(after.visible);
        preview::hide();
        pump_until(Duration::from_secs(3), hidden).expect("close after switch");
    }
    for warm in 0..5 {
        preview::hover(owner, Some(files[warm % files.len()].clone()), anchor(0));
        pump_until(Duration::from_secs(15), shown);
        preview::hide();
        pump_until(Duration::from_secs(3), hidden);
    }
    let (gdi0, user0, handles0) = resources();
    let private0 = private_mib();
    let cycles = 120;
    let started = Instant::now();
    for cycle in 0..cycles {
        preview::hover(
            owner,
            Some(files[cycle % files.len()].clone()),
            anchor(cycle as i32 % 6),
        );
        pump_until(Duration::from_secs(15), shown).expect("cycle open");
        preview::hide();
        pump_until(Duration::from_secs(3), hidden).expect("cycle close");
    }
    let elapsed = started.elapsed();
    let (gdi1, user1, handles1) = resources();
    let private1 = private_mib();
    println!(
        "cycles,{cycles},seconds,{:.1},gdi,{gdi0}->{gdi1},user,{user0}->{user1},handles,{handles0}->{handles1},private_mib,{private0:.1}->{private1:.1}",
        elapsed.as_secs_f64()
    );
    assert!(gdi1 <= gdi0 + 2, "GDI objects grew {gdi0} -> {gdi1}");
    assert!(user1 <= user0 + 2, "USER objects grew {user0} -> {user1}");
    assert!(
        handles1 <= handles0 + 16,
        "handles grew {handles0} -> {handles1}"
    );
    unsafe { DestroyWindow(owner) };
}

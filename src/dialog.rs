use crate::pipe::wide;
use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, IServiceProvider,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    IFolderView, IPersistFolder2, IShellBrowser, IShellView, IShellWindows, SHGetNameFromIDList,
    SID_STopLevelBrowser, SIGDN_FILESYSPATH, ShellWindows,
};
use windows::core::Interface;
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Controls::EM_SETSEL;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, EnumChildWindows, GA_ROOT, GW_HWNDNEXT, GetAncestor, GetClassNameW, GetDlgCtrlID,
    GetForegroundWindow, GetParent, GetTopWindow, GetWindow, GetWindowThreadProcessId, IsWindow,
    IsWindowVisible, PostMessageW, SMTO_ABORTIFHUNG, SMTO_NORMAL, SendMessageTimeoutW,
    SetForegroundWindow, WM_COMMAND, WM_GETTEXT, WM_GETTEXTLENGTH, WM_SETTEXT,
};
use windows_sys::core::BOOL;

const MSG_TIMEOUT_MS: u32 = 400;
const NAV_WAIT_MS: u64 = 600;
const NAV_POLL_MS: u64 = 20;
const NAV_SETTLE_MS: u64 = 35;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DialogKind {
    Open,
    Save,
    Folder,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileDialog {
    pub hwnd: isize,
    pub kind: DialogKind,
    pub edit: isize,
    pub ok_btn: isize,
    pub addr_bar: isize,
    pub title: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ApplyAction {
    SelectFile(PathBuf),
    NavigateDir(PathBuf),
    SelectFolder(PathBuf),
}

struct ComGuard(bool);

impl ComGuard {
    fn init() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

struct ProbeState {
    root: HWND,
    has_shell_view: bool,
    ok_btn: HWND,
    addr_bar: HWND,
    open_edit: HWND,
    save_edit: HWND,
    folder_edit: HWND,
}

fn hwnd_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

fn get_window_text_timeout(hwnd: HWND) -> Option<String> {
    if hwnd.is_null() {
        return None;
    }
    let mut len_result: usize = 0;
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTEXTLENGTH,
            0,
            0,
            SMTO_ABORTIFHUNG | SMTO_NORMAL,
            MSG_TIMEOUT_MS,
            &mut len_result,
        )
    };
    if ok == 0 {
        return None;
    }
    let cap = len_result.min(4096) + 1;
    let mut buf = vec![0u16; cap];
    let mut copied: usize = 0;
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTEXT,
            cap as WPARAM,
            buf.as_mut_ptr() as LPARAM,
            SMTO_ABORTIFHUNG | SMTO_NORMAL,
            MSG_TIMEOUT_MS,
            &mut copied,
        )
    };
    if ok == 0 {
        return None;
    }
    let used = copied.min(buf.len().saturating_sub(1));
    Some(String::from_utf16_lossy(&buf[..used]))
}

fn set_window_text_timeout(hwnd: HWND, text: &str) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let units = wide(text);
    let mut result: usize = 0;
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_SETTEXT,
            0,
            units.as_ptr() as LPARAM,
            SMTO_ABORTIFHUNG | SMTO_NORMAL,
            MSG_TIMEOUT_MS,
            &mut result,
        ) != 0
    }
}

fn set_edit_selection_timeout(hwnd: HWND, start: usize, end: isize) {
    if hwnd.is_null() {
        return;
    }
    let mut result: usize = 0;
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            EM_SETSEL,
            start as WPARAM,
            end as LPARAM,
            SMTO_ABORTIFHUNG | SMTO_NORMAL,
            MSG_TIMEOUT_MS,
            &mut result,
        );
    }
}

fn hwnd_is_elevated(hwnd: HWND) -> Option<bool> {
    if hwnd.is_null() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    let mut token = null_mut();
    if unsafe { OpenProcessToken(process.as_raw_handle(), TOKEN_QUERY, &mut token) } == 0
        || token.is_null()
    {
        return None;
    }
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut elevated = 0u32;
    let mut size = size_of::<u32>() as u32;
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            (&mut elevated as *mut u32).cast(),
            size,
            &mut size,
        )
    };
    (ok != 0).then_some(elevated != 0)
}

fn can_control_window(hwnd: HWND) -> bool {
    let self_elevated = crate::pipe::process_elevated().unwrap_or(false);
    if self_elevated {
        return true;
    }
    hwnd_is_elevated(hwnd) != Some(true)
}

unsafe extern "system" fn probe_child(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let state = unsafe { &mut *(lparam as *mut ProbeState) };
    let class = hwnd_class(hwnd);
    if class == "DUIViewWndClassName" || class == "SHELLDLL_DefView" {
        state.has_shell_view = true;
        return 1;
    }
    let id = unsafe { GetDlgCtrlID(hwnd) };
    let parent = unsafe { GetParent(hwnd) };
    if class == "Button" && id == 1 && parent == state.root && state.ok_btn.is_null() {
        state.ok_btn = hwnd;
        return 1;
    }
    if class == "ToolbarWindow32"
        && id == 1001
        && state.addr_bar.is_null()
        && !parent.is_null()
        && hwnd_class(parent) == "Breadcrumb Parent"
    {
        state.addr_bar = hwnd;
        return 1;
    }
    if class == "Edit" && unsafe { IsWindowVisible(hwnd) } != 0 {
        if id == 1148 && state.open_edit.is_null() {
            state.open_edit = hwnd;
        } else if id == 1001
            && state.save_edit.is_null()
            && !parent.is_null()
            && hwnd_class(parent) == "ComboBox"
        {
            state.save_edit = hwnd;
        } else if id == 1152 && state.folder_edit.is_null() && parent == state.root {
            state.folder_edit = hwnd;
        }
    }
    1
}

fn button_looks_like_save(text: &str) -> bool {
    let trimmed = text.trim();
    let without_paren = match trimmed.find("(&") {
        Some(idx) if trimmed[idx..].ends_with(')') => &trimmed[..idx],
        _ => trimmed,
    };
    let clean: String = without_paren
        .chars()
        .filter(|&ch| ch != '&')
        .collect::<String>()
        .trim()
        .to_lowercase();
    matches!(
        clean.as_str(),
        "save" | "lưu" | "保存" | "сохранить" | "저장" | "guardar" | "enregistrer" | "speichern"
    )
}

pub fn detect_foreground() -> Option<FileDialog> {
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_null() {
        return None;
    }
    let root = unsafe { GetAncestor(fg, GA_ROOT) };
    let root = if root.is_null() { fg } else { root };
    detect_window(root as isize)
}

pub fn detect_window(root_handle: isize) -> Option<FileDialog> {
    let root = root_handle as HWND;
    if root.is_null() || unsafe { IsWindowVisible(root) } == 0 {
        return None;
    }
    if hwnd_class(root) != "#32770" {
        return None;
    }
    if !can_control_window(root) {
        return None;
    }
    let mut state = ProbeState {
        root,
        has_shell_view: false,
        ok_btn: null_mut(),
        addr_bar: null_mut(),
        open_edit: null_mut(),
        save_edit: null_mut(),
        folder_edit: null_mut(),
    };
    unsafe {
        EnumChildWindows(
            root,
            Some(probe_child),
            (&mut state as *mut ProbeState) as LPARAM,
        );
    }
    if !state.has_shell_view || state.ok_btn.is_null() {
        return None;
    }
    let (kind, edit) = if !state.open_edit.is_null() {
        let ok_text = get_window_text_timeout(state.ok_btn).unwrap_or_default();
        let kind = if button_looks_like_save(&ok_text) {
            DialogKind::Save
        } else {
            DialogKind::Open
        };
        (kind, state.open_edit)
    } else if !state.save_edit.is_null() {
        (DialogKind::Save, state.save_edit)
    } else if !state.folder_edit.is_null() {
        (DialogKind::Folder, state.folder_edit)
    } else {
        return None;
    };
    let title = get_window_text_timeout(root).unwrap_or_default();
    Some(FileDialog {
        hwnd: root as isize,
        kind,
        edit: edit as isize,
        ok_btn: state.ok_btn as isize,
        addr_bar: state.addr_bar as isize,
        title,
    })
}

pub fn is_alive(dialog: &FileDialog) -> bool {
    let hwnd = dialog.hwnd as HWND;
    let edit = dialog.edit as HWND;
    !hwnd.is_null()
        && !edit.is_null()
        && unsafe { IsWindow(hwnd) != 0 && IsWindowVisible(hwnd) != 0 && IsWindow(edit) != 0 }
}

pub fn focus_dialog(dialog: &FileDialog) {
    if is_alive(dialog) {
        unsafe { SetForegroundWindow(dialog.hwnd as HWND) };
    }
}

pub fn extract_address_path(raw: &str) -> Option<PathBuf> {
    let (_, rest) = raw.split_once(':')?;
    let trimmed = rest.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let is_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let is_unc = trimmed.starts_with(r"\\");
    (is_drive || is_unc).then(|| PathBuf::from(trimmed))
}

pub fn current_dir(dialog: &FileDialog) -> Option<PathBuf> {
    if dialog.addr_bar == 0 {
        return None;
    }
    let raw = get_window_text_timeout(dialog.addr_bar as HWND)?;
    extract_address_path(&raw)
}

fn normalize_dir_key(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let trimmed = if stripped.len() > 3 {
        stripped.trim_end_matches(['\\', '/'])
    } else {
        stripped
    };
    trimmed.replace('/', "\\").to_lowercase()
}

pub fn same_dir(a: &Path, b: &Path) -> bool {
    normalize_dir_key(a) == normalize_dir_key(b)
}

pub fn should_restore_filename(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && !trimmed.contains('\\') && !trimmed.contains('/')
}

pub fn filename_stem_utf16_len(name: &str) -> usize {
    let stem = match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    };
    stem.encode_utf16().count()
}

pub fn resolve_action(
    kind: DialogKind,
    path: &Path,
    is_dir: bool,
    folder_only: bool,
) -> Option<ApplyAction> {
    match kind {
        DialogKind::Folder => {
            let dir = if is_dir {
                path.to_path_buf()
            } else {
                path.parent()?.to_path_buf()
            };
            Some(ApplyAction::SelectFolder(dir))
        }
        DialogKind::Open => {
            if !is_dir && !folder_only {
                Some(ApplyAction::SelectFile(path.to_path_buf()))
            } else {
                let dir = if is_dir {
                    path.to_path_buf()
                } else {
                    path.parent()?.to_path_buf()
                };
                Some(ApplyAction::NavigateDir(dir))
            }
        }
        DialogKind::Save => {
            let dir = if is_dir {
                path.to_path_buf()
            } else {
                path.parent()?.to_path_buf()
            };
            Some(ApplyAction::NavigateDir(dir))
        }
    }
}

fn format_dialog_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    let stripped = text.strip_prefix(r"\\?\").unwrap_or(&text);
    if stripped.len() > 3 {
        stripped.trim_end_matches('\\').to_owned()
    } else {
        stripped.to_owned()
    }
}

pub fn apply(dialog: &FileDialog, path: &Path, is_dir: bool, folder_only: bool) -> bool {
    if !is_alive(dialog) {
        return false;
    }
    let Some(action) = resolve_action(dialog.kind, path, is_dir, folder_only) else {
        return false;
    };
    let dlg_hwnd = dialog.hwnd as HWND;
    let edit_hwnd = dialog.edit as HWND;
    let ok_hwnd = dialog.ok_btn as HWND;
    unsafe { SetForegroundWindow(dlg_hwnd) };
    match action {
        ApplyAction::SelectFile(target) => {
            let formatted = format_dialog_path(&target);
            if !set_window_text_timeout(edit_hwnd, &formatted) {
                return false;
            }
            unsafe { PostMessageW(dlg_hwnd, WM_COMMAND, 1, ok_hwnd as LPARAM) != 0 }
        }
        ApplyAction::SelectFolder(target) => {
            let formatted = format_dialog_path(&target);
            if !set_window_text_timeout(edit_hwnd, &formatted) {
                return false;
            }
            unsafe { PostMessageW(ok_hwnd, BM_CLICK, 0, 0) != 0 }
        }
        ApplyAction::NavigateDir(dir) => {
            if current_dir(dialog).is_some_and(|cur| same_dir(&cur, &dir)) {
                return true;
            }
            let old_text = get_window_text_timeout(edit_hwnd).unwrap_or_default();
            let before_addr = if dialog.addr_bar != 0 {
                get_window_text_timeout(dialog.addr_bar as HWND)
            } else {
                None
            };
            let formatted = format_dialog_path(&dir);
            if !set_window_text_timeout(edit_hwnd, &formatted) {
                return false;
            }
            if unsafe { PostMessageW(dlg_hwnd, WM_COMMAND, 1, ok_hwnd as LPARAM) } == 0 {
                return false;
            }
            let deadline = Instant::now() + Duration::from_millis(NAV_WAIT_MS);
            while Instant::now() < deadline {
                thread::sleep(Duration::from_millis(NAV_POLL_MS));
                if !is_alive(dialog) {
                    return true;
                }
                let addr_changed = dialog.addr_bar != 0
                    && get_window_text_timeout(dialog.addr_bar as HWND) != before_addr;
                let cur_edit = get_window_text_timeout(edit_hwnd).unwrap_or_default();
                let edit_changed = !cur_edit.eq_ignore_ascii_case(&formatted);
                if addr_changed || edit_changed {
                    if !edit_changed {
                        thread::sleep(Duration::from_millis(NAV_SETTLE_MS));
                    }
                    break;
                }
            }
            if !is_alive(dialog) {
                return true;
            }
            if should_restore_filename(&old_text) {
                if set_window_text_timeout(edit_hwnd, &old_text) {
                    let stem_len = filename_stem_utf16_len(&old_text);
                    set_edit_selection_timeout(edit_hwnd, 0, stem_len as isize);
                }
            } else if get_window_text_timeout(edit_hwnd)
                .is_some_and(|cur| cur.eq_ignore_ascii_case(&formatted))
            {
                let _ = set_window_text_timeout(edit_hwnd, "");
            }
            true
        }
    }
}

fn z_order_map() -> HashMap<isize, usize> {
    let mut order = HashMap::new();
    let mut cur = unsafe { GetTopWindow(null_mut()) };
    let mut rank = 0usize;
    while !cur.is_null() {
        order.insert(cur as isize, rank);
        rank += 1;
        cur = unsafe { GetWindow(cur, GW_HWNDNEXT) };
    }
    order
}

pub fn open_explorer_folders() -> Vec<PathBuf> {
    let _com = ComGuard::init();
    let Ok(shell_windows): windows::core::Result<IShellWindows> =
        (unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) })
    else {
        return Vec::new();
    };
    let Ok(count) = (unsafe { shell_windows.Count() }) else {
        return Vec::new();
    };
    if count <= 0 {
        return Vec::new();
    }
    let z_map = z_order_map();
    let mut entries: Vec<(usize, bool, usize, PathBuf)> = Vec::new();
    for index in 0..count {
        let Ok(disp) = (unsafe { shell_windows.Item(&VARIANT::from(index)) }) else {
            continue;
        };
        let Ok(provider): windows::core::Result<IServiceProvider> = disp.cast() else {
            continue;
        };
        let Ok(browser): windows::core::Result<IShellBrowser> =
            (unsafe { provider.QueryService(&SID_STopLevelBrowser) })
        else {
            continue;
        };
        let Ok(tab_hwnd) = (unsafe { browser.GetWindow() }) else {
            continue;
        };
        let tab_raw = tab_hwnd.0 as HWND;
        let root_raw = unsafe { GetAncestor(tab_raw, GA_ROOT) };
        let root_raw = if root_raw.is_null() {
            tab_raw
        } else {
            root_raw
        };
        if hwnd_class(root_raw) != "CabinetWClass" {
            continue;
        }
        let Ok(view): windows::core::Result<IShellView> =
            (unsafe { browser.QueryActiveShellView() })
        else {
            continue;
        };
        let Ok(folder_view): windows::core::Result<IFolderView> = view.cast() else {
            continue;
        };
        let Ok(persist): windows::core::Result<IPersistFolder2> =
            (unsafe { folder_view.GetFolder() })
        else {
            continue;
        };
        let Ok(pidl) = (unsafe { persist.GetCurFolder() }) else {
            continue;
        };
        if pidl.is_null() {
            continue;
        }
        let name = unsafe { SHGetNameFromIDList(pidl, SIGDN_FILESYSPATH) };
        unsafe { CoTaskMemFree(Some(pidl.cast())) };
        let Ok(pwstr) = name else {
            continue;
        };
        let text = unsafe { pwstr.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
        let Some(text) = text else {
            continue;
        };
        let path = PathBuf::from(text);
        if !path.is_dir() {
            continue;
        }
        let z_rank = z_map
            .get(&(root_raw as isize))
            .copied()
            .unwrap_or(usize::MAX);
        let tab_hidden = unsafe { IsWindowVisible(tab_raw) } == 0;
        entries.push((z_rank, tab_hidden, index as usize, path));
    }
    entries.sort_by_key(|(z, hidden, idx, _)| (*z, *hidden, *idx));
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(entries.len());
    for (_, _, _, path) in entries {
        if seen.insert(normalize_dir_key(&path)) {
            out.push(path);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_address_bar_paths_across_locales() {
        assert_eq!(
            extract_address_path(r"Address: C:\Windows"),
            Some(PathBuf::from(r"C:\Windows"))
        );
        assert_eq!(
            extract_address_path(r"Địa chỉ: D:\Tài liệu\Báo cáo 2026"),
            Some(PathBuf::from(r"D:\Tài liệu\Báo cáo 2026"))
        );
        assert_eq!(
            extract_address_path(r"地址: \\server\share\docs"),
            Some(PathBuf::from(r"\\server\share\docs"))
        );
        assert_eq!(extract_address_path("Address: Quick access"), None);
        assert_eq!(extract_address_path("This PC"), None);
    }

    #[test]
    fn compares_directories_case_insensitively_ignoring_trailing_slash() {
        assert!(same_dir(
            Path::new(r"D:\Projects\gonavo\"),
            Path::new(r"d:\projects\gonavo")
        ));
        assert!(same_dir(Path::new(r"C:\"), Path::new(r"c:\")));
        assert!(same_dir(
            Path::new(r"\\?\D:\Projects\gonavo"),
            Path::new(r"D:\Projects\gonavo\")
        ));
        assert!(!same_dir(
            Path::new(r"D:\Projects\gonavo"),
            Path::new(r"D:\Projects\other")
        ));
    }

    #[test]
    fn resolves_dialog_actions_safely() {
        let file = Path::new(r"D:\Docs\report.pdf");
        let dir = Path::new(r"D:\Docs");
        assert_eq!(
            resolve_action(DialogKind::Open, file, false, false),
            Some(ApplyAction::SelectFile(file.to_path_buf()))
        );
        assert_eq!(
            resolve_action(DialogKind::Open, file, false, true),
            Some(ApplyAction::NavigateDir(dir.to_path_buf()))
        );
        assert_eq!(
            resolve_action(DialogKind::Open, dir, true, false),
            Some(ApplyAction::NavigateDir(dir.to_path_buf()))
        );
        assert_eq!(
            resolve_action(DialogKind::Save, file, false, false),
            Some(ApplyAction::NavigateDir(dir.to_path_buf()))
        );
        assert_eq!(
            resolve_action(DialogKind::Save, dir, true, false),
            Some(ApplyAction::NavigateDir(dir.to_path_buf()))
        );
        assert_eq!(
            resolve_action(DialogKind::Folder, dir, true, false),
            Some(ApplyAction::SelectFolder(dir.to_path_buf()))
        );
        assert_eq!(
            resolve_action(DialogKind::Folder, file, false, false),
            Some(ApplyAction::SelectFolder(dir.to_path_buf()))
        );
    }

    #[test]
    fn restores_only_plain_filenames_and_measures_utf16_stems() {
        assert!(should_restore_filename("report_final.docx"));
        assert!(should_restore_filename("Báo cáo cuối kỳ.pdf"));
        assert!(!should_restore_filename(""));
        assert!(!should_restore_filename("   "));
        assert!(!should_restore_filename(r"D:\Projects\gonavo"));
        assert!(!should_restore_filename("a/b.txt"));
        assert_eq!(filename_stem_utf16_len("report.docx"), 6);
        assert_eq!(filename_stem_utf16_len("Báo cáo.docx"), 7);
        assert_eq!(filename_stem_utf16_len(".gitignore"), 10);
        assert_eq!(filename_stem_utf16_len("README"), 6);
    }

    #[test]
    fn recognizes_localized_save_button_captions() {
        assert!(button_looks_like_save("&Save"));
        assert!(button_looks_like_save("&Lưu"));
        assert!(button_looks_like_save("保存(&S)"));
        assert!(!button_looks_like_save("&Open"));
        assert!(!button_looks_like_save("&Mở"));
    }

    fn base64_utf16le(script: &str) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0];
            let b1 = *chunk.get(1).unwrap_or(&0);
            let b2 = *chunk.get(2).unwrap_or(&0);
            out.push(TABLE[(b0 >> 2) as usize] as char);
            out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
            if chunk.len() > 1 {
                out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(TABLE[(b2 & 0x3f) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out
    }

    fn find_dialog_for_pid(target_pid: u32, expected: DialogKind) -> Option<FileDialog> {
        use windows_sys::Win32::UI::WindowsAndMessaging::EnumWindows;
        struct Search {
            pid: u32,
            expected: DialogKind,
            found: Option<FileDialog>,
        }
        unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let state = unsafe { &mut *(lparam as *mut Search) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid == state.pid
                && let Some(dlg) = detect_window(hwnd as isize)
                && dlg.kind == state.expected
                && current_dir(&dlg).is_some()
            {
                state.found = Some(dlg);
                return 0;
            }
            1
        }
        let mut search = Search {
            pid: target_pid,
            expected,
            found: None,
        };
        unsafe {
            EnumWindows(Some(cb), (&mut search as *mut Search) as LPARAM);
        }
        search.found
    }

    fn wait_for_dialog(target_pid: u32, expected: DialogKind) -> FileDialog {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if let Some(dlg) = find_dialog_for_pid(target_pid, expected) {
                thread::sleep(Duration::from_millis(250));
                return dlg;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("timed out waiting for {expected:?} dialog of pid {target_pid}");
    }

    struct ChildGuard(std::process::Child);

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    #[ignore]
    fn live_windows_dialogs_and_explorer_folders_end_to_end() {
        use std::process::Command;
        use windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE;

        let stamp = std::process::id();
        let tmp = std::env::temp_dir();

        let open_out = tmp.join(format!("gonavo-qs-open-{stamp}.txt"));
        let _ = std::fs::remove_file(&open_out);
        let open_script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; $f.TopMost = $true; $f.ShowInTaskbar = $false; $f.WindowState = 'Minimized'; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.InitialDirectory = 'C:\\Windows'; $r = $d.ShowDialog($f); [IO.File]::WriteAllText('{}', ($r.ToString() + '|' + $d.FileName), [Text.Encoding]::UTF8); $f.Dispose()",
            open_out.display()
        );
        let mut child = ChildGuard(
            Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-STA",
                    "-EncodedCommand",
                    &base64_utf16le(&open_script),
                ])
                .spawn()
                .unwrap(),
        );
        let open_pid = child.0.id();
        let dlg = wait_for_dialog(open_pid, DialogKind::Open);
        assert!(apply(&dlg, Path::new(r"D:\Projects\gonavo"), true, false));
        let moved = current_dir(&dlg);
        assert!(
            moved
                .as_deref()
                .is_some_and(|p| same_dir(p, Path::new(r"D:\Projects\gonavo"))),
            "open dialog dir was {moved:?}"
        );
        assert!(is_alive(&dlg));
        assert!(apply(
            &dlg,
            Path::new(r"D:\Projects\gonavo\Cargo.toml"),
            false,
            false
        ));
        let _ = child.0.wait();
        drop(child);
        let open_res = std::fs::read_to_string(&open_out).unwrap_or_default();
        let _ = std::fs::remove_file(&open_out);
        assert_eq!(
            open_res.trim_start_matches('\u{feff}').trim(),
            r"OK|D:\Projects\gonavo\Cargo.toml"
        );

        let save_out = tmp.join(format!("gonavo-qs-save-{stamp}.txt"));
        let _ = std::fs::remove_file(&save_out);
        let save_script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; $f.TopMost = $true; $f.ShowInTaskbar = $false; $f.WindowState = 'Minimized'; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.InitialDirectory = 'C:\\Windows'; $d.FileName = 'Báo cáo cuối kỳ.docx'; $r = $d.ShowDialog($f); [IO.File]::WriteAllText('{}', ($r.ToString() + '|' + $d.FileName), [Text.Encoding]::UTF8); $f.Dispose()",
            save_out.display()
        );
        let mut child = ChildGuard(
            Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-STA",
                    "-EncodedCommand",
                    &base64_utf16le(&save_script),
                ])
                .spawn()
                .unwrap(),
        );
        let save_pid = child.0.id();
        let dlg = wait_for_dialog(save_pid, DialogKind::Save);
        eprintln!(
            "SAVE_BEFORE dir={:?} edit={:?}",
            current_dir(&dlg),
            get_window_text_timeout(dlg.edit as HWND)
        );
        assert!(apply(
            &dlg,
            Path::new(r"D:\Projects\gonavo\Cargo.toml"),
            false,
            false
        ));
        eprintln!(
            "SAVE_AFTER alive={} dir={:?} edit={:?}",
            is_alive(&dlg),
            current_dir(&dlg),
            get_window_text_timeout(dlg.edit as HWND)
        );
        assert!(is_alive(&dlg), "save dialog must not close on file pick");
        let moved = current_dir(&dlg);
        assert!(
            moved
                .as_deref()
                .is_some_and(|p| same_dir(p, Path::new(r"D:\Projects\gonavo"))),
            "save dialog dir was {moved:?}"
        );
        let kept = get_window_text_timeout(dlg.edit as HWND);
        assert_eq!(kept.as_deref(), Some("Báo cáo cuối kỳ.docx"));
        assert!(apply(&dlg, Path::new(r"D:\Projects\gonavo"), true, false));
        let kept_same = get_window_text_timeout(dlg.edit as HWND);
        assert_eq!(kept_same.as_deref(), Some("Báo cáo cuối kỳ.docx"));
        unsafe { PostMessageW(dlg.hwnd as HWND, WM_CLOSE, 0, 0) };
        let _ = child.0.wait();
        drop(child);
        let _ = std::fs::remove_file(&save_out);

        let folder_out = tmp.join(format!("gonavo-qs-folder-{stamp}.txt"));
        let _ = std::fs::remove_file(&folder_out);
        let folder_script = format!(
            "$c = @'\nusing System;\nusing System.Runtime.InteropServices;\npublic class QsFolder {{\n  [ComImport, Guid(\"DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7\")] class FileOpenDialog {{}}\n  [ComImport, Guid(\"43826D1E-E718-42EE-BC55-A1E261C37BFE\"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]\n  interface IShellItem {{ void BindToHandler(); void GetParent(); void GetDisplayName(uint sigdn, [MarshalAs(UnmanagedType.LPWStr)] out string name); }}\n  [ComImport, Guid(\"42f85136-db7e-439c-85f1-e4075d135fc8\"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]\n  interface IFileDialog {{\n    [PreserveSig] int Show(IntPtr p);\n    void SetFileTypes(); void SetFileTypeIndex(); void GetFileTypeIndex(); void Advise(); void Unadvise();\n    void SetOptions(uint fos); void GetOptions(out uint pfos);\n    void SetDefaultFolder(); void SetFolder(); void GetFolder(); void GetCurrentSelection(); void SetFileName(); void GetFileName(); void SetTitle();\n    void SetOkButtonLabel(); void SetFileNameLabel(); void GetResult(out IShellItem item);\n  }}\n  public static string Pick() {{\n    var d = (IFileDialog)new FileOpenDialog();\n    uint o; d.GetOptions(out o); d.SetOptions(o | 0x20);\n    if (d.Show(IntPtr.Zero) != 0) return \"Cancel|\";\n    IShellItem it; d.GetResult(out it);\n    string path; it.GetDisplayName(0x80058000, out path);\n    return \"OK|\" + path;\n  }}\n}}\n'@; Add-Type -TypeDefinition $c; $res = [QsFolder]::Pick(); [IO.File]::WriteAllText('{}', $res, [Text.Encoding]::UTF8)",
            folder_out.display()
        );
        let mut child = ChildGuard(
            Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-STA",
                    "-EncodedCommand",
                    &base64_utf16le(&folder_script),
                ])
                .spawn()
                .unwrap(),
        );
        let folder_pid = child.0.id();
        let dlg = wait_for_dialog(folder_pid, DialogKind::Folder);
        eprintln!(
            "FOLDER_BEFORE dir={:?} edit={:?}",
            current_dir(&dlg),
            get_window_text_timeout(dlg.edit as HWND)
        );
        assert!(apply(&dlg, Path::new(r"C:\Windows"), true, false));
        thread::sleep(Duration::from_millis(500));
        let alive_after = is_alive(&dlg);
        if alive_after {
            let dir_after = current_dir(&dlg);
            eprintln!("FOLDER_DIALOG_ALIVE_AFTER_APPLY dir={dir_after:?}");
            unsafe { PostMessageW(dlg.hwnd as HWND, WM_CLOSE, 0, 0) };
        }
        let _ = child.0.wait();
        drop(child);
        let folder_res = std::fs::read_to_string(&folder_out).unwrap_or_default();
        let _ = std::fs::remove_file(&folder_out);
        eprintln!(
            "FOLDER_DIALOG_RESULT={}",
            folder_res.trim_start_matches('\u{feff}').trim()
        );
        assert_eq!(
            folder_res.trim_start_matches('\u{feff}').trim(),
            r"OK|C:\Windows"
        );

        let open_now = open_explorer_folders();
        eprintln!("EXPLORER_FOLDERS_BEFORE={open_now:?}");
        let probe_dir = Path::new(r"D:\Projects\gonavo");
        let already_open = open_now.iter().any(|p| same_dir(p, probe_dir));
        if !already_open {
            let _ = Command::new("explorer.exe").arg(probe_dir).spawn();
            let deadline = Instant::now() + Duration::from_secs(6);
            let mut found = false;
            while Instant::now() < deadline {
                if open_explorer_folders()
                    .iter()
                    .any(|p| same_dir(p, probe_dir))
                {
                    found = true;
                    break;
                }
                thread::sleep(Duration::from_millis(150));
            }
            assert!(
                found,
                "open_explorer_folders did not detect D:\\Projects\\gonavo"
            );
            let fg = unsafe { GetForegroundWindow() };
            if !fg.is_null() && hwnd_class(fg) == "CabinetWClass" {
                unsafe { PostMessageW(fg, WM_CLOSE, 0, 0) };
            }
        }
    }
}

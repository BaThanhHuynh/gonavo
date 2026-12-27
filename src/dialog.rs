use crate::pipe::wide;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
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
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures,
    FOLDERID_Profile, FOLDERID_Screenshots, FOLDERID_Videos, IFolderView, IPersistFolder2,
    IShellBrowser, IShellView, IShellWindows, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    SHGetNameFromIDList, SID_STopLevelBrowser, SIGDN_FILESYSPATH, ShellWindows,
};
use windows::core::Interface;
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT, UNICODE_STRING, WPARAM};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Controls::EM_SETSEL;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardState, SetKeyboardState, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU,
    VK_RETURN, VK_RMENU, VK_RSHIFT, VK_SHIFT, VK_TAB,
};
use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_DISPLAYNAME, SHGetFileInfoW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, EnumChildWindows, EnumWindows, GA_ROOT, GW_HWNDNEXT, GW_OWNER, GetAncestor,
    GetClassNameW, GetDlgCtrlID, GetDlgItem, GetForegroundWindow, GetParent, GetPropW,
    GetTopWindow, GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindow,
    IsWindowVisible, PostMessageW, SMTO_ABORTIFHUNG, SMTO_NORMAL, SendMessageTimeoutW,
    SetForegroundWindow, WM_COMMAND, WM_GETTEXT, WM_GETTEXTLENGTH, WM_KEYDOWN, WM_SETTEXT,
};
use windows_sys::core::{BOOL, s, w};

const MSG_TIMEOUT_MS: u32 = 400;
const NAV_WAIT_MS: u64 = 600;
const NAV_POLL_MS: u64 = 20;
const NAV_SETTLE_MS: u64 = 35;
const WACOS_RESERVE_TITLE: &str = "\u{200B}ArquivosReserva";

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
    pub title: String,
    backend: DialogBackend,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DialogBackend {
    Standard {
        edit: isize,
        ok_btn: isize,
        addr_bar: isize,
    },
    WacOS,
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
    has_tree_view: bool,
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
    if class == "SysTreeView32" {
        state.has_tree_view = true;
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
        "save"
            | "lưu"
            | "保存"
            | "сохранить"
            | "저장"
            | "guardar"
            | "enregistrer"
            | "speichern"
            | "salvar"
            | "zapisz"
            | "kaydet"
    )
}

fn process_command_line(pid: u32) -> Option<String> {
    type Query = unsafe extern "system" fn(HANDLE, u32, *mut c_void, u32, *mut u32) -> i32;
    const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
    let module = unsafe { GetModuleHandleW(w!("ntdll.dll")) };
    if module.is_null() {
        return None;
    }
    let address = unsafe { GetProcAddress(module, s!("NtQueryInformationProcess")) }?;
    let query: Query = unsafe { std::mem::transmute(address) };
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    let read = |buffer, size, returned: &mut u32| unsafe {
        query(
            process.as_raw_handle(),
            PROCESS_COMMAND_LINE_INFORMATION,
            buffer,
            size,
            returned,
        )
    };
    let mut size = 0;
    read(null_mut(), 0, &mut size);
    if !(size_of::<UNICODE_STRING>()..=128 * 1024).contains(&(size as usize)) {
        return None;
    }
    let mut buf = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
    let mut returned = 0;
    if read(buf.as_mut_ptr().cast(), size, &mut returned) < 0 || returned > size {
        return None;
    }
    let value = unsafe { &*buf.as_ptr().cast::<UNICODE_STRING>() };
    let len = usize::from(value.Length);
    let offset = (value.Buffer as usize).checked_sub(buf.as_ptr() as usize)?;
    if !len.is_multiple_of(2)
        || !offset.is_multiple_of(2)
        || offset < size_of::<UNICODE_STRING>()
        || offset.checked_add(len)? > returned as usize
    {
        return None;
    }
    let units =
        unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u16>().add(offset / 2), len / 2) };
    String::from_utf16(units).ok()
}

fn split_windows_cmdline(cmdline: &str) -> Vec<String> {
    let mut chars = cmdline.chars().peekable();
    let mut args = Vec::new();
    while chars.peek().is_some() {
        if chars.next_if(|c| matches!(c, ' ' | '\t')).is_some() {
            continue;
        }
        let mut arg = String::new();
        let mut quoted = false;
        loop {
            let mut slashes = 0;
            while chars.next_if_eq(&'\\').is_some() {
                slashes += 1;
            }
            if chars.next_if_eq(&'"').is_some() {
                arg.extend(std::iter::repeat_n('\\', slashes / 2));
                if slashes % 2 == 1 || (quoted && chars.next_if_eq(&'"').is_some()) {
                    arg.push('"');
                } else {
                    quoted = !quoted;
                }
                continue;
            }
            arg.extend(std::iter::repeat_n('\\', slashes));
            match chars.next() {
                None => break,
                Some(' ' | '\t') if !quoted => break,
                Some(c) => arg.push(c),
            }
        }
        args.push(arg);
    }
    args
}

fn parse_wacos_picker_mode(cmdline: &str) -> Option<DialogKind> {
    let args = split_windows_cmdline(cmdline);
    let mode = args
        .windows(2)
        .find(|pair| pair[0].eq_ignore_ascii_case("--escolher"))?[1]
        .trim();
    match mode.to_ascii_lowercase().as_str() {
        "" => None,
        "salvar" => Some(DialogKind::Save),
        "pasta" => Some(DialogKind::Folder),
        _ => Some(DialogKind::Open),
    }
}

fn is_wacos_reserve_cmdline(cmdline: &str) -> bool {
    split_windows_cmdline(cmdline)
        .iter()
        .any(|arg| arg.eq_ignore_ascii_case("--reserva"))
}

fn wacos_path(value: &str) -> Option<PathBuf> {
    let value = value.trim().trim_matches('"');
    if let [drive, b':'] = value.as_bytes()
        && drive.is_ascii_alphabetic()
    {
        return Some(PathBuf::from(format!("{value}\\")));
    }
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}

fn parse_wacos_initial_folder(cmdline: &str) -> Option<PathBuf> {
    let mut args = split_windows_cmdline(cmdline).into_iter().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_ascii_lowercase().as_str() {
            "--aba" | "--etiqueta" | "--ql" | "--buscar" | "--buscar-aqui" | "--escolher"
            | "--tipos" | "--tipo" | "--nome" | "--ok" | "--ext" | "--resultado" | "--pai" => {
                args.next();
            }
            _ if arg.starts_with('-') => {}
            _ => return wacos_path(&arg),
        }
    }
    None
}

fn top_level_windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
        unsafe { &mut *(data as *mut Vec<HWND>) }.push(hwnd);
        1
    }
    let mut windows = Vec::new();
    unsafe { EnumWindows(Some(collect), (&mut windows as *mut Vec<HWND>) as LPARAM) };
    windows
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

fn wacos_intercepted(hwnd: HWND) -> bool {
    !unsafe { GetPropW(hwnd, w!("ShellDialogoPorFora")) }.is_null()
}

fn matching_veiled_dialog(owner: HWND) -> Option<HWND> {
    top_level_windows().into_iter().find(|&hwnd| {
        hwnd_class(hwnd) == "#32770"
            && wacos_intercepted(hwnd)
            && unsafe { GetWindow(hwnd, GW_OWNER) } == owner
    })
}

fn wacos_picker_kind(
    class: &str,
    has_owner: bool,
    cmdline: &str,
    veiled_kind: impl FnOnce() -> Option<DialogKind>,
) -> Option<DialogKind> {
    if let Some(kind) = parse_wacos_picker_mode(cmdline) {
        return Some(kind);
    }
    let picker = has_owner || class == "ArquivosEscolher";
    if !picker && !is_wacos_reserve_cmdline(cmdline) {
        return None;
    }
    veiled_kind().or(picker.then_some(DialogKind::Open))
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
    let class = hwnd_class(root);
    match class.as_str() {
        "#32770" if can_control_window(root) => probe_standard_dialog(root, false),
        "ArquivosJanela" | "ArquivosEscolher" if can_control_window(root) => {
            let title = window_title(root);
            if title == WACOS_RESERVE_TITLE {
                return None;
            }
            let cmdline = process_command_line(window_pid(root)).unwrap_or_default();
            let owner = unsafe { GetWindow(root, GW_OWNER) };
            let kind = wacos_picker_kind(&class, !owner.is_null(), &cmdline, || {
                let veiled = matching_veiled_dialog(owner)?;
                Some(probe_standard_dialog(veiled, true).map_or(DialogKind::Open, |dlg| dlg.kind))
            })?;
            Some(FileDialog {
                hwnd: root_handle,
                kind,
                title,
                backend: DialogBackend::WacOS,
            })
        }
        _ => None,
    }
}

fn probe_standard_dialog(root: HWND, allow_veiled: bool) -> Option<FileDialog> {
    let mut rect = RECT::default();
    if !allow_veiled
        && wacos_intercepted(root)
        && unsafe { GetWindowRect(root, &mut rect) } != 0
        && rect.left <= -30000
    {
        return None;
    }
    let mut state = ProbeState {
        root,
        has_shell_view: false,
        has_tree_view: false,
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
    let legacy_folder =
        allow_veiled && state.has_tree_view && !unsafe { GetDlgItem(root, 0x3744) }.is_null();
    if !legacy_folder && (!state.has_shell_view || state.ok_btn.is_null()) {
        return None;
    }
    let (kind, edit) = if legacy_folder {
        (DialogKind::Folder, state.folder_edit)
    } else if !state.open_edit.is_null() {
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
        backend: DialogBackend::Standard {
            edit: edit as isize,
            ok_btn: state.ok_btn as isize,
            addr_bar: state.addr_bar as isize,
        },
        title,
    })
}

pub fn is_alive(dialog: &FileDialog) -> bool {
    let hwnd = dialog.hwnd as HWND;
    if unsafe { IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 } {
        return false;
    }
    match dialog.backend {
        DialogBackend::Standard { edit, .. } => unsafe { IsWindow(edit as HWND) != 0 },
        DialogBackend::WacOS => window_title(hwnd) != WACOS_RESERVE_TITLE,
    }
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
    let DialogBackend::Standard { addr_bar, .. } = dialog.backend else {
        return None;
    };
    let raw = get_window_text_timeout(addr_bar as HWND)?;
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

struct OpenedClipboard;

impl OpenedClipboard {
    fn open() -> Option<Self> {
        for attempt in 0..8 {
            if attempt > 0 {
                thread::sleep(Duration::from_millis(10));
            }
            if unsafe { OpenClipboard(null_mut()) } != 0 {
                return Some(Self);
            }
        }
        None
    }

    fn read(&self, format: u32) -> Option<Vec<u8>> {
        unsafe {
            let handle = GetClipboardData(format);
            if handle.is_null() {
                return None;
            }
            let size = GlobalSize(handle);
            if size == 0 || size > 16 * 1024 * 1024 {
                return None;
            }
            let data = GlobalLock(handle).cast::<u8>();
            if data.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(data, size).to_vec();
            GlobalUnlock(handle);
            Some(bytes)
        }
    }

    fn write(&self, format: u32, bytes: &[u8]) -> bool {
        unsafe { crate::launcher_window::place_on_clipboard(format, bytes) }
    }

    fn exclude(&self, tags: &[u32; 3]) -> bool {
        let mut ok = true;
        for &tag in tags {
            ok &= self.write(tag, &0u32.to_le_bytes());
        }
        ok
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

struct ClipboardGuard {
    saved: Vec<(u32, Vec<u8>)>,
    tags: [u32; 3],
    sequence: u32,
}

impl ClipboardGuard {
    fn replace(text: &str) -> Option<Self> {
        let tags = [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
        ]
        .map(|name| unsafe { RegisterClipboardFormatW(name) });
        if tags.contains(&0) {
            return None;
        }
        let bytes: Vec<u8> = wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
        let clipboard = OpenedClipboard::open()?;
        let mut saved = Vec::new();
        let mut format = unsafe { EnumClipboardFormats(0) };
        while format != 0 {
            if !matches!(format, 2 | 3 | 9 | 14 | 0x80..=0x8e | 0x0200..=0x03ff)
                && !tags.contains(&format)
                && let Some(data) = clipboard.read(format)
            {
                saved.push((format, data));
            }
            format = unsafe { EnumClipboardFormats(format) };
        }
        if unsafe { EmptyClipboard() } == 0 {
            return None;
        }
        let ok = clipboard.exclude(&tags) && clipboard.write(CF_UNICODETEXT.into(), &bytes);
        drop(clipboard);
        let guard = Self {
            saved,
            tags,
            sequence: unsafe { GetClipboardSequenceNumber() },
        };
        ok.then_some(guard)
    }

    fn unchanged(&self) -> bool {
        self.sequence == unsafe { GetClipboardSequenceNumber() }
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        let Some(clipboard) = OpenedClipboard::open() else {
            return;
        };
        if self.unchanged() && unsafe { EmptyClipboard() } != 0 {
            clipboard.exclude(&self.tags);
            for (format, bytes) in &self.saved {
                clipboard.write(*format, bytes);
            }
        }
    }
}

struct KeyboardGuard {
    worker: u32,
    target: u32,
    saved: [u8; 256],
}

impl KeyboardGuard {
    fn attach(hwnd: HWND) -> Option<Self> {
        let worker = unsafe { GetCurrentThreadId() };
        let target = unsafe { GetWindowThreadProcessId(hwnd, null_mut()) };
        if target == 0 || (worker != target && unsafe { AttachThreadInput(worker, target, 1) } == 0)
        {
            return None;
        }
        let mut saved = [0; 256];
        if unsafe { GetKeyboardState(saved.as_mut_ptr()) } == 0 {
            if worker != target {
                unsafe { AttachThreadInput(worker, target, 0) };
            }
            return None;
        }
        let guard = Self {
            worker,
            target,
            saved,
        };
        let mut keys = saved;
        keys[VK_CONTROL as usize] = 0x80;
        keys[VK_LCONTROL as usize] = 0x80;
        for key in [VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_MENU, VK_LMENU, VK_RMENU] {
            keys[key as usize] = 0;
        }
        (unsafe { SetKeyboardState(keys.as_ptr()) } != 0).then_some(guard)
    }
}

impl Drop for KeyboardGuard {
    fn drop(&mut self) {
        unsafe {
            SetKeyboardState(self.saved.as_ptr());
            if self.worker != self.target {
                AttachThreadInput(self.worker, self.target, 0);
            }
        }
    }
}

fn send_wacos_key(hwnd: HWND, key: u16, flags: LPARAM, timeout: u32) -> bool {
    let mut result = 0;
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_KEYDOWN,
            key.into(),
            flags,
            SMTO_ABORTIFHUNG | SMTO_NORMAL,
            timeout,
            &mut result,
        ) != 0
    }
}

fn send_wacos_ctrl_v(hwnd: HWND) -> bool {
    let Some(_keyboard) = KeyboardGuard::attach(hwnd) else {
        return false;
    };
    send_wacos_key(hwnd, b'V'.into(), 0x002F_0001, 3000)
}

fn post_wacos_enter(hwnd: HWND) -> bool {
    unsafe { PostMessageW(hwnd, WM_KEYDOWN, VK_RETURN.into(), 0x001C_0001) != 0 }
}

fn directory_names(path: &Path) -> Vec<String> {
    let mut names = Vec::with_capacity(2);
    if let Some(leaf) = path.file_name() {
        names.push(leaf.to_string_lossy().to_lowercase());
    }
    let mut info = SHFILEINFOW::default();
    let path = wide(&format_dialog_path(path));
    if unsafe {
        SHGetFileInfoW(
            path.as_ptr(),
            0,
            &mut info,
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_DISPLAYNAME,
        )
    } != 0
    {
        let display = info.szDisplayName;
        let len = display
            .iter()
            .position(|&u| u == 0)
            .unwrap_or(display.len());
        if len != 0 {
            names.push(String::from_utf16_lossy(&display[..len]).to_lowercase());
        }
    }
    names
}

fn paste_and_verify(
    before: &str,
    expected: &[String],
    mut paste: impl FnMut() -> Option<String>,
) -> bool {
    let already_there = expected.contains(&before.to_lowercase());
    for attempt in 0..3 {
        if attempt > 0 {
            thread::sleep(Duration::from_millis(30));
        }
        let Some(after) = paste() else { return false };
        if expected.contains(&after.to_lowercase()) {
            return true;
        }
        if already_there || after != before {
            return false;
        }
    }
    false
}

fn apply_wacos(dialog: &FileDialog, action: &ApplyAction) -> bool {
    let hwnd = dialog.hwnd as HWND;
    let (target, dir) = match action {
        ApplyAction::SelectFile(path) => {
            let Some(parent) = path.parent() else {
                return false;
            };
            (path, parent)
        }
        ApplyAction::SelectFolder(path) | ApplyAction::NavigateDir(path) => (path, path.as_path()),
    };
    let _com = ComGuard::init();
    let expected = directory_names(dir);
    if expected.is_empty() || !is_alive(dialog) {
        return false;
    }
    unsafe { SetForegroundWindow(hwnd) };
    if dialog.kind != DialogKind::Save && !send_wacos_key(hwnd, VK_TAB, 0x000F_0001, MSG_TIMEOUT_MS)
    {
        return false;
    }
    let before = window_title(hwnd);
    let Some(clipboard) = ClipboardGuard::replace(&format_dialog_path(target)) else {
        return false;
    };
    let navigated = paste_and_verify(&before, &expected, || {
        (clipboard.unchanged() && is_alive(dialog) && send_wacos_ctrl_v(hwnd))
            .then(|| window_title(hwnd))
    });
    drop(clipboard);
    navigated
        && (matches!(action, ApplyAction::NavigateDir(_))
            || (is_alive(dialog) && post_wacos_enter(hwnd)))
}

pub fn apply(dialog: &FileDialog, path: &Path, is_dir: bool, folder_only: bool) -> bool {
    if !is_alive(dialog) {
        return false;
    }
    let Some(action) = resolve_action(dialog.kind, path, is_dir, folder_only) else {
        return false;
    };
    let DialogBackend::Standard {
        edit,
        ok_btn,
        addr_bar,
    } = dialog.backend
    else {
        return apply_wacos(dialog, &action);
    };
    let dlg_hwnd = dialog.hwnd as HWND;
    let edit_hwnd = edit as HWND;
    let ok_hwnd = ok_btn as HWND;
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
            let before_addr = get_window_text_timeout(addr_bar as HWND);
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
                let addr_changed =
                    addr_bar != 0 && get_window_text_timeout(addr_bar as HWND) != before_addr;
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

type FolderEntry = (usize, bool, usize, PathBuf);

fn parse_wacos_favorites_line(line: &str) -> Option<PathBuf> {
    let path = line.split('\t').nth(2)?;
    wacos_path(path)
}

fn parse_wacos_history_line(line: &str) -> Option<PathBuf> {
    let (_, value) = line.split_once('=')?;
    wacos_path(value)
}

fn wacos_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for id in [
        FOLDERID_Desktop,
        FOLDERID_Documents,
        FOLDERID_Downloads,
        FOLDERID_Pictures,
        FOLDERID_Music,
        FOLDERID_Videos,
        FOLDERID_Screenshots,
        FOLDERID_Profile,
    ] {
        if let Ok(raw) = unsafe { SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) } {
            let value = unsafe { raw.to_string() };
            unsafe { CoTaskMemFree(Some(raw.0.cast())) };
            if let Ok(value) = value {
                paths.push(PathBuf::from(value));
            }
        }
    }
    let drives = crate::broker::local_drives();
    for index in 0..26 {
        if drives & (1 << index) != 0 {
            let drive = char::from(b'A' + index);
            paths.push(PathBuf::from(format!("{drive}:\\")));
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let base = PathBuf::from(appdata).join("Arquivos");
        if let Ok(text) = std::fs::read_to_string(base.join("favoritos.txt")) {
            paths.extend(text.lines().filter_map(parse_wacos_favorites_line));
        }
        if let Ok(text) = std::fs::read_to_string(base.join("escolher.txt")) {
            paths.extend(text.lines().filter_map(parse_wacos_history_line));
        }
    }
    paths
}

fn unique_directory_names(paths: Vec<PathBuf>) -> HashMap<String, Option<PathBuf>> {
    let mut seen = HashSet::new();
    let mut candidates = HashMap::new();
    for path in paths {
        if !seen.insert(normalize_dir_key(&path)) || !path.is_dir() {
            continue;
        }
        let mut names = directory_names(&path);
        names.dedup();
        for name in names {
            candidates
                .entry(name)
                .and_modify(|entry| *entry = None)
                .or_insert_with(|| Some(path.clone()));
        }
    }
    candidates
}

fn folder_from_start(dir: &Path, title: &str) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let key = title.to_lowercase();
    if directory_names(dir).contains(&key) {
        return Some(dir.to_owned());
    }
    if Path::new(title)
        .file_name()
        .is_some_and(|leaf| leaf == title)
    {
        let child = dir.join(title);
        if child.is_dir() {
            return Some(child);
        }
    }
    dir.ancestors()
        .skip(1)
        .find(|p| directory_names(p).contains(&key))
        .map(Path::to_owned)
}

fn collect_wacos_folders(z_map: &HashMap<isize, usize>, entries: &mut Vec<FolderEntry>) {
    let mut candidates = None;
    for hwnd in top_level_windows() {
        if unsafe { IsWindowVisible(hwnd) } == 0
            || hwnd_class(hwnd) != "ArquivosJanela"
            || !unsafe { GetWindow(hwnd, GW_OWNER) }.is_null()
        {
            continue;
        }
        let title = window_title(hwnd);
        if title.is_empty() || title == WACOS_RESERVE_TITLE {
            continue;
        }
        let Some(cmdline) = process_command_line(window_pid(hwnd)) else {
            continue;
        };
        if split_windows_cmdline(&cmdline)
            .iter()
            .any(|arg| arg.eq_ignore_ascii_case("--escolher"))
            || (is_wacos_reserve_cmdline(&cmdline) && matching_veiled_dialog(null_mut()).is_some())
        {
            continue;
        }
        let path = parse_wacos_initial_folder(&cmdline)
            .and_then(|dir| folder_from_start(&dir, &title))
            .or_else(|| {
                candidates
                    .get_or_insert_with(|| unique_directory_names(wacos_candidates()))
                    .get(&title.to_lowercase())?
                    .clone()
            });
        if let Some(path) = path {
            let rank = z_map.get(&(hwnd as isize)).copied().unwrap_or(usize::MAX);
            entries.push((rank, false, entries.len(), path));
        }
    }
}

fn collect_explorer_folders(z_map: &HashMap<isize, usize>, entries: &mut Vec<FolderEntry>) {
    let Ok(shell_windows): windows::core::Result<IShellWindows> =
        (unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) })
    else {
        return;
    };
    let Ok(count) = (unsafe { shell_windows.Count() }) else {
        return;
    };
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
}

pub fn open_explorer_folders() -> Vec<PathBuf> {
    let _com = ComGuard::init();
    let z_map = z_order_map();
    let mut entries = Vec::new();
    collect_explorer_folders(&z_map, &mut entries);
    collect_wacos_folders(&z_map, &mut entries);
    ordered_folders(entries)
}

fn ordered_folders(mut entries: Vec<FolderEntry>) -> Vec<PathBuf> {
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
        for caption in [
            "Salvar",
            "  &SALVAR ",
            "Zapi&sz",
            "Kaydet",
            "Guardar",
            "Enregistrer",
            "Speichern",
            "Сохранить",
            "저장(&S)",
        ] {
            assert!(button_looks_like_save(caption), "{caption}");
        }
        assert!(!button_looks_like_save("Salvar como"));
        assert!(!button_looks_like_save("Abrir"));
        assert!(!button_looks_like_save("&Open"));
        assert!(!button_looks_like_save("&Mở"));
    }

    #[test]
    fn tokenizes_windows_quotes_backslashes_and_empty_arguments() {
        assert!(split_windows_cmdline("   \t").is_empty());
        assert_eq!(
            split_windows_cmdline(
                "  \"C:\\Program Files\\WacOSFinder.exe\"\t--nome \"Báo cáo cuối kỳ.docx\"  \"\""
            ),
            [
                r"C:\Program Files\WacOSFinder.exe",
                "--nome",
                "Báo cáo cuối kỳ.docx",
                ""
            ]
        );
        assert_eq!(
            split_windows_cmdline(r#"finder "D:\My files\\" \\host\share\folder "a\"b" c"d e"f"#),
            [
                "finder",
                r"D:\My files\",
                r"\\host\share\folder",
                "a\"b",
                "cd ef"
            ]
        );
        assert_eq!(
            split_windows_cmdline(r#"finder "one""two" "unterminated path"#),
            ["finder", "one\"two", "unterminated path"]
        );
    }

    #[test]
    fn recognizes_picker_modes_only_as_individual_arguments() {
        for (value, kind) in [
            ("salvar", DialogKind::Save),
            ("PASTA", DialogKind::Folder),
            ("abrir", DialogKind::Open),
            ("custom", DialogKind::Open),
        ] {
            let command = format!(
                r#""C:\Program Files\WacOSFinder.exe" --pai 10 --escolher "{value}" --nome "a b""#
            );
            assert_eq!(parse_wacos_picker_mode(&command), Some(kind));
        }
        for command in [
            "",
            "finder --reserva",
            "finder --escolher",
            r#"finder --escolher """#,
            r#"finder "D:\--escolher salvar""#,
            "finder --escolher-extra salvar",
        ] {
            assert_eq!(parse_wacos_picker_mode(command), None, "{command}");
        }
    }

    #[test]
    fn reserve_flag_must_be_a_complete_argument() {
        assert!(is_wacos_reserve_cmdline(
            r#""C:\Apps\Finder.exe" "--reserva""#
        ));
        assert!(is_wacos_reserve_cmdline("finder --RESERVA --pai 12"));
        for command in [
            "",
            r#"finder "C:\--reserva""#,
            "finder --reservado",
            "finder --escolher abrir",
        ] {
            assert!(!is_wacos_reserve_cmdline(command));
        }
    }

    #[test]
    fn extracts_only_positional_absolute_finder_paths() {
        for (cmd, expected) in [
            (
                r#""C:\Bin\Finder.exe" "D:\Tài liệu\Kỳ 1" --aba 7"#,
                r"D:\Tài liệu\Kỳ 1",
            ),
            (r#"finder "D:\""#, r"D:\"),
            ("finder d:", r"d:\"),
            (r#"finder "\\host\share\a b""#, r"\\host\share\a b"),
            (r#"finder "D:\folder\""#, r"D:\folder"),
            (r#"finder --reserva --other "C:\Apps""#, r"C:\Apps"),
        ] {
            assert_eq!(
                parse_wacos_initial_folder(cmd).as_deref(),
                Some(Path::new(expected)),
                "{cmd}"
            );
        }
        for flag in [
            "aba",
            "etiqueta",
            "ql",
            "buscar",
            "buscar-aqui",
            "escolher",
            "tipos",
            "tipo",
            "nome",
            "ok",
            "ext",
            "resultado",
            "pai",
        ] {
            let cmd = format!(r#"finder --{flag} "D:\value with spaces""#);
            assert_eq!(parse_wacos_initial_folder(&cmd), None);
            assert_eq!(
                parse_wacos_initial_folder(&format!(r"{cmd} C:\target")),
                Some(PathBuf::from(r"C:\target"))
            );
        }
        for cmd in [
            "",
            r"C:\Finder.exe",
            "finder --reserva",
            "finder --nome",
            "finder ..",
            "finder C:relative",
        ] {
            assert_eq!(parse_wacos_initial_folder(cmd), None);
        }
    }

    #[test]
    fn reads_running_process_command_line_with_limited_access() {
        let cmdline = process_command_line(std::process::id()).unwrap();
        let exe = std::env::current_exe().unwrap();
        assert!(same_dir(
            Path::new(&split_windows_cmdline(&cmdline)[0]),
            &exe
        ));
    }

    #[test]
    fn distinguishes_finder_browsers_from_owned_and_reused_pickers() {
        use DialogKind::*;
        let finder = "ArquivosJanela";
        let embedded = "ArquivosEscolher";
        let reserve = "finder --reserva";
        assert_eq!(
            wacos_picker_kind(finder, false, "finder", || panic!()),
            None
        );
        assert_eq!(wacos_picker_kind(finder, false, reserve, || None), None);
        assert_eq!(
            wacos_picker_kind(finder, false, reserve, || Some(Save)),
            Some(Save)
        );
        assert_eq!(
            wacos_picker_kind(finder, true, reserve, || Some(Folder)),
            Some(Folder)
        );
        assert_eq!(wacos_picker_kind(finder, true, "", || None), Some(Open));
        assert_eq!(wacos_picker_kind(embedded, false, "", || None), Some(Open));
        assert_eq!(
            wacos_picker_kind(embedded, false, "", || Some(Save)),
            Some(Save)
        );
        assert_eq!(
            wacos_picker_kind(finder, false, "finder --escolher pasta", || panic!()),
            Some(Folder)
        );
        assert_eq!(
            wacos_picker_kind(finder, true, "finder --escolher salvar", || panic!()),
            Some(Save)
        );
    }

    #[test]
    fn verifies_the_destination_even_when_the_folder_was_already_open() {
        let names = ["documents".to_owned(), "tài liệu".to_owned()];
        assert!(paste_and_verify("Tài liệu", &names, || Some(
            "TÀI LIỆU".into()
        )));
        assert!(!paste_and_verify("Documents", &names, || None));
        assert!(!paste_and_verify("Documents", &names, || Some(
            "Other".into()
        )));
        let mut tries = 0;
        assert!(!paste_and_verify("Start", &names, || {
            tries += 1;
            Some("Other".into())
        }));
        assert_eq!(tries, 1);
        let mut titles = ["Start", "Start", "Documents"].into_iter();
        assert!(paste_and_verify("Start", &names, || titles
            .next()
            .map(String::from)));
        let mut tries = 0;
        assert!(!paste_and_verify("Start", &names, || {
            tries += 1;
            Some("Start".into())
        }));
        assert_eq!(tries, 3);
    }

    #[test]
    fn merges_folders_by_window_then_tab_visibility_and_sequence() {
        let entries = vec![
            (5, false, 0, PathBuf::from(r"D:\docs\")),
            (2, true, 1, PathBuf::from(r"D:\Hidden")),
            (2, false, 3, PathBuf::from(r"D:\Second")),
            (2, false, 2, PathBuf::from(r"D:\First")),
            (1, false, 4, PathBuf::from(r"D:\Docs")),
        ];
        assert_eq!(
            ordered_folders(entries),
            [r"D:\Docs", r"D:\First", r"D:\Second", r"D:\Hidden"].map(PathBuf::from)
        );
    }

    #[test]
    fn resolves_only_unambiguous_finder_folders() {
        let _com = ComGuard::init();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let source = root.join("src");
        assert_eq!(folder_from_start(root, "src"), Some(source.clone()));
        assert_eq!(folder_from_start(&source, "SrC"), Some(source.clone()));
        assert_eq!(
            folder_from_start(&source, &root.file_name().unwrap().to_string_lossy()),
            Some(root.to_owned())
        );
        for title in ["..", r"..\tests", r"C:\Windows", ""] {
            assert_eq!(folder_from_start(&source, title), None);
        }
        let candidates = unique_directory_names(vec![
            source.clone(),
            source.join(""),
            root.join("not-a-directory"),
        ]);
        assert_eq!(candidates.get("src"), Some(&Some(source.clone())));
        assert!(!candidates.contains_key("not-a-directory"));
        let temp = std::env::temp_dir().join(format!("gonavo-finder-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let other = temp.join("src");
        std::fs::create_dir(&other).unwrap();
        let ambiguous = unique_directory_names(vec![source, other.clone()]);
        std::fs::remove_dir(&other).unwrap();
        std::fs::remove_dir(&temp).unwrap();
        assert_eq!(ambiguous.get("src"), Some(&None));
    }

    #[test]
    fn parses_wacos_favorites_and_history_lines() {
        assert_eq!(
            parse_wacos_favorites_line("E8B7\tProjects\tD:\\Projects\\gonavo"),
            Some(PathBuf::from(r"D:\Projects\gonavo"))
        );
        assert_eq!(
            parse_wacos_favorites_line("E896\tData\tD:"),
            Some(PathBuf::from(r"D:\"))
        );
        assert_eq!(parse_wacos_favorites_line("only\ttwo"), None);
        assert_eq!(parse_wacos_favorites_line("E8B7\tBad\trelative"), None);
        assert_eq!(
            parse_wacos_history_line("msedge.exe=C:\\Users\\Me\\Pictures\\Screenshots"),
            Some(PathBuf::from(r"C:\Users\Me\Pictures\Screenshots"))
        );
        assert_eq!(
            parse_wacos_history_line("app.exe=D:"),
            Some(PathBuf::from(r"D:\"))
        );
        assert_eq!(parse_wacos_history_line("no-equals"), None);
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

    fn standard_edit(dialog: &FileDialog) -> Option<String> {
        let DialogBackend::Standard { edit, .. } = dialog.backend else {
            return None;
        };
        get_window_text_timeout(edit as HWND)
    }

    fn find_dialog_for_pid(target_pid: u32, expected: DialogKind) -> Option<FileDialog> {
        top_level_windows()
            .into_iter()
            .filter(|&hwnd| window_pid(hwnd) == target_pid)
            .filter_map(|hwnd| detect_window(hwnd as isize))
            .find(|dlg| dlg.kind == expected && current_dir(dlg).is_some())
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

    fn wait_until<T>(what: &str, mut check: impl FnMut() -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(12);
        loop {
            if let Some(result) = check() {
                return result;
            }
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn visible_finder_handles() -> HashSet<isize> {
        top_level_windows()
            .into_iter()
            .filter(|&hwnd| {
                (unsafe { IsWindowVisible(hwnd) } != 0)
                    && matches!(
                        hwnd_class(hwnd).as_str(),
                        "ArquivosJanela" | "ArquivosEscolher"
                    )
                    && window_title(hwnd) != WACOS_RESERVE_TITLE
            })
            .map(|hwnd| hwnd as isize)
            .collect()
    }

    fn wait_for_new_finder(before: &HashSet<isize>) -> HWND {
        let hwnd = wait_until("visible Finder window", || {
            visible_finder_handles()
                .into_iter()
                .find(|handle| !before.contains(handle))
                .map(|handle| handle as HWND)
        });
        thread::sleep(Duration::from_millis(250));
        hwnd
    }

    fn verify_intercepted_dialogs(dir: &Path, file: &Path, name: &str, sentinel: &str) -> bool {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        use windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE;

        let check_shell = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                "if (Get-Process -Name WacOSShell -ErrorAction SilentlyContinue) { exit 0 } else { exit 42 }",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .unwrap();
        if !check_shell.success() {
            eprintln!("WacOSShell not running");
            return false;
        }

        let spawn_ps = |script: &str| {
            ChildGuard(
                std::process::Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-STA",
                        "-EncodedCommand",
                        &base64_utf16le(script),
                    ])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                    .unwrap(),
            )
        };

        let wait_intercepted = |pid: u32| -> (HWND, HWND) {
            let pair = wait_until("intercepted WacOSShell dialog", || {
                let windows = top_level_windows();
                let original = windows.iter().copied().find(|&w| {
                    window_pid(w) == pid && hwnd_class(w) == "#32770" && wacos_intercepted(w)
                })?;
                let owner = unsafe { GetWindow(original, GW_OWNER) };
                if owner.is_null() || detect_window(original as isize).is_some() {
                    return None;
                }
                let finder = windows.into_iter().find(|&w| {
                    matches!(
                        hwnd_class(w).as_str(),
                        "ArquivosJanela" | "ArquivosEscolher"
                    ) && unsafe { GetWindow(w, GW_OWNER) } == owner
                        && unsafe { IsWindowVisible(w) } != 0
                        && window_title(w) != WACOS_RESERVE_TITLE
                })?;
                Some((original, finder))
            });
            thread::sleep(Duration::from_millis(250));
            pair
        };

        let save_out = dir.join("intercepted-save.txt");
        let _ = std::fs::remove_file(&save_out);
        let save_script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; $f.ShowInTaskbar = $false; $f.Show(); $d = New-Object System.Windows.Forms.SaveFileDialog; $d.InitialDirectory = 'C:\\Windows'; $d.FileName = '{}'; $r = $d.ShowDialog($f); [IO.File]::WriteAllText('{}', ($r.ToString() + '|' + $d.FileName), [Text.Encoding]::UTF8); $f.Dispose()",
            name,
            save_out.display()
        );
        let mut child = spawn_ps(&save_script);
        let (original, finder) = wait_intercepted(child.0.id());
        assert_eq!(
            probe_standard_dialog(original, true).map(|d| d.kind),
            Some(DialogKind::Save)
        );
        let dialog = detect_window(finder as isize).expect("expected WacOS Save dialog");
        assert_eq!(dialog.kind, DialogKind::Save);
        assert_eq!(dialog.backend, DialogBackend::WacOS);
        assert!(is_alive(&dialog));
        let mut original_clip = ClipboardGuard::replace(sentinel).unwrap();
        let applied = apply(&dialog, file, false, false);
        let clipboard = OpenedClipboard::open().unwrap();
        let restored = clipboard.read(CF_UNICODETEXT.into()).unwrap_or_default();
        let sentinel_bytes: Vec<_> = wide(sentinel)
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(
            restored.starts_with(&sentinel_bytes),
            "clipboard sentinel lost"
        );
        original_clip.sequence = unsafe { GetClipboardSequenceNumber() };
        drop(clipboard);
        drop(original_clip);
        assert!(applied);
        assert!(is_alive(&dialog));
        assert!(directory_names(dir).contains(&window_title(finder).to_lowercase()));
        assert!(!open_explorer_folders().iter().any(|p| same_dir(p, dir)));
        assert!(post_wacos_enter(finder));
        wait_until("intercepted Save exit", || child.0.try_wait().unwrap());
        drop(child);
        let save_res = std::fs::read_to_string(&save_out).unwrap_or_default();
        let _ = std::fs::remove_file(&save_out);
        let expected_save = format!("OK|{}", dir.join(name).display());
        assert_eq!(
            save_res.trim_start_matches('\u{feff}').trim(),
            expected_save
        );
        eprintln!("WacOSShell Save OK: {expected_save}");

        let open_out = dir.join("intercepted-open.txt");
        let _ = std::fs::remove_file(&open_out);
        let open_script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; $f.ShowInTaskbar = $false; $f.Show(); $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'All files (*.*)|*.*'; $d.InitialDirectory = 'C:\\Windows'; $r = $d.ShowDialog($f); [IO.File]::WriteAllText('{}', ($r.ToString() + '|' + $d.FileName), [Text.Encoding]::UTF8); $f.Dispose()",
            open_out.display()
        );
        let mut child = spawn_ps(&open_script);
        let (original, finder) = wait_intercepted(child.0.id());
        assert_eq!(
            probe_standard_dialog(original, true).map(|d| d.kind),
            Some(DialogKind::Open)
        );
        let dialog = detect_window(finder as isize).expect("expected WacOS Open dialog");
        assert_eq!(dialog.kind, DialogKind::Open);
        assert_eq!(dialog.backend, DialogBackend::WacOS);
        assert!(apply(&dialog, dir, true, false));
        assert!(is_alive(&dialog));
        assert!(directory_names(dir).contains(&window_title(finder).to_lowercase()));
        assert!(apply(&dialog, file, false, false));
        wait_until("intercepted Open exit", || child.0.try_wait().unwrap());
        drop(child);
        let open_res = std::fs::read_to_string(&open_out).unwrap_or_default();
        let _ = std::fs::remove_file(&open_out);
        let expected_open = format!("OK|{}", file.display());
        assert_eq!(
            open_res.trim_start_matches('\u{feff}').trim(),
            expected_open
        );
        eprintln!("WacOSShell Open OK: {expected_open}");

        let folder_out = dir.join("intercepted-folder.txt");
        let _ = std::fs::remove_file(&folder_out);
        let folder_script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; $f.ShowInTaskbar = $false; $f.Show(); $c = @'\nusing System;\nusing System.Runtime.InteropServices;\npublic class QsWacFolder {{\n  [ComImport, Guid(\"DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7\")] class FileOpenDialog {{}}\n  [ComImport, Guid(\"43826D1E-E718-42EE-BC55-A1E261C37BFE\"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]\n  interface IShellItem {{ void BindToHandler(); void GetParent(); void GetDisplayName(uint sigdn, [MarshalAs(UnmanagedType.LPWStr)] out string name); }}\n  [ComImport, Guid(\"42f85136-db7e-439c-85f1-e4075d135fc8\"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]\n  interface IFileDialog {{\n    [PreserveSig] int Show(IntPtr p);\n    void SetFileTypes(); void SetFileTypeIndex(); void GetFileTypeIndex(); void Advise(); void Unadvise();\n    void SetOptions(uint fos); void GetOptions(out uint pfos);\n    void SetDefaultFolder(); void SetFolder(); void GetFolder(); void GetCurrentSelection(); void SetFileName(); void GetFileName(); void SetTitle();\n    void SetOkButtonLabel(); void SetFileNameLabel(); void GetResult(out IShellItem item);\n  }}\n  public static string Pick(IntPtr owner) {{\n    var d = (IFileDialog)new FileOpenDialog();\n    uint o; d.GetOptions(out o); d.SetOptions(o | 0x20);\n    if (d.Show(owner) != 0) return \"Cancel|\";\n    IShellItem it; d.GetResult(out it);\n    string path; it.GetDisplayName(0x80058000, out path);\n    return \"OK|\" + path;\n  }}\n}}\n'@; Add-Type -TypeDefinition $c; $res = [QsWacFolder]::Pick($f.Handle); [IO.File]::WriteAllText('{}', $res, [Text.Encoding]::UTF8); $f.Dispose()",
            folder_out.display()
        );
        let mut child = spawn_ps(&folder_script);
        let (original, finder) = wait_intercepted(child.0.id());
        assert_eq!(
            probe_standard_dialog(original, true).map(|d| d.kind),
            Some(DialogKind::Folder)
        );
        let dialog = detect_window(finder as isize).expect("expected WacOS Folder dialog");
        assert_eq!(dialog.kind, DialogKind::Folder);
        assert_eq!(dialog.backend, DialogBackend::WacOS);
        assert!(apply(&dialog, dir, true, false));
        wait_until("intercepted Folder exit", || child.0.try_wait().unwrap());
        drop(child);
        let folder_res = std::fs::read_to_string(&folder_out).unwrap_or_default();
        let _ = std::fs::remove_file(&folder_out);
        let expected_folder = format!("OK|{}", dir.display());
        assert_eq!(
            folder_res.trim_start_matches('\u{feff}').trim(),
            expected_folder
        );
        eprintln!("WacOSShell Folder OK: {expected_folder}");

        let downloads = unsafe {
            let raw = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).unwrap();
            let text = raw.to_string().unwrap();
            CoTaskMemFree(Some(raw.0.cast()));
            PathBuf::from(text)
        };
        let finder_exe = std::env::var_os("WACOS_FINDER_EXE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
                    .join(r"Programs\WacOS\bin\WacOSFinder.exe")
            });
        let before = visible_finder_handles();
        let mut browser = ChildGuard(
            std::process::Command::new(&finder_exe)
                .arg(&downloads)
                .spawn()
                .unwrap(),
        );
        let hwnd = wait_for_new_finder(&before);
        assert_eq!(hwnd_class(hwnd), "ArquivosJanela");
        assert!(detect_window(hwnd as isize).is_none());
        let folders = open_explorer_folders();
        assert_eq!(
            folders.iter().filter(|p| same_dir(p, &downloads)).count(),
            1,
            "open_explorer_folders did not include Downloads: {folders:?}"
        );
        unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
        wait_until("Finder browser close", || {
            (unsafe { IsWindow(hwnd) } == 0 || unsafe { IsWindowVisible(hwnd) } == 0).then_some(())
        });
        let _ = browser.0.try_wait();
        eprintln!("Finder browser folder OK: {}", downloads.display());
        true
    }

    fn verify_wacos_result(file: &Path, expected: &Path) {
        let bytes = wait_until("Finder result", || {
            std::fs::read(file).ok().filter(|b| !b.is_empty())
        });
        let result = if bytes.starts_with(&[0xff, 0xfe]) || bytes.get(1) == Some(&0) {
            let units = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&p| u16::from_le_bytes(p))
                .collect::<Vec<_>>();
            String::from_utf16(&units).unwrap()
        } else {
            String::from_utf8(bytes).unwrap()
        };
        assert!(
            result
                .trim_start_matches('\u{feff}')
                .split(['\r', '\n', '\0', '|', '\t'])
                .any(|line| same_dir(Path::new(line.trim()), expected)),
            "unexpected Finder result {result:?}"
        );
    }

    #[test]
    #[ignore]
    fn live_wacos_dialogs_and_finder_folders_end_to_end() {
        use std::fs;
        use std::process::Command;
        use windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE;

        struct Workspace(PathBuf);
        impl Drop for Workspace {
            fn drop(&mut self) {
                for name in [
                    "salvar.txt",
                    "abrir.txt",
                    "pasta.txt",
                    "sample.txt",
                    "intercepted-save.txt",
                    "intercepted-open.txt",
                    "intercepted-folder.txt",
                ] {
                    let _ = fs::remove_file(self.0.join(name));
                }
                let _ = fs::remove_dir(&self.0);
            }
        }

        let finder = std::env::var_os("WACOS_FINDER_EXE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
                    .join(r"Programs\WacOS\bin\WacOSFinder.exe")
            });
        assert!(finder.is_file());
        let dir = std::env::temp_dir().join(format!("gonavo-qs-{}-Tài liệu", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let _workspace = Workspace(dir.clone());
        let file = dir.join("sample.txt");
        fs::write(&file, "test").unwrap();
        let name = "Báo cáo cuối kỳ.docx";
        let sentinel = "Nội dung gốc của bộ nhớ tạm";
        if verify_intercepted_dialogs(&dir, &file, name, sentinel) {
            return;
        }
        for (mode, kind, expected) in [
            ("salvar", DialogKind::Save, dir.join(name)),
            ("abrir", DialogKind::Open, file.clone()),
            ("pasta", DialogKind::Folder, dir.clone()),
        ] {
            let output = dir.join(format!("{mode}.txt"));
            let before = visible_finder_handles();
            let mut command = Command::new(&finder);
            command
                .arg(std::env::temp_dir())
                .args(["--escolher", mode, "--resultado"])
                .arg(&output);
            if kind == DialogKind::Save {
                command.args(["--sem-confirmar", "--nome", name]);
            }
            let mut child = ChildGuard(command.spawn().unwrap());
            let hwnd = wait_for_new_finder(&before);
            let dialog = detect_window(hwnd as isize).expect("expected a Finder picker");
            assert_eq!(dialog.kind, kind);
            assert_eq!(dialog.backend, DialogBackend::WacOS);
            assert!(is_alive(&dialog));
            match kind {
                DialogKind::Save => {
                    let mut original = ClipboardGuard::replace(sentinel).unwrap();
                    let applied = apply(&dialog, &file, false, false);
                    let clipboard = OpenedClipboard::open().unwrap();
                    let restored = clipboard.read(CF_UNICODETEXT.into()).unwrap_or_default();
                    let bytes: Vec<_> = wide(sentinel)
                        .into_iter()
                        .flat_map(u16::to_le_bytes)
                        .collect();
                    assert!(restored.starts_with(&bytes), "clipboard sentinel lost");
                    original.sequence = unsafe { GetClipboardSequenceNumber() };
                    drop(clipboard);
                    drop(original);
                    assert!(applied);
                    assert!(is_alive(&dialog));
                    assert!(directory_names(&dir).contains(&window_title(hwnd).to_lowercase()));
                    assert!(
                        !open_explorer_folders()
                            .iter()
                            .any(|path| same_dir(path, &dir))
                    );
                    assert!(post_wacos_enter(hwnd));
                }
                DialogKind::Open => {
                    assert!(apply(&dialog, &dir, true, false));
                    assert!(is_alive(&dialog));
                    assert!(directory_names(&dir).contains(&window_title(hwnd).to_lowercase()));
                    assert!(apply(&dialog, &file, false, false));
                }
                DialogKind::Folder => assert!(apply(&dialog, &dir, true, false)),
            }
            wait_until("Finder picker exit", || child.0.try_wait().unwrap());
            verify_wacos_result(&output, &expected);
            eprintln!("{kind:?} OK");
        }

        let before = visible_finder_handles();
        let mut browser = ChildGuard(Command::new(&finder).arg(&dir).spawn().unwrap());
        let hwnd = wait_for_new_finder(&before);
        assert_eq!(hwnd_class(hwnd), "ArquivosJanela");
        assert!(detect_window(hwnd as isize).is_none());
        let folders = open_explorer_folders();
        assert_eq!(folders.iter().filter(|p| same_dir(p, &dir)).count(), 1);
        unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
        wait_until("Finder browser exit", || browser.0.try_wait().unwrap());
        eprintln!("Finder folder OK");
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
            standard_edit(&dlg)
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
            standard_edit(&dlg)
        );
        assert!(is_alive(&dlg), "save dialog must not close on file pick");
        let moved = current_dir(&dlg);
        assert!(
            moved
                .as_deref()
                .is_some_and(|p| same_dir(p, Path::new(r"D:\Projects\gonavo"))),
            "save dialog dir was {moved:?}"
        );
        let kept = standard_edit(&dlg);
        assert_eq!(kept.as_deref(), Some("Báo cáo cuối kỳ.docx"));
        assert!(apply(&dlg, Path::new(r"D:\Projects\gonavo"), true, false));
        let kept_same = standard_edit(&dlg);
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
            standard_edit(&dlg)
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

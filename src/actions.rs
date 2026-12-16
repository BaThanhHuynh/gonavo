use crate::i18n::{Language, action_name, strings};
use crate::launcher::{Candidate, Kind};
use crate::pipe::wide;
use std::ffi::OsString;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Power::SetSuspendState;
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::UI::Shell::{SHERB_NOCONFIRMATION, SHEmptyRecycleBinW, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONQUESTION, MB_SETFOREGROUND, MB_YESNO, MessageBoxW, SW_SHOWNORMAL,
};

pub const COMMAND_PREFIX: &str = "gonavo:";
const SETTING: &str = "Cài đặt";
const TOOL: &str = "Công cụ hệ thống";
const SYSTEM: &str = "Hệ thống";
const SETTINGS_ICON: &str = r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe";

pub struct Action {
    pub name: &'static str,
    pub group: &'static str,
    pub target: &'static str,
    pub keywords: &'static str,
}

const fn action(
    name: &'static str,
    group: &'static str,
    target: &'static str,
    keywords: &'static str,
) -> Action {
    Action {
        name,
        group,
        target,
        keywords,
    }
}

pub const ACTIONS: &[Action] = &[
    action("Khóa máy", SYSTEM, "gonavo:lock", "lock khoa man hinh"),
    action("Ngủ", SYSTEM, "gonavo:sleep", "sleep ngu tam dung suspend"),
    action(
        "Khởi động lại",
        SYSTEM,
        "gonavo:restart",
        "restart reboot khoi dong lai",
    ),
    action(
        "Tắt máy",
        SYSTEM,
        "gonavo:shutdown",
        "shutdown power off tat may",
    ),
    action(
        "Đăng xuất",
        SYSTEM,
        "gonavo:signout",
        "sign out log off logout dang xuat",
    ),
    action(
        "Chụp màn hình",
        SYSTEM,
        "ms-screenclip:",
        "screenshot snip chup anh man hinh",
    ),
    action(
        "Mở thùng rác",
        SYSTEM,
        "shell:RecycleBinFolder",
        "recycle bin trash thung rac",
    ),
    action(
        "Dọn sạch thùng rác",
        SYSTEM,
        "gonavo:empty-bin",
        "empty recycle bin trash xoa thung rac",
    ),
    action(
        "Cài đặt Windows",
        SETTING,
        "ms-settings:",
        "settings cai dat thiet lap",
    ),
    action(
        "Wi-Fi",
        SETTING,
        "ms-settings:network-wifi",
        "wifi wireless mang khong day",
    ),
    action(
        "Bluetooth và thiết bị",
        SETTING,
        "ms-settings:bluetooth",
        "bluetooth tai nghe chuot ban phim devices",
    ),
    action(
        "Mạng và Internet",
        SETTING,
        "ms-settings:network-status",
        "network internet ethernet mang proxy",
    ),
    action("VPN", SETTING, "ms-settings:network-vpn", "vpn"),
    action(
        "Màn hình",
        SETTING,
        "ms-settings:display",
        "display do phan giai resolution scale brightness do sang hdr",
    ),
    action(
        "Ánh sáng ban đêm",
        SETTING,
        "ms-settings:nightlight",
        "night light anh sang xanh blue light",
    ),
    action(
        "Âm thanh",
        SETTING,
        "ms-settings:sound",
        "sound audio loa micro microphone am luong",
    ),
    action(
        "Bộ trộn âm lượng",
        SETTING,
        "ms-settings:apps-volume",
        "volume mixer am luong ung dung",
    ),
    action(
        "Thông báo",
        SETTING,
        "ms-settings:notifications",
        "notifications focus khong lam phien",
    ),
    action(
        "Nguồn và pin",
        SETTING,
        "ms-settings:powersleep",
        "power battery pin nguon sleep ngu",
    ),
    action(
        "Bộ nhớ lưu trữ",
        SETTING,
        "ms-settings:storagesense",
        "storage disk dung luong o dia",
    ),
    action(
        "Đa nhiệm",
        SETTING,
        "ms-settings:multitasking",
        "multitasking snap alt tab desktop ao",
    ),
    action(
        "Hình nền",
        SETTING,
        "ms-settings:personalization-background",
        "wallpaper background hinh nen",
    ),
    action(
        "Màu sắc và chế độ tối",
        SETTING,
        "ms-settings:colors",
        "dark mode che do toi sang mau nhan accent",
    ),
    action(
        "Thanh tác vụ",
        SETTING,
        "ms-settings:taskbar",
        "taskbar thanh tac vu",
    ),
    action(
        "Màn hình khóa",
        SETTING,
        "ms-settings:lockscreen",
        "lock screen man hinh khoa",
    ),
    action(
        "Ứng dụng đã cài",
        SETTING,
        "ms-settings:appsfeatures",
        "uninstall go cai dat apps installed",
    ),
    action(
        "Ứng dụng mặc định",
        SETTING,
        "ms-settings:defaultapps",
        "default apps mac dinh trinh duyet",
    ),
    action(
        "Ứng dụng khởi động cùng Windows",
        SETTING,
        "ms-settings:startupapps",
        "startup apps khoi dong",
    ),
    action(
        "Tài khoản",
        SETTING,
        "ms-settings:yourinfo",
        "account tai khoan",
    ),
    action(
        "Tùy chọn đăng nhập",
        SETTING,
        "ms-settings:signinoptions",
        "sign in pin password mat khau windows hello",
    ),
    action(
        "Ngày và giờ",
        SETTING,
        "ms-settings:dateandtime",
        "date time ngay gio mui gio timezone",
    ),
    action(
        "Ngôn ngữ và vùng",
        SETTING,
        "ms-settings:regionlanguage",
        "language region ngon ngu vung",
    ),
    action(
        "Bàn phím và gõ phím",
        SETTING,
        "ms-settings:typing",
        "keyboard typing ban phim go phim",
    ),
    action(
        "Chuột",
        SETTING,
        "ms-settings:mousetouchpad",
        "mouse touchpad chuot con tro",
    ),
    action(
        "Máy in và máy quét",
        SETTING,
        "ms-settings:printers",
        "printer scanner may in",
    ),
    action(
        "Trợ năng",
        SETTING,
        "ms-settings:easeofaccess",
        "accessibility tro nang",
    ),
    action(
        "Quyền riêng tư và bảo mật",
        SETTING,
        "ms-settings:privacy",
        "privacy quyen rieng tu camera micro vi tri",
    ),
    action(
        "Bảo mật Windows",
        SETTING,
        "windowsdefender:",
        "defender antivirus virus bao mat firewall",
    ),
    action(
        "Windows Update",
        SETTING,
        "ms-settings:windowsupdate",
        "update cap nhat",
    ),
    action(
        "Khôi phục",
        SETTING,
        "ms-settings:recovery",
        "recovery reset khoi phuc bios uefi",
    ),
    action(
        "Thông tin máy",
        SETTING,
        "ms-settings:about",
        "about cau hinh ten may specs",
    ),
    action(
        "Chế độ trò chơi",
        SETTING,
        "ms-settings:gaming-gamemode",
        "game mode tro choi",
    ),
    action(
        "Trình quản lý tác vụ",
        TOOL,
        "taskmgr.exe",
        "task manager quan ly tac vu tien trinh",
    ),
    action(
        "Quản lý thiết bị",
        TOOL,
        "devmgmt.msc",
        "device manager driver thiet bi",
    ),
    action(
        "Quản lý đĩa",
        TOOL,
        "diskmgmt.msc",
        "disk management phan vung o dia partition",
    ),
    action("Dịch vụ", TOOL, "services.msc", "services dich vu"),
    action(
        "Trình xem sự kiện",
        TOOL,
        "eventvwr.msc",
        "event viewer log nhat ky loi",
    ),
    action(
        "Bộ lập lịch tác vụ",
        TOOL,
        "taskschd.msc",
        "task scheduler lap lich",
    ),
    action(
        "Trình chỉnh sửa Registry",
        TOOL,
        "regedit.exe",
        "registry regedit",
    ),
    action(
        "Control Panel",
        TOOL,
        "control.exe",
        "control panel bang dieu khien",
    ),
    action(
        "Chương trình và tính năng",
        TOOL,
        "appwiz.cpl",
        "programs features go cai dat",
    ),
    action(
        "Kết nối mạng",
        TOOL,
        "ncpa.cpl",
        "network connections adapter card mang",
    ),
    action(
        "Thông tin hệ thống",
        TOOL,
        "msinfo32.exe",
        "system information msinfo cau hinh",
    ),
    action(
        "Giám sát tài nguyên",
        TOOL,
        "resmon.exe",
        "resource monitor cpu ram tai nguyen",
    ),
];

pub fn candidates(lang: Language) -> Vec<Candidate> {
    let text = strings(lang);
    ACTIONS
        .iter()
        .map(|action| {
            let group = match action.group {
                SYSTEM => text.group_system,
                SETTING => text.group_settings,
                _ => text.group_tools,
            };
            Candidate {
                name: action_name(lang, action.target)
                    .unwrap_or(action.name)
                    .to_owned(),
                detail: group.to_owned(),
                kind: Kind::Action,
                target: OsString::from(action.target),
                shell_item: None,
                keywords: action.keywords,
            }
        })
        .collect()
}

pub fn icon_path(target: &str) -> Option<String> {
    if target.starts_with(COMMAND_PREFIX) || target == "ms-screenclip:" {
        return None;
    }
    if target == "shell:RecycleBinFolder" {
        return Some("::{645FF040-5081-101B-9F08-00AA002F954E}".to_owned());
    }
    if target.starts_with("ms-settings:") || target.ends_with(':') {
        return Some(SETTINGS_ICON.to_owned());
    }
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    let in_windows = std::path::Path::new(&windows).join(target);
    if in_windows.exists() {
        return Some(in_windows.display().to_string());
    }
    Some(
        std::path::Path::new(&windows)
            .join("System32")
            .join(target)
            .display()
            .to_string(),
    )
}

fn confirm(hwnd: HWND, text: &str) -> bool {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(text).as_ptr(),
            wide("Gonavo").as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND,
        ) == IDYES
    }
}

fn shell(hwnd: HWND, file: &str, parameters: &str) -> bool {
    if crate::pipe::process_elevated().unwrap_or(false)
        && crate::shell::execute_unelevated(
            std::ffi::OsStr::new(file),
            std::ffi::OsStr::new(parameters),
            None,
            "open",
            SW_SHOWNORMAL,
        )
    {
        return true;
    }
    let file = wide(file);
    let parameters = wide(parameters);
    let open = wide("open");
    let result = unsafe {
        ShellExecuteW(
            hwnd,
            open.as_ptr(),
            file.as_ptr(),
            if parameters.len() > 1 {
                parameters.as_ptr()
            } else {
                null()
            },
            null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

fn needs_confirmation(command: &str, confirm_actions: bool) -> bool {
    confirm_actions && matches!(command, "restart" | "shutdown" | "signout")
}

fn empty_bin_flags(confirm_actions: bool) -> u32 {
    if confirm_actions {
        0
    } else {
        SHERB_NOCONFIRMATION
    }
}

pub fn run(hwnd: HWND, target: &str, lang: Language, confirm_actions: bool) -> bool {
    let Some(command) = target.strip_prefix(COMMAND_PREFIX) else {
        return shell(hwnd, target, "");
    };
    let text = strings(lang);
    let allowed =
        |prompt: &str| !needs_confirmation(command, confirm_actions) || confirm(hwnd, prompt);
    match command {
        "lock" => unsafe { LockWorkStation() != 0 },
        "sleep" => unsafe { SetSuspendState(false, false, false) },
        "restart" => !allowed(text.confirm_restart) || shell(hwnd, "shutdown.exe", "/r /t 0"),
        "shutdown" => !allowed(text.confirm_shutdown) || shell(hwnd, "shutdown.exe", "/s /t 0"),
        "signout" => !allowed(text.confirm_signout) || shell(hwnd, "shutdown.exe", "/l"),
        "empty-bin" => {
            unsafe { SHEmptyRecycleBinW(null_mut(), null(), empty_bin_flags(confirm_actions)) };
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_has_a_unique_target_and_runnable_command() {
        let mut seen = std::collections::HashSet::new();
        for action in ACTIONS {
            assert!(seen.insert(action.target), "{}", action.target);
            if let Some(command) = action.target.strip_prefix(COMMAND_PREFIX) {
                assert!(matches!(
                    command,
                    "lock" | "sleep" | "restart" | "shutdown" | "signout" | "empty-bin"
                ));
            }
        }
    }

    #[test]
    fn finds_settings_by_vietnamese_name_or_keyword() {
        let actions = candidates(Language::Vi);
        let names = |query: &str| -> Vec<String> {
            crate::launcher::ranked(query, actions.iter())
                .into_iter()
                .map(|item| item.name)
                .collect()
        };
        assert_eq!(
            names("khoa may").first().map(String::as_str),
            Some("Khóa máy")
        );
        assert!(names("dark mode").contains(&"Màu sắc và chế độ tối".to_owned()));
        assert!(names("bluetooth").contains(&"Bluetooth và thiết bị".to_owned()));
    }

    #[test]
    fn confirmation_toggle_controls_destructive_commands_only() {
        for command in ["restart", "shutdown", "signout"] {
            assert!(needs_confirmation(command, true));
            assert!(!needs_confirmation(command, false));
        }
        for command in ["lock", "sleep", "empty-bin"] {
            assert!(!needs_confirmation(command, true));
            assert!(!needs_confirmation(command, false));
        }
        assert_eq!(empty_bin_flags(true), 0);
        assert_eq!(empty_bin_flags(false), SHERB_NOCONFIRMATION);
    }
}

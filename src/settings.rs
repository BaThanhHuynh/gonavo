use crate::i18n::{Language, LanguageSetting};
use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

pub const DEFAULT_HOTKEY: &str = "Alt+Space";
pub const DEFAULT_GLASS_TINT: u8 = 45;
pub const HOTKEYS: [&str; 5] = [
    "Alt+Space",
    "Ctrl+Space",
    "Alt+Shift+Space",
    "Ctrl+Alt+Space",
    "Ctrl+Shift+Space",
];
pub const LAUNCHER_EXE: &str = "gonavo-launcher.exe";
pub const PORTABLE_MARKER: &str = "gonavo.portable";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Gonavo";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GlassStyle {
    Standard,
    #[default]
    Liquid,
    Light,
    Lite,
}

pub const ALL_GLASS_STYLES: [GlassStyle; 3] =
    [GlassStyle::Liquid, GlassStyle::Standard, GlassStyle::Lite];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThemeMode {
    #[default]
    Auto,
    Dark,
    Light,
}

pub const ALL_THEME_MODES: [ThemeMode; 3] = [ThemeMode::Auto, ThemeMode::Dark, ThemeMode::Light];

impl ThemeMode {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dark" => Self::Dark,
            "light" => Self::Light,
            _ => Self::Auto,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        let text = crate::i18n::strings(lang);
        match self {
            Self::Auto => text.lang_auto,
            Self::Dark => text.theme_dark,
            Self::Light => text.theme_light,
        }
    }

    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::Auto => system_dark,
            Self::Dark => true,
            Self::Light => false,
        }
    }
}

impl GlassStyle {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "standard" | "classic" => Self::Standard,
            "light" => Self::Light,
            "lite" | "solid" | "minimal" => Self::Lite,
            _ => Self::Liquid,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Liquid => "liquid",
            Self::Light => "light",
            Self::Lite => "lite",
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        let text = crate::i18n::strings(lang);
        match self {
            Self::Standard => text.style_standard,
            Self::Liquid => text.style_liquid,
            Self::Light => text.style_light,
            Self::Lite => text.style_lite,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub hotkey: String,
    pub excluded: String,
    pub web_suggestions: bool,
    pub dictionary: bool,
    pub dialog_switch: bool,
    pub update_check: bool,
    pub confirm_actions: bool,
    pub language: LanguageSetting,
    pub theme_mode: ThemeMode,
    pub glass_style: GlassStyle,
    pub glass_tint: u8,
    pub live_glass: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: DEFAULT_HOTKEY.to_owned(),
            excluded: String::new(),
            web_suggestions: true,
            dictionary: true,
            dialog_switch: true,
            update_check: true,
            confirm_actions: true,
            language: LanguageSetting::Auto,
            theme_mode: ThemeMode::Auto,
            glass_style: GlassStyle::Liquid,
            glass_tint: DEFAULT_GLASS_TINT,
            live_glass: false,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        path()
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        let mut has_theme = false;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "hotkey" if crate::launcher::Hotkey::parse(value).is_some() => {
                    settings.hotkey = value.to_owned()
                }
                "excluded" => {
                    settings.excluded = value
                        .chars()
                        .filter(char::is_ascii_alphabetic)
                        .map(|letter| letter.to_ascii_uppercase())
                        .collect()
                }
                "web_suggestions" => {
                    settings.web_suggestions = value != "0" && !value.eq_ignore_ascii_case("false");
                }
                "dictionary" => {
                    settings.dictionary = value != "0" && !value.eq_ignore_ascii_case("false");
                }
                "dialog_switch" => {
                    settings.dialog_switch = value != "0" && !value.eq_ignore_ascii_case("false");
                }
                "update_check" => {
                    settings.update_check = value != "0" && !value.eq_ignore_ascii_case("false");
                }
                "confirm_actions" => {
                    settings.confirm_actions = value != "0" && !value.eq_ignore_ascii_case("false");
                }
                "language" => {
                    settings.language = LanguageSetting::parse(value);
                }
                "theme" => {
                    settings.theme_mode = ThemeMode::parse(value);
                    has_theme = true;
                }
                "glass_style" => {
                    settings.glass_style = GlassStyle::parse(value);
                }
                "glass_tint" => {
                    if let Ok(parsed) = value.parse::<u8>() {
                        settings.glass_tint = parsed.min(100);
                    }
                }
                "live_glass" => {
                    settings.live_glass = value == "1" || value.eq_ignore_ascii_case("true");
                }
                _ => {}
            }
        }
        if settings.glass_style == GlassStyle::Light {
            if !has_theme {
                settings.theme_mode = ThemeMode::Light;
            }
            settings.glass_style = GlassStyle::Liquid;
        }
        settings
    }

    pub fn resolved_language(&self) -> Language {
        self.language.resolve()
    }

    pub fn resolved_dark(&self, system_dark: bool) -> bool {
        if self.glass_style == GlassStyle::Light && self.theme_mode == ThemeMode::Auto {
            return false;
        }
        self.theme_mode.is_dark(system_dark)
    }

    pub fn render(&self) -> String {
        format!(
            "hotkey={}\nexcluded={}\nweb_suggestions={}\ndictionary={}\ndialog_switch={}\nupdate_check={}\nconfirm_actions={}\nlanguage={}\ntheme={}\nglass_style={}\nglass_tint={}\nlive_glass={}\n",
            self.hotkey,
            self.excluded,
            if self.web_suggestions { 1 } else { 0 },
            if self.dictionary { 1 } else { 0 },
            if self.dialog_switch { 1 } else { 0 },
            if self.update_check { 1 } else { 0 },
            if self.confirm_actions { 1 } else { 0 },
            self.language.code(),
            self.theme_mode.code(),
            self.glass_style.code(),
            self.glass_tint.min(100),
            if self.live_glass { 1 } else { 0 }
        )
    }

    pub fn save(&self) -> io::Result<()> {
        let path = path().ok_or_else(|| io::Error::other("Thiếu thư mục APPDATA"))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.render())
    }

    pub fn searches(&self, path: &std::path::Path) -> bool {
        let letter = path
            .to_string_lossy()
            .chars()
            .next()
            .map(|letter| letter.to_ascii_uppercase());
        letter.is_none_or(|letter| !self.excluded.contains(letter))
    }

    pub fn set_feature(&mut self, name: &str, enabled: bool) -> bool {
        let flag = match name {
            "web-suggestions" => &mut self.web_suggestions,
            "dictionary" => &mut self.dictionary,
            "dialog-switch" => &mut self.dialog_switch,
            "update-check" => &mut self.update_check,
            _ => return false,
        };
        *flag = enabled;
        true
    }
}

pub fn is_portable() -> bool {
    env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(PORTABLE_MARKER).is_file()))
        .unwrap_or(false)
}

pub fn data_dir() -> Option<PathBuf> {
    if is_portable() {
        return env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("data")));
    }
    env::var_os("APPDATA")
        .filter(|value| !value.is_empty())
        .map(|root| PathBuf::from(root).join("Gonavo"))
}

pub(crate) fn path() -> Option<PathBuf> {
    data_dir().map(|root| root.join("settings.ini"))
}

pub fn path_key() -> usize {
    path()
        .map(|path| {
            path.to_string_lossy()
                .to_lowercase()
                .bytes()
                .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
                })
        })
        .unwrap_or_default() as usize
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn startup_command() -> io::Result<String> {
    let exe = env::current_exe()?;
    let launcher = if is_portable() {
        exe
    } else {
        exe.with_file_name(LAUNCHER_EXE)
    };
    Ok(format!("\"{}\" --background", launcher.display()))
}

pub fn startup_enabled() -> bool {
    let mut size = 0u32;
    let key = wide(RUN_KEY);
    let value = wide(RUN_VALUE);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        ) == ERROR_SUCCESS
    }
}

pub fn set_startup(enabled: bool) -> io::Result<()> {
    let key = wide(RUN_KEY);
    let value = wide(RUN_VALUE);
    let status = if enabled {
        let command = wide(&startup_command()?);
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        }
    } else {
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) } {
            2 => ERROR_SUCCESS,
            status => status,
        }
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_alt_space_and_all_drives() {
        let settings = Settings::parse("");
        assert_eq!(settings.hotkey, "Alt+Space");
        assert!(settings.searches(std::path::Path::new(r"C:\Windows")));
        assert!(settings.web_suggestions);
        assert!(settings.dialog_switch);
        assert!(settings.update_check);
        assert!(settings.confirm_actions);
        assert_eq!(settings.theme_mode, ThemeMode::Auto);
        assert_eq!(settings.glass_style, GlassStyle::Liquid);
        assert!(!settings.live_glass);
    }

    #[test]
    fn round_trips_and_ignores_invalid_hotkeys() {
        let settings = Settings {
            hotkey: "Ctrl+Space".to_owned(),
            excluded: "EF".to_owned(),
            web_suggestions: false,
            dictionary: false,
            dialog_switch: false,
            update_check: false,
            confirm_actions: false,
            language: LanguageSetting::Fixed(Language::Ja),
            theme_mode: ThemeMode::Dark,
            glass_style: GlassStyle::Liquid,
            glass_tint: 25,
            live_glass: true,
        };
        assert_eq!(Settings::parse(&settings.render()), settings);
        assert_eq!(Settings::parse("glass_tint=0\n").glass_tint, 0);
        assert_eq!(Settings::parse("glass_tint=255\n").glass_tint, 100);
        assert_eq!(
            Settings::parse("glass_tint=bad\n").glass_tint,
            DEFAULT_GLASS_TINT
        );
        assert!(!Settings::parse("live_glass=0\n").live_glass);
        assert_eq!(Settings::parse("hotkey=Space\n").hotkey, "Alt+Space");
        let parsed = Settings::parse(
            "excluded=e, f\nweb_suggestions=0\nconfirm_actions=0\nlanguage=ru\nglass_style=light\n",
        );
        assert!(!parsed.searches(std::path::Path::new(r"e:\data")));
        assert!(parsed.searches(std::path::Path::new(r"D:\data")));
        assert!(!parsed.web_suggestions);
        assert!(parsed.update_check);
        assert!(!parsed.confirm_actions);
        assert!(!Settings::parse("update_check=false\n").update_check);
        assert!(!Settings::parse("confirm_actions=false\n").confirm_actions);
        assert_eq!(parsed.language, LanguageSetting::Fixed(Language::Ru));
        assert_eq!(parsed.theme_mode, ThemeMode::Light);
        assert_eq!(parsed.glass_style, GlassStyle::Liquid);
        assert_eq!(
            Settings::parse("theme=dark\nglass_style=standard\n").theme_mode,
            ThemeMode::Dark
        );
        assert!(!Settings::parse("theme=light\n").resolved_dark(true));
        assert!(Settings::parse("theme=dark\n").resolved_dark(false));
        assert!(Settings::parse("theme=auto\n").resolved_dark(true));
        assert!(!Settings::parse("theme=auto\n").resolved_dark(false));
        assert_eq!(
            Settings::parse("glass_style=lite\n").glass_style,
            GlassStyle::Lite
        );
        assert_eq!(
            Settings::parse("glass_style=standard\n").glass_style,
            GlassStyle::Standard
        );
        assert_eq!(
            Settings::parse("glass_style=unknown\n").glass_style,
            GlassStyle::Liquid
        );
    }

    #[test]
    fn switches_network_features_by_their_command_names() {
        let mut settings = Settings::default();
        assert!(settings.set_feature("web-suggestions", false));
        assert!(settings.set_feature("dictionary", false));
        assert!(settings.set_feature("dialog-switch", false));
        assert!(settings.set_feature("update-check", false));
        assert!(!settings.web_suggestions);
        assert!(!settings.dictionary);
        assert!(!settings.dialog_switch);
        assert!(!settings.update_check);
        assert!(settings.set_feature("dictionary", true));
        assert!(settings.dictionary);
        assert!(settings.set_feature("dialog-switch", true));
        assert!(settings.dialog_switch);
        assert!(settings.set_feature("update-check", true));
        assert!(settings.update_check);
        assert!(!settings.set_feature("web_suggestions", true));
        assert!(!settings.set_feature("telemetry", false));
        assert!(!settings.web_suggestions);
        assert_eq!(
            Settings::parse(&settings.render()),
            Settings {
                web_suggestions: false,
                ..Settings::default()
            }
        );
    }
}

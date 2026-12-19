//! Tray UI language: preference storage (`HKCU\Software\RdpTunnelAgent\Language`), OS language
//! resolution and every localized tray string.
#![cfg_attr(not(windows), allow(dead_code))] // only the Win32 tray consumes these

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    ZhHans,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LangPref {
    System,
    ZhHans,
    En,
}

impl LangPref {
    pub fn as_reg_str(self) -> &'static str {
        match self {
            LangPref::System => "system",
            LangPref::ZhHans => "zh-Hans",
            LangPref::En => "en",
        }
    }

    /// Missing or unknown values fall back to `System`.
    pub fn from_reg_str(s: Option<&str>) -> Self {
        match s {
            Some("zh-Hans") => LangPref::ZhHans,
            Some("en") => LangPref::En,
            _ => LangPref::System,
        }
    }
}

/// Same rule as `client_core::resolve_language`: an OS tag starting with `zh` (any case) → Chinese.
pub fn resolve(pref: LangPref, os_tag: Option<&str>) -> Lang {
    match pref {
        LangPref::ZhHans => Lang::ZhHans,
        LangPref::En => Lang::En,
        LangPref::System => match os_tag {
            Some(tag) if tag.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("zh")) => Lang::ZhHans,
            _ => Lang::En,
        },
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Text {
    Reconnect,
    OpenConfig,
    ViewLogs,
    StartWithWindows,
    Language,
    FollowSystem,
    Exit,
}

/// Language names are shown in their own language regardless of the UI language.
pub const LANG_NAME_ZH_HANS: &str = "简体中文";
pub const LANG_NAME_EN: &str = "English";

pub fn text(key: Text, lang: Lang) -> &'static str {
    match (key, lang) {
        (Text::Reconnect, Lang::En) => "Reconnect Channel",
        (Text::Reconnect, Lang::ZhHans) => "重新连接通道",
        (Text::OpenConfig, Lang::En) => "Open Config (agent.toml)",
        (Text::OpenConfig, Lang::ZhHans) => "打开配置 (agent.toml)",
        (Text::ViewLogs, Lang::En) => "View Logs",
        (Text::ViewLogs, Lang::ZhHans) => "查看日志",
        (Text::StartWithWindows, Lang::En) => "Start with Windows",
        (Text::StartWithWindows, Lang::ZhHans) => "开机启动",
        (Text::Language, Lang::En) => "Language",
        (Text::Language, Lang::ZhHans) => "语言",
        (Text::FollowSystem, Lang::En) => "Follow System",
        (Text::FollowSystem, Lang::ZhHans) => "跟随系统",
        (Text::Exit, Lang::En) => "Exit",
        (Text::Exit, Lang::ZhHans) => "退出",
    }
}

/// Channel state phrase shared by the tooltip and the menu status line.
fn state_text(lang: Lang, connected: bool, streams: usize) -> String {
    match (lang, connected) {
        (Lang::En, true) => {
            let noun = if streams == 1 { "stream" } else { "streams" };
            format!("Connected ({streams} {noun})")
        }
        (Lang::En, false) => "Waiting for RDP".to_string(),
        (Lang::ZhHans, true) => format!("已连接（{streams} 个数据流）"),
        (Lang::ZhHans, false) => "等待 RDP 连接".to_string(),
    }
}

pub fn tooltip(lang: Lang, connected: bool, streams: usize) -> String {
    format!("RDP Tunnel Agent — {}", state_text(lang, connected, streams))
}

pub fn status_line(lang: Lang, connected: bool, streams: usize) -> String {
    let prefix = match lang {
        Lang::En => "Status: ",
        Lang::ZhHans => "状态：",
    };
    format!("{prefix}{}", state_text(lang, connected, streams))
}

#[cfg(windows)]
mod imp {
    use super::{Lang, LangPref, resolve};
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
    };
    use windows::core::{PCWSTR, PWSTR};

    const SUBKEY: &str = "Software\\RdpTunnelAgent\0";
    const VALUE: &str = "Language\0";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// Reads the saved preference; missing, unreadable or unknown values mean `System`.
    pub fn load_pref() -> LangPref {
        let (subkey, value) = (wide(SUBKEY), wide(VALUE));
        let mut buf = [0u16; 32];
        let mut cb = std::mem::size_of_val(&buf) as u32;
        let err = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                PCWSTR(value.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut cb),
            )
        };
        if err.is_err() {
            return LangPref::System;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        LangPref::from_reg_str(String::from_utf16(&buf[..len]).ok().as_deref())
    }

    /// Writes the preference to HKCU (creating the key if needed; no admin rights required).
    pub fn save_pref(pref: LangPref) -> Result<(), String> {
        let (subkey, value) = (wide(SUBKEY), wide(VALUE));
        let data: Vec<u16> = pref.as_reg_str().encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                PCWSTR(value.as_ptr()),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * std::mem::size_of::<u16>()) as u32,
            )
        }
        .ok()
        .map_err(|e| format!("RegSetKeyValueW failed: {e}"))
    }

    /// First entry of the user's preferred UI languages (e.g. `zh-CN`, `en-US`).
    fn os_language() -> Option<String> {
        let (mut count, mut len) = (0u32, 0u32);
        unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len) }.ok()?;
        let mut buf = vec![0u16; len as usize];
        unsafe {
            GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(PWSTR(buf.as_mut_ptr())), &mut len)
        }
        .ok()?;
        let first = buf.split(|&c| c == 0).next()?;
        String::from_utf16(first).ok().filter(|s| !s.is_empty())
    }

    pub fn resolve_current(pref: LangPref) -> Lang {
        match pref {
            LangPref::System => resolve(pref, os_language().as_deref()),
            explicit => resolve(explicit, None),
        }
    }
}

#[cfg(windows)]
pub use imp::{load_pref, resolve_current, save_pref};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_os_tag_and_explicit_choice() {
        assert_eq!(resolve(LangPref::System, Some("zh-CN")), Lang::ZhHans);
        assert_eq!(resolve(LangPref::System, Some("ZH-Hant-TW")), Lang::ZhHans);
        assert_eq!(resolve(LangPref::System, Some("en-US")), Lang::En);
        assert_eq!(resolve(LangPref::System, Some("z")), Lang::En);
        assert_eq!(resolve(LangPref::System, None), Lang::En);
        assert_eq!(resolve(LangPref::En, Some("zh-CN")), Lang::En);
        assert_eq!(resolve(LangPref::ZhHans, Some("en-US")), Lang::ZhHans);
    }

    #[test]
    fn registry_value_round_trips_and_unknown_means_system() {
        for pref in [LangPref::System, LangPref::ZhHans, LangPref::En] {
            assert_eq!(LangPref::from_reg_str(Some(pref.as_reg_str())), pref);
        }
        assert_eq!(LangPref::from_reg_str(Some("fr")), LangPref::System);
        assert_eq!(LangPref::from_reg_str(None), LangPref::System);
    }
}

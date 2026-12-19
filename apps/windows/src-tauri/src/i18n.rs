use client_core::{UiLanguage, resolve_language};

/// First entry of the user's preferred UI languages, e.g. `zh-CN`.
#[cfg(windows)]
fn os_language() -> Option<String> {
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    let (mut count, mut len) = (0u32, 0u32);
    unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len) }.ok()?;
    let mut buf = vec![0u16; len as usize];
    unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            Some(windows::core::PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    }
    .ok()?;
    // The buffer is a NUL-separated list; the first entry is the most preferred.
    let first = buf.split(|&c| c == 0).next()?;
    (!first.is_empty()).then(|| String::from_utf16_lossy(first))
}

#[cfg(not(windows))]
fn os_language() -> Option<String> {
    None
}

/// Resolves a preference to `ZhHans` or `En`; `System` consults the OS language.
pub fn resolve(pref: UiLanguage) -> UiLanguage {
    resolve_language(pref, os_language().as_deref())
}

/// Tray menu labels: (show console, disconnect all, quit).
pub fn tray_labels(lang: UiLanguage) -> (&'static str, &'static str, &'static str) {
    match lang {
        UiLanguage::ZhHans => ("打开管理控制台", "全部断开", "退出"),
        _ => ("Open Management Console", "Disconnect All", "Quit"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_labels_cover_both_languages() {
        assert_eq!(tray_labels(UiLanguage::ZhHans), ("打开管理控制台", "全部断开", "退出"));
        assert_eq!(
            tray_labels(UiLanguage::En),
            ("Open Management Console", "Disconnect All", "Quit")
        );
        assert_eq!(tray_labels(resolve(UiLanguage::ZhHans)), tray_labels(UiLanguage::ZhHans));
        assert_eq!(tray_labels(resolve(UiLanguage::En)), tray_labels(UiLanguage::En));
    }
}

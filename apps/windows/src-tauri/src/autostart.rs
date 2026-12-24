//! Launch at login through the per-user `Run` registry key (no admin rights needed).

/// Passed by the login entry: start in the tray without showing the window.
pub const BACKGROUND_ARG: &str = "--background";

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };
    use windows::core::{PCWSTR, w};

    const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const VALUE: PCWSTR = w!("RdpTunnelDesktop");

    fn command() -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(format!("\"{}\" {}", exe.display(), super::BACKGROUND_ARG))
    }

    /// True only if the entry starts this executable, so a moved exe reads as off and can be re-enabled.
    // shortcut: an entry disabled in Task Manager still reads as on; read StartupApproved\Run if users hit this.
    pub fn is_enabled() -> bool {
        let Ok(expected) = command() else { return false };
        // A longer value cannot match and fails with ERROR_MORE_DATA.
        let mut buf = vec![0u16; expected.encode_utf16().count() + 1];
        let mut bytes = (buf.len() * 2) as u32;
        let res = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                VALUE,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        res.is_ok() && String::from_utf16_lossy(&buf[..len]).eq_ignore_ascii_case(&expected)
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        let res = if enabled {
            let wide: Vec<u16> = command()?.encode_utf16().chain([0]).collect();
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN_KEY,
                    VALUE,
                    REG_SZ.0,
                    Some(wide.as_ptr().cast()),
                    (wide.len() * 2) as u32,
                )
            }
        } else {
            match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE) } {
                ERROR_FILE_NOT_FOUND => return Ok(()),
                res => res,
            }
        };
        res.ok().map_err(|e| e.to_string())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_enabled() -> bool {
        false
    }

    pub fn set(_enabled: bool) -> Result<(), String> {
        Err("only supported on Windows".into())
    }
}

pub use imp::{is_enabled, set};

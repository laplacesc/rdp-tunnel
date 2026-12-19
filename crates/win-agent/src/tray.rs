//! Native Win32 notification-area tray icon, popup context menu & WTS session listener.
//! Uses raw Win32 APIs (Shell_NotifyIconW, CreatePopupMenu, TrackPopupMenuEx, ShellExecuteW,
//! WTSRegisterSessionNotification) so `win-agent.exe` stays tiny with zero GUI framework deps.

use crate::i18n::{self, Lang};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};

/// Shared runtime status displayed in the tray tooltip and context menu header.
pub struct AgentStatus {
    connected: AtomicBool,
    active_streams: AtomicUsize,
    hwnd: AtomicIsize,
}

impl AgentStatus {
    pub fn new() -> Self {
        Self {
            connected: AtomicBool::new(false),
            active_streams: AtomicUsize::new(0),
            hwnd: AtomicIsize::new(0),
        }
    }

    pub fn set_connected(&self, connected: bool) {
        let prev = self.connected.swap(connected, Ordering::SeqCst);
        let prev_streams = if !connected {
            self.active_streams.swap(0, Ordering::SeqCst)
        } else {
            self.active_streams.load(Ordering::SeqCst)
        };
        if prev != connected || (!connected && prev_streams != 0) {
            self.notify_tray();
        }
    }

    pub fn set_active_streams(&self, count: usize) {
        let prev = self.active_streams.swap(count, Ordering::SeqCst);
        if prev != count {
            self.notify_tray();
        }
    }

    pub fn snapshot(&self) -> (bool, usize) {
        (
            self.connected.load(Ordering::SeqCst),
            self.active_streams.load(Ordering::SeqCst),
        )
    }

    pub fn tooltip_text(&self, lang: Lang) -> String {
        let (connected, streams) = self.snapshot();
        i18n::tooltip(lang, connected, streams)
    }

    pub fn menu_status_text(&self, lang: Lang) -> String {
        let (connected, streams) = self.snapshot();
        i18n::status_line(lang, connected, streams)
    }

    #[cfg(windows)]
    fn set_hwnd(&self, raw: isize) {
        self.hwnd.store(raw, Ordering::SeqCst);
    }

    #[cfg(windows)]
    fn notify_tray(&self) {
        let raw = self.hwnd.load(Ordering::SeqCst);
        if raw != 0 {
            imp::post_status_update(raw);
        }
    }

    #[cfg(not(windows))]
    fn notify_tray(&self) {}
}

pub struct TrayConfig {
    pub config_path: PathBuf,
    pub log_path: PathBuf,
    pub status: Arc<AgentStatus>,
}

const TRAY_ICON_SIZE: usize = 32;

fn in_rounded_rect(x: f32, y: f32, min: f32, max: f32, r: f32) -> bool {
    if x < min || x > max || y < min || y > max {
        return false;
    }
    let cx = if x < min + r {
        min + r
    } else if x > max - r {
        max - r
    } else {
        return true;
    };
    let cy = if y < min + r {
        min + r
    } else if y > max - r {
        max - r
    } else {
        return true;
    };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= r * r
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    ((a as f32) + ((b as f32) - (a as f32)) * t.clamp(0.0, 1.0)).round() as u8
}

/// Renders a 32x32 BGRA tray icon matching `design/app-icon.svg` (machined graphite squircle,
/// concentric tunnel arches, System Blue bidirectional conduit, and top-right status dot).
fn render_tray_icon_bgra(status_dot: (u8, u8, u8)) -> [u8; TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4] {
    let mut pixels = [0u8; TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4];
    for y in 0..TRAY_ICON_SIZE {
        for x in 0..TRAY_ICON_SIZE {
            let idx = (y * TRAY_ICON_SIZE + x) * 4;
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            if !in_rounded_rect(px, py, 1.5, 30.5, 7.0) {
                continue;
            }

            let t_y = ((py - 1.5) / 29.0).clamp(0.0, 1.0);
            // Machined graphite base (#2c2c2e -> #1c1c1e) + concentric tunnel arches
            let (mut r, mut g, mut b) = if in_rounded_rect(px, py, 11.0, 21.0, 2.5) {
                (14u8, 14u8, 16u8) // Deep obsidian cavity
            } else if in_rounded_rect(px, py, 8.0, 24.0, 3.8) {
                (lerp_u8(48, 28, t_y), lerp_u8(48, 28, t_y), lerp_u8(51, 30, t_y))
            } else if in_rounded_rect(px, py, 4.8, 27.2, 5.2) {
                (lerp_u8(58, 36, t_y), lerp_u8(58, 36, t_y), lerp_u8(60, 38, t_y))
            } else {
                (lerp_u8(46, 28, t_y), lerp_u8(46, 28, t_y), lerp_u8(48, 30, t_y))
            };

            // Subtle top specular rim
            if !in_rounded_rect(px, py, 2.5, 29.5, 6.2) && py < 12.0 {
                r = r.saturating_add(16);
                g = g.saturating_add(16);
                b = b.saturating_add(18);
            }

            // System Blue bidirectional conduit pill (#0a84ff -> #409cff)
            let pill_half_h = 2.8_f32;
            let pill_left_cx = 8.3_f32;
            let pill_right_cx = 23.7_f32;
            let clamped_px = px.clamp(pill_left_cx, pill_right_cx);
            let pill_dx = px - clamped_px;
            let pill_dy = py - 16.0;
            if pill_dx * pill_dx + pill_dy * pill_dy <= pill_half_h * pill_half_h {
                let t_x = 1.0 - (((px - 16.0).abs()) / 10.5).clamp(0.0, 1.0);
                r = lerp_u8(10, 64, t_x);
                g = lerp_u8(132, 156, t_x);
                b = 255;

                // White center node + opposing arrowhead accents
                let dx_c = px - 16.0;
                let dy_c = py - 16.0;
                let center_node = dx_c * dx_c + dy_c * dy_c <= 1.25 * 1.25;
                let left_arrow = (7.2..=9.2).contains(&px) && (py - 16.0).abs() <= (px - 7.0) * 0.85;
                let right_arrow = (22.8..=24.8).contains(&px) && (py - 16.0).abs() <= (25.0 - px) * 0.85;
                if center_node || left_arrow || right_arrow {
                    r = 255;
                    g = 255;
                    b = 255;
                }
            }

            // Top-right live endpoint status dot matching design/app-icon.svg (748, 276)
            let dx_d = px - 23.5;
            let dy_d = py - 8.5;
            let dist2 = dx_d * dx_d + dy_d * dy_d;
            if dist2 <= 2.6 * 2.6 {
                r = status_dot.0;
                g = status_dot.1;
                b = status_dot.2;
            } else if dist2 <= 3.8 * 3.8 {
                r = 28;
                g = 28;
                b = 30;
            }

            // DIB 32-bit BI_RGB layout is BGRA
            pixels[idx] = b;
            pixels[idx + 1] = g;
            pixels[idx + 2] = r;
            pixels[idx + 3] = 255;
        }
    }
    pixels
}

#[cfg(windows)]
mod imp {
    use super::{AgentStatus, TRAY_ICON_SIZE, TrayConfig};
    use crate::i18n::{self, Lang, LangPref, Text};
    use std::ffi::c_void;
    use std::path::Path;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::thread::JoinHandle;
    use tokio::sync::watch;
    use tracing::{info, warn};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
        DeleteObject, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
    };
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        Shell_NotifyIconW, ShellExecuteW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos,
        GetMessageW, GetWindowLongPtrW, HICON, HMENU, ICONINFO, IDI_APPLICATION, LoadIconW,
        MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MFT_RADIOCHECK,
        MENU_ITEM_FLAGS, PostMessageW,
        PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SW_SHOWNORMAL,
        SetForegroundWindow, SetWindowLongPtrW, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
        TrackPopupMenuEx, TranslateMessage, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY,
        WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::PCWSTR;

    const WM_TRAY_ICON: u32 = WM_APP + 1;
    const WM_APP_UPDATE_STATUS: u32 = WM_APP + 2;
    const WTS_REMOTE_CONNECT: usize = 0x3;
    const WTS_REMOTE_DISCONNECT: usize = 0x4;

    const IDM_STATUS: usize = 1000;
    const IDM_RECONNECT: usize = 1001;
    const IDM_OPEN_CONFIG: usize = 1002;
    const IDM_VIEW_LOGS: usize = 1003;
    const IDM_AUTOSTART: usize = 1004;
    const IDM_EXIT: usize = 1005;
    const IDM_LANG_SYSTEM: usize = 1006;
    const IDM_LANG_ZH_HANS: usize = 1007;
    const IDM_LANG_EN: usize = 1008;

    pub fn post_status_update(raw_hwnd: isize) {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(raw_hwnd as *mut c_void)),
                WM_APP_UPDATE_STATUS,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }

    pub struct TrayHandle {
        hwnd: Arc<AtomicIsize>,
        thread: Option<JoinHandle<()>>,
    }

    impl TrayHandle {
        pub fn close(&mut self) {
            let raw = self.hwnd.swap(0, Ordering::SeqCst);
            if raw != 0 {
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(raw as *mut c_void)),
                        WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
    }

    impl Drop for TrayHandle {
        fn drop(&mut self) {
            self.close();
        }
    }

    pub struct TraySignals {
        pub reconnect_rx: watch::Receiver<u64>,
        pub shutdown_rx: watch::Receiver<bool>,
        pub handle: TrayHandle,
    }

    struct TrayState {
        status: Arc<AgentStatus>,
        config_path: PathBuf,
        log_path: PathBuf,
        reconnect_tx: watch::Sender<u64>,
        shutdown_tx: watch::Sender<bool>,
        reconnect_seq: u64,
        icon_waiting: HICON,
        icon_connected: HICON,
        taskbar_created_msg: u32,
        nid: NOTIFYICONDATAW,
        lang_pref: LangPref,
        lang: Lang,
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Generates a crisp 32x32 RGBA tray icon matching `design/app-icon.svg`.
    unsafe fn create_badge_icon(status_dot: (u8, u8, u8)) -> HICON {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: TRAY_ICON_SIZE as i32,
                biHeight: -(TRAY_ICON_SIZE as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(hbm_color) =
            (unsafe { CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) })
        else {
            return unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() };
        };

        if !bits.is_null() {
            let rendered = super::render_tray_icon_bgra(status_dot);
            let pixels = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, rendered.len()) };
            pixels.copy_from_slice(&rendered);
        }

        let hbm_mask =
            unsafe { CreateBitmap(TRAY_ICON_SIZE as i32, TRAY_ICON_SIZE as i32, 1, 1, None) };
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = unsafe { CreateIconIndirect(&ii) }
            .unwrap_or_else(|_| unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() });

        unsafe {
            let _ = DeleteObject(HGDIOBJ(hbm_color.0));
            let _ = DeleteObject(HGDIOBJ(hbm_mask.0));
        }
        icon
    }

    unsafe fn update_tray_icon(state: &mut TrayState, modify: bool) {
        let (connected, _) = state.status.snapshot();
        state.nid.hIcon = if connected {
            state.icon_connected
        } else {
            state.icon_waiting
        };
        state.nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;

        let tip_str = state.status.tooltip_text(state.lang);
        let tip: Vec<u16> = tip_str.encode_utf16().collect();
        state.nid.szTip.fill(0);
        let copy_len = tip.len().min(state.nid.szTip.len() - 1);
        state.nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

        let action = if modify { NIM_MODIFY } else { NIM_ADD };
        let _ = unsafe { Shell_NotifyIconW(action, &state.nid) };
    }

    fn open_path_in_shell(path: &Path) {
        let open_w = to_wide("open");
        let path_str = path.to_string_lossy();
        let path_w = to_wide(&path_str);
        let hinst = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(open_w.as_ptr()),
                PCWSTR(path_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW returns > 32 on success; <= 32 (e.g. SE_ERR_NOASSOC = 31) falls back to Notepad.
        if (hinst.0 as isize) <= 32 {
            let notepad_w = to_wide("notepad.exe");
            let quoted_w = to_wide(&format!("\"{path_str}\""));
            let _ = unsafe {
                ShellExecuteW(
                    None,
                    PCWSTR(open_w.as_ptr()),
                    PCWSTR(notepad_w.as_ptr()),
                    PCWSTR(quoted_w.as_ptr()),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
            };
        }
    }

    unsafe fn show_context_menu(hwnd: HWND, state: &mut TrayState) {
        let Ok(hmenu) = (unsafe { CreatePopupMenu() }) else {
            return;
        };

        let Ok(lang_menu) = (unsafe { CreatePopupMenu() }) else {
            let _ = unsafe { DestroyMenu(hmenu) };
            return;
        };

        let lang = state.lang;
        let status_w = to_wide(&state.status.menu_status_text(lang));
        let reconnect_w = to_wide(i18n::text(Text::Reconnect, lang));
        let config_w = to_wide(i18n::text(Text::OpenConfig, lang));
        let logs_w = to_wide(i18n::text(Text::ViewLogs, lang));
        let autostart_w = to_wide(i18n::text(Text::StartWithWindows, lang));
        let language_w = to_wide(i18n::text(Text::Language, lang));
        let follow_system_w = to_wide(i18n::text(Text::FollowSystem, lang));
        let zh_hans_w = to_wide(i18n::LANG_NAME_ZH_HANS);
        let en_w = to_wide(i18n::LANG_NAME_EN);
        let exit_w = to_wide(i18n::text(Text::Exit, lang));

        let autostart_on = crate::wts::is_hkcu_autorun_enabled();
        let autostart_flags = MF_STRING | if autostart_on { MF_CHECKED } else { MF_UNCHECKED };
        let radio_flags = |pref: LangPref| {
            MF_STRING
                | MENU_ITEM_FLAGS(MFT_RADIOCHECK.0)
                | if state.lang_pref == pref { MF_CHECKED } else { MF_UNCHECKED }
        };

        unsafe {
            let _ = AppendMenuW(hmenu, MF_STRING | MF_GRAYED, IDM_STATUS, PCWSTR(status_w.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(hmenu, MF_STRING, IDM_RECONNECT, PCWSTR(reconnect_w.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_STRING, IDM_OPEN_CONFIG, PCWSTR(config_w.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_STRING, IDM_VIEW_LOGS, PCWSTR(logs_w.as_ptr()));
            let _ = AppendMenuW(hmenu, autostart_flags, IDM_AUTOSTART, PCWSTR(autostart_w.as_ptr()));
            let _ = AppendMenuW(lang_menu, radio_flags(LangPref::System), IDM_LANG_SYSTEM, PCWSTR(follow_system_w.as_ptr()));
            let _ = AppendMenuW(lang_menu, radio_flags(LangPref::ZhHans), IDM_LANG_ZH_HANS, PCWSTR(zh_hans_w.as_ptr()));
            let _ = AppendMenuW(lang_menu, radio_flags(LangPref::En), IDM_LANG_EN, PCWSTR(en_w.as_ptr()));
            // The parent menu owns the submenu after this call; DestroyMenu(hmenu) frees both.
            let _ = AppendMenuW(hmenu, MF_STRING | MF_POPUP, lang_menu.0 as usize, PCWSTR(language_w.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(hmenu, MF_STRING, IDM_EXIT, PCWSTR(exit_w.as_ptr()));

            let _ = SetForegroundWindow(hwnd);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            let cmd = TrackPopupMenuEx(
                hmenu,
                (TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD).0,
                pt.x,
                pt.y,
                hwnd,
                None,
            )
            .0 as usize;

            // Required per MSDN so clicking outside the menu dismisses it reliably.
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(hmenu);

            match cmd {
                IDM_RECONNECT => {
                    info!("tray menu: Reconnect Channel selected");
                    state.reconnect_seq += 1;
                    let _ = state.reconnect_tx.send(state.reconnect_seq);
                }
                IDM_OPEN_CONFIG => {
                    if let Err(err) = crate::policy::ensure_default_config_file(&state.config_path) {
                        warn!(%err, path = %state.config_path.display(), "failed to prepare default config file");
                    } else {
                        open_path_in_shell(&state.config_path);
                    }
                }
                IDM_VIEW_LOGS => {
                    if !state.log_path.exists() {
                        if let Some(parent) = state.log_path.parent() {
                            if !parent.as_os_str().is_empty() {
                                let _ = std::fs::create_dir_all(parent);
                            }
                        }
                        let _ = std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(&state.log_path);
                    }
                    open_path_in_shell(&state.log_path);
                }
                IDM_AUTOSTART => {
                    let enable = !autostart_on;
                    let exe = std::env::current_exe()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|_| "win-agent.exe".to_string());
                    match crate::wts::set_hkcu_autorun(enable, &exe) {
                        Ok(()) => info!(enabled = enable, "updated HKCU Run autostart from tray"),
                        Err(err) => warn!(%err, "failed to toggle HKCU Run autostart from tray"),
                    }
                }
                IDM_LANG_SYSTEM | IDM_LANG_ZH_HANS | IDM_LANG_EN => {
                    let pref = match cmd {
                        IDM_LANG_ZH_HANS => LangPref::ZhHans,
                        IDM_LANG_EN => LangPref::En,
                        _ => LangPref::System,
                    };
                    if let Err(err) = i18n::save_pref(pref) {
                        warn!(%err, "failed to persist tray language preference");
                    }
                    state.lang_pref = pref;
                    state.lang = i18n::resolve_current(pref);
                    info!(language = pref.as_reg_str(), "tray language changed");
                    update_tray_icon(state, true);
                }
                IDM_EXIT => {
                    info!("tray menu: Exit selected");
                    let _ = state.shutdown_tx.send(true);
                    PostQuitMessage(0);
                }
                _ => {}
            }
        }
    }

    pub fn spawn_tray_and_session_listener(cfg: TrayConfig) -> TraySignals {
        let (reconnect_tx, reconnect_rx) = watch::channel(0u64);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let hwnd_slot = Arc::new(AtomicIsize::new(0));
        let hwnd_slot_bg = Arc::clone(&hwnd_slot);

        let thread = std::thread::Builder::new()
            .name("win-tray".into())
            .spawn(move || unsafe {
                let hinstance = match GetModuleHandleW(None) {
                    Ok(h) => h,
                    Err(e) => {
                        warn!(%e, "GetModuleHandleW failed; skipping Win32 tray");
                        return;
                    }
                };
                let class_name = to_wide("RdpTunnelWinAgentMsgWindow");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: hinstance.into(),
                    lpszClassName: PCWSTR(class_name.as_ptr()),
                    ..Default::default()
                };
                RegisterClassW(&wc);

                let Ok(hwnd) = CreateWindowExW(
                    Default::default(),
                    PCWSTR(class_name.as_ptr()),
                    PCWSTR(class_name.as_ptr()),
                    WS_OVERLAPPEDWINDOW,
                    0,
                    0,
                    0,
                    0,
                    None,
                    Some(HMENU::default()),
                    Some(hinstance.into()),
                    None,
                ) else {
                    warn!("CreateWindowExW failed; skipping Win32 tray");
                    return;
                };

                let taskbar_msg_w = to_wide("TaskbarCreated");
                let taskbar_created_msg = RegisterWindowMessageW(PCWSTR(taskbar_msg_w.as_ptr()));
                let icon_waiting = create_badge_icon((255, 159, 10)); // System Orange (#ff9f0a)
                let icon_connected = create_badge_icon((48, 209, 88)); // System Green (#30d158)

                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: 1,
                    uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    uCallbackMessage: WM_TRAY_ICON,
                    hIcon: icon_waiting,
                    ..Default::default()
                };

                let lang_pref = i18n::load_pref();
                let status_ref = Arc::clone(&cfg.status);
                let mut state = Box::new(TrayState {
                    status: cfg.status,
                    config_path: cfg.config_path,
                    log_path: cfg.log_path,
                    reconnect_tx,
                    shutdown_tx,
                    reconnect_seq: 0,
                    icon_waiting,
                    icon_connected,
                    taskbar_created_msg,
                    nid,
                    lang_pref,
                    lang: i18n::resolve_current(lang_pref),
                });

                let state_ptr = (&mut *state) as *mut TrayState as isize;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);

                let raw_hwnd = hwnd.0 as isize;
                hwnd_slot_bg.store(raw_hwnd, Ordering::SeqCst);
                status_ref.set_hwnd(raw_hwnd);

                let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
                update_tray_icon(&mut state, false);

                info!("Win32 tray icon and WTS session notification listener active");

                let mut msg = Default::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                status_ref.set_hwnd(0);
                hwnd_slot_bg.store(0, Ordering::SeqCst);
                let _ = Shell_NotifyIconW(NIM_DELETE, &state.nid);
                let _ = WTSUnRegisterSessionNotification(hwnd);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = DestroyIcon(state.icon_waiting);
                let _ = DestroyIcon(state.icon_connected);
                let _ = DestroyWindow(hwnd);
                drop(state);
            })
            .ok();

        TraySignals {
            reconnect_rx,
            shutdown_rx,
            handle: TrayHandle {
                hwnd: hwnd_slot,
                thread,
            },
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut TrayState;
        if let Some(state) = unsafe { state_ptr.as_mut() } {
            if msg != 0 && msg == state.taskbar_created_msg {
                unsafe { update_tray_icon(state, false) };
                return LRESULT(0);
            }
            match msg {
                WM_WTSSESSION_CHANGE => {
                    if wparam.0 == WTS_REMOTE_CONNECT || wparam.0 == WTS_REMOTE_DISCONNECT {
                        state.reconnect_seq += 1;
                        let _ = state.reconnect_tx.send(state.reconnect_seq);
                    }
                    return LRESULT(0);
                }
                WM_APP_UPDATE_STATUS => {
                    unsafe { update_tray_icon(state, true) };
                    return LRESULT(0);
                }
                WM_TRAY_ICON => {
                    let event = (lparam.0 as u32) & 0xFFFF;
                    if event == WM_RBUTTONUP || event == WM_CONTEXTMENU || event == WM_LBUTTONUP {
                        unsafe { show_context_menu(hwnd, state) };
                    }
                    return LRESULT(0);
                }
                WM_CLOSE => {
                    let _ = unsafe { DestroyWindow(hwnd) };
                    return LRESULT(0);
                }
                WM_DESTROY => {
                    unsafe { PostQuitMessage(0) };
                    return LRESULT(0);
                }
                _ => {}
            }
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayConfig;
    use tokio::sync::watch;

    pub struct TrayHandle;

    impl TrayHandle {
        pub fn close(&mut self) {}
    }

    pub struct TraySignals {
        pub reconnect_rx: watch::Receiver<u64>,
        pub shutdown_rx: watch::Receiver<bool>,
        pub handle: TrayHandle,
    }

    pub fn spawn_tray_and_session_listener(_cfg: TrayConfig) -> TraySignals {
        let (_r_tx, reconnect_rx) = watch::channel(0u64);
        let (_s_tx, shutdown_rx) = watch::channel(false);
        TraySignals {
            reconnect_rx,
            shutdown_rx,
            handle: TrayHandle,
        }
    }
}

pub use imp::spawn_tray_and_session_listener;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_status_transitions_and_formatting() {
        let (en, zh) = (Lang::En, Lang::ZhHans);
        let status = AgentStatus::new();
        assert_eq!(status.snapshot(), (false, 0));
        assert_eq!(status.tooltip_text(en), "RDP Tunnel Agent — Waiting for RDP");
        assert_eq!(status.menu_status_text(en), "Status: Waiting for RDP");
        assert_eq!(status.tooltip_text(zh), "RDP Tunnel Agent — 等待 RDP 连接");
        assert_eq!(status.menu_status_text(zh), "状态：等待 RDP 连接");

        status.set_connected(true);
        assert_eq!(
            status.tooltip_text(en),
            "RDP Tunnel Agent — Connected (0 streams)"
        );
        assert_eq!(status.menu_status_text(en), "Status: Connected (0 streams)");

        status.set_active_streams(1);
        assert_eq!(
            status.tooltip_text(en),
            "RDP Tunnel Agent — Connected (1 stream)"
        );
        assert_eq!(status.menu_status_text(en), "Status: Connected (1 stream)");
        assert_eq!(status.tooltip_text(zh), "RDP Tunnel Agent — 已连接（1 个数据流）");
        assert_eq!(status.menu_status_text(zh), "状态：已连接（1 个数据流）");

        status.set_active_streams(4);
        assert_eq!(
            status.tooltip_text(en),
            "RDP Tunnel Agent — Connected (4 streams)"
        );
        assert_eq!(status.menu_status_text(zh), "状态：已连接（4 个数据流）");
        // NOTIFYICONDATAW.szTip holds 128 UTF-16 units including the terminator.
        assert!(status.tooltip_text(zh).encode_utf16().count() < 128);

        // Disconnecting clears active stream count automatically
        status.set_connected(false);
        assert_eq!(status.snapshot(), (false, 0));
        assert_eq!(status.tooltip_text(en), "RDP Tunnel Agent — Waiting for RDP");
    }

    #[test]
    fn tray_icon_renders_squircle_conduit_and_status_dot() {
        let waiting = render_tray_icon_bgra((255, 159, 10));
        let connected = render_tray_icon_bgra((48, 209, 88));
        // Outer transparent corner (0, 0)
        assert_eq!(&waiting[0..4], &[0, 0, 0, 0]);
        // Center conduit node (15, 15) is white
        let center_idx = (15 * TRAY_ICON_SIZE + 15) * 4;
        assert_eq!(&connected[center_idx..center_idx + 4], &[255, 255, 255, 255]);
        // Top-right status dot (23, 8) reflects waiting amber vs connected green in BGRA
        let dot_idx = (8 * TRAY_ICON_SIZE + 23) * 4;
        assert_eq!(&waiting[dot_idx..dot_idx + 4], &[10, 159, 255, 255]);
        assert_eq!(&connected[dot_idx..dot_idx + 4], &[88, 209, 48, 255]);
    }
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod i18n;

use client_core::config::{ForwardRule, HostProfile, default_config_path};
use client_core::manager::TunnelManager;
use client_core::telemetry::{HostTelemetry, LogEntry};
use client_core::update::{ReleaseInfo, UpdateError};
use client_core::{UiLanguage, UiTheme};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, Theme, WebviewWindow, WindowEvent};

const TRAY_ID: &str = "main";

struct AppState {
    manager: Arc<TunnelManager>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UiPrefs {
    language: UiLanguage,
    theme: UiTheme,
    resolved_language: UiLanguage,
}

fn ui_prefs(manager: &TunnelManager) -> UiPrefs {
    let (language, theme) = manager.get_ui_prefs();
    UiPrefs { language, theme, resolved_language: i18n::resolve(language) }
}

fn tray_menu<R: Runtime, M: Manager<R>>(app: &M, lang: UiLanguage) -> tauri::Result<Menu<R>> {
    let (show, disconnect_all, quit) = i18n::tray_labels(lang);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", show, true, None::<&str>)?,
            &MenuItem::with_id(app, "disconnect_all", disconnect_all, true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", quit, true, None::<&str>)?,
        ],
    )
}

fn apply_theme<R: Runtime>(win: &WebviewWindow<R>, theme: UiTheme) {
    let theme = match theme {
        UiTheme::System => None,
        UiTheme::Light => Some(Theme::Light),
        UiTheme::Dark => Some(Theme::Dark),
    };
    // Verified on Windows (WebView2): forced Light on a dark OS and Follow System tracking the OS
    // toggle both render correctly; the frontend's data-theme attribute carries the forced choice.
    let _ = win.set_theme(theme);
    // Pre-paint background follows the effective theme so launch does not flash the other one.
    let bg = if matches!(win.theme(), Ok(Theme::Light)) {
        Color(0xf2, 0xf2, 0xf7, 0xff)
    } else {
        Color(0x1c, 0x1c, 0x1e, 0xff)
    };
    let _ = win.set_background_color(Some(bg));
}

#[tauri::command]
fn get_ui_prefs(state: State<'_, AppState>) -> UiPrefs {
    ui_prefs(&state.manager)
}

#[tauri::command]
fn set_ui_prefs(
    app: AppHandle,
    state: State<'_, AppState>,
    language: UiLanguage,
    theme: UiTheme,
) -> Result<(), String> {
    state
        .manager
        .set_ui_prefs(language, theme)
        .map_err(|e| e.to_string())?;
    let prefs = ui_prefs(&state.manager);
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let menu = tray_menu(&app, prefs.resolved_language).map_err(|e| e.to_string())?;
        tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    }
    if let Some(win) = app.get_webview_window("main") {
        apply_theme(&win, theme);
    }
    app.emit("rdptun://ui-prefs", &prefs).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_launch_at_login() -> bool {
    autostart::is_enabled()
}

#[tauri::command]
fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    autostart::set(enabled)
}

#[tauri::command]
fn list_hosts(state: State<'_, AppState>) -> Vec<HostProfile> {
    state.manager.get_config().hosts
}

#[tauri::command]
fn upsert_host(
    state: State<'_, AppState>,
    profile: HostProfile,
    password: Option<String>,
) -> Result<(), String> {
    state
        .manager
        .upsert_host(profile, password.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_host(state: State<'_, AppState>, host_id: String) -> Result<(), String> {
    state
        .manager
        .delete_host(&host_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_host_rules(
    state: State<'_, AppState>,
    host_id: String,
    rules: Vec<ForwardRule>,
) -> Result<(), String> {
    state
        .manager
        .set_host_rules(&host_id, rules)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn trust_certificate(
    state: State<'_, AppState>,
    host_id: String,
    sha256: String,
) -> Result<(), String> {
    state
        .manager
        .trust_host_certificate(&host_id, &sha256)
        .map_err(|e| e.to_string())
}

// async: Tauri runs it on its Tokio runtime, which TunnelManager::connect_host needs for tokio::spawn.
#[tauri::command]
async fn connect_host(state: State<'_, AppState>, host_id: String) -> Result<(), String> {
    state
        .manager
        .connect_host(&host_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn disconnect_host(state: State<'_, AppState>, host_id: String) {
    state.manager.disconnect_host(&host_id);
}

#[tauri::command]
fn logoff_host(state: State<'_, AppState>, host_id: String) -> Result<(), String> {
    state.manager.logoff_host(&host_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn disconnect_all(state: State<'_, AppState>) {
    state.manager.disconnect_all();
}

#[tauri::command]
fn telemetry_snapshot(state: State<'_, AppState>) -> Vec<HostTelemetry> {
    state.manager.list_telemetry()
}

#[tauri::command]
fn recent_logs(
    state: State<'_, AppState>,
    limit: usize,
    host_id: Option<String>,
) -> Vec<LogEntry> {
    state.manager.recent_logs(limit, host_id.as_deref())
}

#[tauri::command]
fn export_logs(state: State<'_, AppState>, host_id: Option<String>) -> String {
    state.manager.export_logs(host_id.as_deref())
}

static UPDATE_CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize)]
struct UpdateProgress {
    downloaded: u64,
    total: u64,
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, UpdateError> + Send + 'static,
) -> Result<T, UpdateError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| UpdateError::Io(e.to_string()))?
}

fn old_exe_path(exe: &std::path::Path) -> PathBuf {
    exe.with_extension("exe.old")
}

#[tauri::command]
fn app_version() -> &'static str {
    client_core::update::current_version()
}

#[tauri::command]
async fn check_for_update() -> Result<Option<ReleaseInfo>, UpdateError> {
    blocking(client_core::update::check_latest).await
}

#[tauri::command]
async fn download_update(app: AppHandle, info: ReleaseInfo) -> Result<String, UpdateError> {
    // Refuse before downloading if the exe cannot be swapped (e.g. under Program Files without admin).
    let exe = std::env::current_exe()?;
    let probe = exe.with_extension("update-probe");
    std::fs::write(&probe, b"").map_err(|_| UpdateError::NotWritable)?;
    let _ = std::fs::remove_file(&probe);

    UPDATE_CANCEL.store(false, Ordering::Relaxed);
    let path = blocking(move || {
        client_core::update::download(
            &info,
            |downloaded, total| {
                let _ = app.emit("rdptun://update-progress", UpdateProgress { downloaded, total });
            },
            &UPDATE_CANCEL,
        )
    })
    .await?;
    Ok(path.display().to_string())
}

#[tauri::command]
fn cancel_update_download() {
    UPDATE_CANCEL.store(true, Ordering::Relaxed);
}

/// Windows lets a running exe be renamed but not overwritten: move it aside, put the new one in
/// its place, start it, exit. Any failure restores the original.
#[tauri::command]
fn install_update(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<(), UpdateError> {
    let exe = std::env::current_exe()?;
    let old = old_exe_path(&exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|_| UpdateError::NotWritable)?;
    // copy, not rename: the download sits in %TEMP%, possibly on another volume.
    let relaunched = std::fs::copy(&path, &exe).and_then(|_| {
        // Otherwise the new version sees this one still running and exits.
        tauri_plugin_single_instance::destroy(&app);
        std::process::Command::new(&exe).spawn()
    });
    if let Err(e) = relaunched {
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::rename(&old, &exe);
        return Err(e.into());
    }
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::remove_dir_all(dir);
    }
    state.manager.disconnect_all();
    app.exit(0);
    Ok(())
}

/// First check shortly after launch (after auto-connect), then daily. Silent unless an update exists.
fn spawn_update_checker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(10)).await;
        // The previous exe may still be exiting right after an update, hence the delay.
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::fs::remove_file(old_exe_path(&exe));
        }
        loop {
            match blocking(client_core::update::check_latest).await {
                Ok(Some(info)) => {
                    let _ = app.emit("rdptun://update-available", &info);
                }
                Ok(None) => {}
                Err(e) => tracing::debug!("background update check failed: {e}"),
            }
            tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
        }
    });
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let manager = TunnelManager::with_default_store(default_config_path())
        .expect("failed to initialize TunnelManager");

    let manager_for_setup = manager.clone();

    tauri::Builder::default()
        // Must be the first plugin: a second copy hands over to the running one and exits.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main_window(app)))
        .manage(AppState { manager })
        .setup(move |app| {
            // Forward CoreEvent broadcast stream to the WebView frontend
            let app_handle = app.handle().clone();
            let mut rx = manager_for_setup.subscribe_events();
            tauri::async_runtime::spawn(async move {
                while let Ok(ev) = rx.recv().await {
                    let _ = app_handle.emit("rdptun://event", &ev);
                }
            });

            spawn_update_checker(app.handle().clone());

            let prefs = ui_prefs(&manager_for_setup);
            if let Some(win) = app.get_webview_window("main") {
                apply_theme(&win, prefs.theme);
                // Created hidden (tauri.conf.json) so a login start never flashes the window.
                if !std::env::args().any(|a| a == autostart::BACKGROUND_ARG) {
                    let _ = win.show();
                }
            }

            // Build native Windows system tray menu in the resolved UI language
            let menu = tray_menu(app, prefs.resolved_language)?;

            let manager_for_menu = manager_for_setup.clone();
            let mut tray_builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&menu)
                .tooltip("RDP Tunnel Desktop");
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            tray_builder
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "disconnect_all" => {
                        manager_for_menu.disconnect_all();
                    }
                    "quit" => {
                        manager_for_menu.disconnect_all();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window hides it to the system tray instead of dropping tunnels.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_hosts,
            upsert_host,
            delete_host,
            set_host_rules,
            trust_certificate,
            connect_host,
            disconnect_host,
            logoff_host,
            disconnect_all,
            telemetry_snapshot,
            recent_logs,
            export_logs,
            get_ui_prefs,
            set_ui_prefs,
            get_launch_at_login,
            set_launch_at_login,
            app_version,
            check_for_update,
            download_update,
            cancel_update_download,
            install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error running RDP Tunnel Desktop");
}

# Design

## Context

See `proposal.md` for motivation. Currently `crates/win-agent` compiles as a Win32 console executable (`main.rs` has no `windows_subsystem` attribute), defaults to `enable_tray = false`, omits `NIF_ICON` in `NOTIFYICONDATAW`, and terminates on any `WM_RBUTTONUP` event in `crates/win-agent/src/tray.rs`. Logs are written only to stdout/stderr, and the WTS channel retry loop in `crates/win-agent/src/main.rs:175-189` does not select on `tray_shutdown_rx` or `tray_reconnect_rx`.

The crate must stay lightweight, single-binary, zero-admin, and cross-compilable from macOS via `cargo xwin build -p win-agent --release --target x86_64-pc-windows-msvc` without requiring Windows SDK `rc.exe`.

## Goals / Non-Goals

**Goals:**
- Launch `win-agent.exe` silently into the Windows system tray by default with zero console window.
- Provide a visible, distinct tray icon and live tooltip + native Win32 popup context menu using only the already-depended `windows` crate (no new GUI framework dependencies).
- Ensure persistent file logging works reliably without a console and backs the `View Logs` menu item.
- Make tray `Exit` and `Reconnect` responsive immediately in both active-session and waiting-for-channel states.
- Keep `cargo test -p win-agent` passing on macOS/Linux and `cargo xwin build` working cleanly on macOS.

**Non-Goals:**
- Building a full settings GUI window or embedding WebView2/Tauri in `win-agent.exe`.
- Requiring administrator privileges or registering a Windows Service (`HKLM`).
- Changing the `rdptun` wire protocol or controller applications.

## Decisions

### 1. GUI Subsystem + Parent Console Attachment for CLI Flags
- Add `#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]` at the top of `crates/win-agent/src/main.rs`.
- On Windows, before printing CLI output for `--help`, `--install-autostart`, `--remove-autostart`, or argument parse errors, call `AttachConsole(ATTACH_PARENT_PROCESS)` (from `Win32_System_Console`) best-effort so invocations from `cmd.exe` / PowerShell display text while double-click launches from Explorer stay completely silent.
- Default `enable_tray = true` (change CLI: keep `--tray` as accepted no-op for backwards compatibility, add `--no-tray` to opt out, add `--log-file <PATH>`).
- Update `wts::set_hkcu_autorun` to write `"<exe_path>"` directly (no `--tray` flag needed, though existing entries with `--tray` continue working seamlessly).

### 2. Zero-Toolchain-Friction Tray Icon (`HICON`)
- Avoid `embed-resource` / `winres` (`rc.exe` breaks or complicates `cargo xwin` cross-compilation on macOS).
- Instead, render two crisp 32×32 RGBA icons in memory via `CreateIcon` / `CreateDIBSection` + `CreateIconIndirect` (already available via `Win32_Graphics_Gdi` + `Win32_UI_WindowsAndMessaging` in `crates/win-agent/Cargo.toml`):
  - **Waiting icon**: rounded slate/amber badge with a tunnel glyph.
  - **Connected icon**: rounded green/teal badge with a tunnel glyph.
- Pass `NIF_ICON | NIF_MESSAGE | NIF_TIP` in `Shell_NotifyIconW(NIM_ADD, ...)` and update via `NIM_MODIFY` when state or active stream count changes. Clean up `HICON` handles with `DestroyIcon` on shutdown.
- **Alternative considered**: Loading `IDI_APPLICATION` stock icon — rejected because it looks like a generic blank window icon and cannot visually distinguish Connected vs Waiting.

### 3. Shared Atomic Status Snapshot + Event-Driven Tray Updates
- Introduce a lightweight shared `Arc<AgentStatus>` (e.g. `connected: AtomicBool`, `active_streams: AtomicUsize`, plus a tray `HWND` notification via `PostMessageW(hwnd, WM_APP_UPDATE_STATUS, ...)` when state changes) so `mux::run_agent_session` and `main.rs` can publish status transitions (`Waiting` ↔ `Connected`, stream open/close count) without blocking the async runtime.
- The tray thread owns the Win32 message loop, receives `WM_APP_UPDATE_STATUS`, updates `NOTIFYICONDATAW` tooltip (`"RDP Tunnel Agent — Connected (N streams)"` / `"RDP Tunnel Agent — Waiting for RDP"`) and icon via `Shell_NotifyIconW(NIM_MODIFY, ...)`.
- Also handle `TaskbarCreated` (`RegisterWindowMessageW("TaskbarCreated")`) so if `explorer.exe` restarts, the tray icon automatically re-registers via `NIM_ADD`.

### 4. Native Win32 Context Menu (`CreatePopupMenu` + `TrackPopupMenuEx`)
- On `WM_RBUTTONUP` (and `WM_CONTEXTMENU`) of `WM_TRAY_ICON`, build a fresh `HMENU` with `CreatePopupMenu()` reflecting live state:
  - `IDM_STATUS` (`MF_STRING | MF_GRAYED`): `"Status: Connected (N streams)"` or `"Status: Waiting for RDP"`
  - Separator (`MF_SEPARATOR`)
  - `IDM_RECONNECT`: `"Reconnect Channel"`
  - `IDM_OPEN_CONFIG`: `"Open Config (agent.toml)"`
  - `IDM_VIEW_LOGS`: `"View Logs"`
  - `IDM_AUTOSTART`: `"Start with Windows"` (with `MF_CHECKED` if `wts::is_hkcu_autorun_enabled()` is true)
  - Separator (`MF_SEPARATOR`)
  - `IDM_EXIT`: `"Exit"`
- Per Win32 shell documentation, call `SetForegroundWindow(hwnd)`, `GetCursorPos(&mut pt)`, `TrackPopupMenuEx(hmenu, TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD, pt.x, pt.y, hwnd, None)`, `PostMessageW(hwnd, WM_NULL, ...)` (so clicking outside dismisses the menu reliably), and `DestroyMenu(hmenu)`.
- Using `TPM_RETURNCMD` returns the chosen command ID synchronously in `wnd_proc` without race conditions on menu destruction.
- Menu action handlers:
  - `IDM_RECONNECT`: bump `reconnect_tx` watch channel.
  - `IDM_OPEN_CONFIG`: ensure parent dir + default commented `agent.toml` template exists (`policy::ensure_default_config_file(&cfg_path)`), then call `ShellExecuteW(None, w!("open"), path, ...)` (fallback to `notepad.exe` if `.toml` has no file association!).
  - `IDM_VIEW_LOGS`: ensure log file exists, then open with `ShellExecuteW` (fallback to `notepad.exe` if `.log` has no association).
  - `IDM_AUTOSTART`: query current registry state (`wts::is_hkcu_autorun_enabled()`), flip via `wts::set_hkcu_autorun(!enabled, &exe_path)`, log result.
  - `IDM_EXIT`: set `shutdown_tx.send(true)` and `PostQuitMessage(0)`.

### 5. Persistent File Logging & Responsive Shutdown
- Add a default log path helper `default_log_path()` returning `%APPDATA%\rdp-tunnel\win-agent.log` (matching `default_config_path()` in `crates/win-agent/src/policy.rs:265`), overridable via `--log-file <PATH>`.
- Open the log file in append mode (creating parent directories; truncate if >5 MiB at startup to prevent unbounded growth), wrap in a `Mutex<File>` `MakeWriter`, and initialize `tracing_subscriber::fmt().with_ansi(false).with_writer(...)` (writing to both file and stderr when `--no-tray` is used, or file-only in GUI tray mode).
- In `crates/win-agent/src/main.rs`, include `tray_shutdown_rx.changed()` and `tray_reconnect_rx.changed()` in **both** the active-session `tokio::select!` and the WTS channel retry-backoff `tokio::select!`. Also notify the tray thread to exit cleanly on `Ctrl+C` shutdown so `Shell_NotifyIconW(NIM_DELETE, ...)` always runs before process exit.

## Risks / Trade-offs

- **File association missing for `.toml` or `.log` on clean Windows hosts**: `ShellExecuteW(..., "open", path, ...)` returns error `SE_ERR_NOASSOC` (31) if no app is bound to `.toml`. **Mitigation**: check if `ShellExecuteW` return value `<= 32` and fall back to launching `notepad.exe <path>`.
- **Single-instance duplicate launch feedback**: With `windows_subsystem = "windows"`, launching a second `win-agent.exe` silently exits with code 1. **Mitigation**: log the duplicate-launch rejection to `win-agent.log` (and optionally show a brief tray balloon or `MessageBoxW` only if needed — keeping silent log + exit 0/1 avoids annoying popups on repeated logon scripts).
- **Tray thread teardown**: If `main()` exits via `Ctrl+C` or error, the tray icon could linger in the notification area until hovered unless `NIM_DELETE` executes. **Mitigation**: expose a `TrayHandle::close()` / `Drop` impl that posts `WM_CLOSE` to the tray `HWND` and joins the tray thread briefly.

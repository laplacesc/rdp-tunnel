# Tasks

## 1. Console-Free Startup, CLI Flags, and Persistent File Logging

- [x] 1.1 Add `Win32_System_Console` feature to `windows` in `crates/win-agent/Cargo.toml` and enable `#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]` in `crates/win-agent/src/main.rs`.
- [x] 1.2 Add a best-effort parent-console attach helper on Windows (`AttachConsole(ATTACH_PARENT_PROCESS)`) for CLI-only invocations (`--help`, `--install-autostart`, `--remove-autostart`, CLI parse errors), switch default mode to tray enabled (`enable_tray = true`), keep `--tray` as a backwards-compatible no-op, and add `--no-tray` and `--log-file <PATH>` flags.
- [x] 1.3 Add `default_log_path()` (`%APPDATA%\rdp-tunnel\win-agent.log`) and `ensure_default_config_file(path)` (creates parent dir + valid commented `agent.toml` template when absent) in `crates/win-agent/src/policy.rs`.
- [x] 1.4 Initialize `tracing_subscriber` with a file writer targeting the resolved log path (creating parent dir, truncating at startup if >5 MiB, disabling ANSI codes; also echoing to stderr when `--no-tray` is passed).

## 2. Registry Query Helper & Shared Runtime Status

- [x] 2.1 Add `wts::is_hkcu_autorun_enabled() -> bool` in `crates/win-agent/src/wts.rs` (reading `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\RdpTunnelAgent` with `KEY_QUERY_VALUE`, plus non-Windows stub) and update `wts::set_hkcu_autorun` to register `"<exe_path>"` cleanly without requiring `--tray`.
- [x] 2.2 Introduce a shared `AgentStatus` state (`connected: AtomicBool`, `active_streams: AtomicUsize`, plus tray notify callback/HWND wake) and wire `mux::run_agent_session` and `main.rs` to update connection state (`Waiting` ↔ `Connected`) and active stream count on `Ready`, stream open/dial-accept, stream close/reset, and session exit.

## 3. Native Win32 Tray Icon, Live Tooltip, and Context Menu

- [x] 3.1 Implement procedural 32×32 RGBA `HICON` generation (`CreateDIBSection` + `CreateIconIndirect`, cleaned up with `DestroyIcon`) for Waiting and Connected states in `crates/win-agent/src/tray.rs`, passing `NIF_ICON | NIF_MESSAGE | NIF_TIP` to `Shell_NotifyIconW`.
- [x] 3.2 Implement `WM_APP_UPDATE_STATUS` and `TaskbarCreated` message handling in `crates/win-agent/src/tray.rs` so the tray icon and tooltip (`RDP Tunnel Agent — Connected (N streams)` / `RDP Tunnel Agent — Waiting for RDP`) update live and recover after `explorer.exe` restarts.
- [x] 3.3 Replace right-click auto-quit in `crates/win-agent/src/tray.rs` with a native Win32 popup menu (`CreatePopupMenu`, `SetForegroundWindow`, `TrackPopupMenuEx` with `TPM_RETURNCMD`, `PostMessageW(WM_NULL)`, `DestroyMenu`) offering: disabled Status line, `Reconnect Channel`, `Open Config (agent.toml)`, `View Logs`, checkable `Start with Windows`, and `Exit`.
- [x] 3.4 Implement `open_path_in_shell` using `ShellExecuteW(..., "open", ...)` with automatic fallback to `notepad.exe` when the file extension has no association, and wire `Open Config`, `View Logs`, `Start with Windows`, `Reconnect Channel`, and `Exit` handlers.
- [x] 3.5 Wire `tray_shutdown_rx` and `tray_reconnect_rx` into both the active-session `select!` and the WTS channel retry-backoff `select!` in `crates/win-agent/src/main.rs`, and ensure `TrayHandle` posts `WM_CLOSE` + removes the tray icon (`NIM_DELETE`) cleanly on any exit path.

## 4. Verification & Documentation

- [x] 4.1 Add unit tests in `crates/win-agent` for `ensure_default_config_file` (idempotency and parseability by `load_agent_config`), `default_log_path`, and `AgentStatus` state/tooltip formatting.
- [x] 4.2 Run `cargo test -p win-agent` and cross-compile `cargo xwin build -p win-agent --release --target x86_64-pc-windows-msvc`, inspecting the PE header (`llvm-readobj` / `file`) to confirm `Windows GUI` subsystem (no console).
- [x] 4.3 Update `README.md` with the new default tray launch behavior, `--no-tray`, and `--log-file` flags.

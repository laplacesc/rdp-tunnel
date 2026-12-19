# Proposal

## Why

Opening `win-agent.exe` on Windows currently spawns a persistent black console window (`PE32+ console` subsystem), defaults to `--tray` disabled, installs a tray entry with no icon (`hIcon` unset), and immediately terminates the agent on right-click instead of presenting a menu. Users on the controlled Windows host need `win-agent.exe` to launch silently straight into the Windows notification area without a command-line window and offer practical tray controls (status visibility, reconnect, logs, config, autostart, exit).

## What Changes

- Switch `win-agent` on Windows to the GUI subsystem (`windows_subsystem = "windows"`) so double-clicking or autostarting `win-agent.exe` never creates a console window; keep CLI inspection/scripting usable via optional `--no-tray` and parent-console attachment when CLI flags (`--help`, `--install-autostart`, `--remove-autostart`) are passed.
- Enable the Windows system tray and WTS session notification listener by default on startup (keep `--tray` as a backwards-compatible no-op; add `--no-tray` for headless/non-tray execution).
- Render a visible tray icon (`NIF_ICON`) and dynamically update the tray tooltip with live connection state (`Waiting for RDP` / `Connected`) and active stream count.
- Replace the placeholder right-click-to-quit behavior in `crates/win-agent/src/tray.rs` with a real Win32 popup context menu (`CreatePopupMenu` / `TrackPopupMenuEx`) providing:
  - Read-only status header (connection state + active stream count)
  - Reconnect virtual channel (`Reconnect`)
  - Open configuration file (`Open Config` — creates default template `%APPDATA%\rdp-tunnel\agent.toml` if absent and opens it)
  - View logs (`View Logs` — opens persistent log file `%APPDATA%\rdp-tunnel\win-agent.log`)
  - Toggle user-level Windows startup (`Start with Windows` — checked/unchecked synced with `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\RdpTunnelAgent`, no UAC)
  - Graceful shutdown (`Exit`)
- Persist `win-agent` logs to a file (`%APPDATA%\rdp-tunnel\win-agent.log`, overridable via `--log-file <PATH>`) so diagnostics remain accessible without a console window.
- Wire tray shutdown and reconnect signals into both the active session `select!` and the WTS retry backoff `select!` in `crates/win-agent/src/main.rs` so tray actions respond immediately even while waiting for an RDP client.

## Capabilities

### New Capabilities
- `windows-agent-tray`: Console-free default tray execution, visible notification-area icon and live status tooltip, interactive Win32 tray context menu (status, reconnect, config, logs, HKCU autostart toggle, clean exit), and persistent file logging for `win-agent.exe`.

### Modified Capabilities
<!-- None: main `openspec/specs/` currently has no archived specs. Note that the in-flight `rdp-tunnel-desktop` change defines a high-level `windows-agent` tray requirement; `windows-agent-tray` specifies the complete console-free default UX and menu contract without colliding with that unarchived delta. -->

## Impact

- Affected crate: `crates/win-agent` (`src/main.rs`, `src/tray.rs`, `src/wts.rs`, `src/mux.rs`, `src/policy.rs`, `Cargo.toml`, plus optional Windows icon resource / `build.rs` or embedded icon loader).
- Affected docs/packaging: `README.md` (CLI flags `--no-tray`, `--log-file`, default tray launch), `scripts/` or release packaging if icon resource affects `cargo xwin` build.
- No wire protocol (`crates/proto`) or controller (`crates/client-core`, `apps/macos`, `apps/windows`) changes required.

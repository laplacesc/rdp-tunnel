# Design

## Context

See `proposal.md` (Why) for motivation and `specs/*/spec.md` for behavioral requirements.

The repository is currently an empty greenfield project. The target operating environment allows only outbound TCP `3389` (RDP) from macOS or Windows workstations to isolated Windows jump/target hosts (Windows 10/11 desktop editions and Windows Server). On Windows desktop editions (and single-session Server policies), only one active RDP session per account is permitted at a time, so an interactive remote desktop login (e.g., Microsoft Windows App) necessarily preempts an existing RDP connection.

## Goals / Non-Goals

**Goals:**
- Provide a single shared Rust core (`proto` + `client-core`) that encapsulates RDP transport, custom static virtual channel multiplexing, port forwarding, SOCKS5, credential vaulting, and reconnect/yield state transitions for both desktop controllers.
- Keep desktop UI layers (`apps/macos` in SwiftUI, `apps/windows` in Tauri 2) thin, reactive state shells with zero duplicated networking or protocol logic.
- Ship a single-binary, zero-runtime, non-privileged Windows agent (`win-agent.exe`) that automatically survives RDP disconnects, interactive takeovers, and reconnects.
- Validate the highest-risk Windows/IronRDP protocol interactions first via a minimal headless CLI + minimal agent Spike before building desktop UI shells.

**Non-Goals:**
- Protocol compatibility with `RDPFlux` (`R2TP`) or FreeRDP `librdp2tcp-client.dylib`.
- Desktop framebuffer rendering, input injection, clipboard/audio/drive redirection, remote command execution (`exec`), or file transfer.
- Running `win-agent` as a Windows Service (Session 0 cannot attach directly to a user session's virtual channel without extra IPC and administrative privileges).

## Architecture Overview

```text
rdp-tunnel/
+-- Cargo.toml                 (Rust Workspace root)
+-- crates/
|   +-- proto/                 Shared wire protocol (framing, mux, flow control, heartbeat, generation)
|   +-- client-core/           Shared headless IronRDP engine, port-forward/SOCKS5, state machine, config, keyring
|   +-- client-ffi/            UniFFI bindings exporting client-core async commands & event stream to Swift
|   +-- win-agent/             Standalone Windows user-session agent (.exe)
+-- design/
|   +-- DESIGN.md              StyleKit-derived visual style guide, Design Tokens & component rules
|   +-- stitch/                Exported Stitch high-fidelity prototypes (HTML + reference screenshots)
+-- apps/
    +-- macos/                 SwiftUI MenuBarExtra + on-demand management window (calls client-ffi)
    +-- windows/               Tauri 2 tray app + on-demand management window (links client-core directly)
```

Data and control flow across the 3389 boundary:

```text
+-----------------------------------+              +------------------------------------+
| Controller (macOS / Windows)      |              | Target Windows Host                |
|                                   |              |                                    |
| [SwiftUI / Tauri UI]              |              | [Tray UI + HKCU Run Auto-Start]    |
|         | (UniFFI / Tauri IPC)    |              |                |                   |
| [client-core]                     |              | [win-agent.exe (Session Mutex)]    |
|  |- Local TCP + SOCKS5 listeners  |              |  |- WTS Session Notification       |
|  |- Stream Mux (crates/proto)     |              |  |- Stream Mux (crates/proto)      |
|  |- IronRDP Headless ActiveStage  |              |  |- Egress Policy (default + toml) |
|  |  + SuppressOutputPdu           |              |  +- Async TCP Dialer + DNS         |
|  +- Custom SVC ("rdptun")         |<== TCP 3389 ==|     WTSVirtualChannelOpenEx       |
+-----------------------------------+  TLS + NLA   +------------------------------------+
```

## Decisions

### 1. Pure-Rust Headless RDP via `IronRDP` + Dedicated SVC Name `rdptun`
- **Decision**: Use `IronRDP` (`ironrdp-connector`, `ironrdp-session`, `ironrdp-svc`, `ironrdp-pdu`) to establish TLS + CredSSP/NLA sessions directly, register a custom Static Virtual Channel named `rdptun` (6 ASCII chars, within MS-RDPBCGR's 7-char limit) with encryption enabled and RDP channel compression disabled, send `SuppressOutputPdu (allow_display_updates = false)` upon activation, and drop any incidental Fast-Path/Slow-Path graphics frames.
- **Rationale**: Eliminates FreeRDP runtime/ABI coupling and Homebrew upgrade breakage; IronRDP already exposes `SvcProcessor` for custom static channels, `SuppressOutputPdu`, and `ActiveStage::take_server_error_info()`. Using `rdptun` instead of `rdp2tcp` avoids colliding with any leftover legacy plugin or RDPFlux agent during migration.
- **Alternatives considered**:
  - *Dynamic Virtual Channel (DVC / `drdynvc`)*: Requires extra DVC negotiation stack and COM/listener complexity on Windows; SVC is simpler, universally supported across Windows 10/11 and Server, and directly readable via `WTSVirtualChannelOpenEx(WTS_CURRENT_SESSION, "rdptun", 0)`.
  - *Bundling `libfreerdp`*: Reintroduces C build toolchains, dylib signing, and upstream plugin drift.

### 2. Custom Binary Wire Protocol (`crates/proto`) with Credit-Based Flow Control
- **Decision**: Design a compact, self-contained binary frame format shared by `client-core` and `win-agent`:
  ```text
  +--------+---------+------+-----------+----------+---------+
  | Magic  | Version | Type | Stream ID | Payload  | Payload |
  | 4B     | 1B      | 1B   | 4B (u32)  | Len (4B) | N bytes |
  +--------+---------+------+-----------+----------+---------+
  ```
  Frame types: `HELLO` (protocol version, 64-bit random `generation_id`, initial stream window), `HELLO_ACK`, `OPEN` (address type IPv4/IPv6/Domain + host + port), `OPEN_OK`, `OPEN_ERR` (structured error code: `PolicyDenied`, `DnsFailed`, `ConnectRefused`, `Timeout`, `Internal`), `DATA`, `WINDOW_UPDATE` (credit increment), `FIN`, `RST`, `PING`, `PONG`.
- **Rationale**: Both peers compile the exact same crate, preventing framing/header drift. Per-stream credit windows (e.g., 256 KiB initial window, refilled at 50% consumption) prevent one saturated transfer from blocking sibling SSH/HTTP streams over the single SVC pipe. Random `generation_id` cleanly resolves stale-peer/reconnect races without throwing fatal handshake errors.
- **Alternatives considered**:
  - *Reusing `RDPFlux` (`R2TP`)*: Ties protocol evolution to Python-first design quirks and raw/PDU compatibility hacks.

### 3. Disconnect-Reason State Machine (Auto-Reconnect vs Takeover Yield)
- **Decision**: Model each host tunnel as an explicit state machine in `client-core`:
  ```text
  Disconnected --(connect)--> Connecting --(SVC+HELLO)--> Connected
       ^                          |                           |
       |                    (auth/cert err)         +---------+---------+
       |                          v                 |                   |
       +-----(disconnect)---- AuthError        (network drop /     (ErrorInfo ==
                                               heartbeat timeout)  takeover code)
                                                    |                   |
                                                    v                   v
                                              Reconnecting           Paused
                                              (exp backoff)        (Yielded!)
                                                    |                   |
                                                    +--(retry ok)-------+--(manual resume)
  ```
  On session termination, inspect `ActiveStage::take_server_error_info()`:
  - **Takeover codes** (e.g., `ERRINFO_DISCONNECTED_BY_OTHERCONNECTION` `0x00000005`, `ERRINFO_RPC_INITIATED_DISCONNECT_BY_USER` / admin disconnect codes confirmed in Spike) -> transition to `Paused`, stop retries, emit `HostEvent::YieldedByTakeover`.
  - **Auth / Cert failures** (CredSSP invalid credentials, untrusted cert under strict policy) -> transition to `AuthError` / `CertError`, stop retries immediately to prevent Active Directory account lockout.
  - **Transient errors** (TCP EOF/reset, keepalive timeout, DNS/route loss on Wi-Fi/sleep wake) -> transition to `Reconnecting` with bounded exponential backoff (1s -> 2s -> 5s -> 10s -> 30s cap).
- **Rationale**: Prevents the "reconnect tug-of-war" when the user temporarily opens Microsoft Windows App on a single-session Windows 10/11 target, while keeping transient network drops self-healing.

### 4. Dual-Platform Controller Architecture (`client-core` + UniFFI + Tauri 2)
- **Decision**:
  - Keep all config persistence (JSON/TOML), OS credential vaulting (`keyring` crate -> macOS Keychain / Windows Credential Manager), IronRDP sessions, TCP/SOCKS5 listeners, and structured event streams inside `crates/client-core`.
  - **macOS (`apps/macos`)**: Build a native SwiftUI app using `MenuBarExtra` (resident menu bar icon) + on-demand `Window` (main management console) + `UserNotifications` for takeover alerts. Expose `client-core` via `crates/client-ffi` using **UniFFI** (async methods + callback interface for state/telemetry/log events).
  - **Windows (`apps/windows`)**: Build a **Tauri 2** app with native tray icon (`TrayIconBuilder`), on-demand webview window (closing window hides to tray), native notifications, and direct Rust Tauri commands calling `client-core` in-process.
- **Rationale**: 100% of protocol and tunnel state lives in one tested Rust crate; UniFFI avoids brittle hand-written C-ABI glue for Swift; Tauri 2 gives Windows native tray + modern UI with zero extra FFI layer.
- **Alternatives considered**:
  - *Single Tauri 2 app for both macOS and Windows*: Rejected per user requirement for native SwiftUI on macOS and Tauri 2 on Windows.
  - *Manual `extern "C"` FFI for Swift*: Higher memory-safety and async-callback maintenance cost than UniFFI.

### 5. Windows Agent Design (`crates/win-agent`)
- **Decision**:
  - Single-file Rust Windows subsystem executable (`#![windows_subsystem = "windows"]` so no console window pops up).
  - **Single-instance guard**: Create session-scoped Named Mutex `Local\rdp-tunnel-agent-singleton` on startup; exit immediately if `ERROR_ALREADY_EXISTS`.
  - **Channel lifecycle**: Run a hidden message-only window (`HWND_MESSAGE`) registered with `WTSRegisterSessionNotification(..., NOTIFY_FOR_THIS_SESSION)` to receive `WM_WTSSESSION_CHANGE` (`WTS_REMOTE_CONNECT`, `WTS_REMOTE_DISCONNECT`, `WTS_SESSION_LOGOFF`), combined with a dedicated worker loop that opens `"rdptun"` via `WTSVirtualChannelOpenEx`, queries `WTSVirtualFileHandle` for overlapped async reads/writes, and cleanly closes/reopens the handle whenever the channel returns EOF/broken-pipe or reconnect events fire.
  - **Egress policy**: Default allowlist = `127.0.0.0/8`, `::1/128`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16` (all ports). Optional `agent.toml` next to `win-agent.exe` supports `mode = "extend" | "replace"`, `allow = ["CIDR:port|*", ...]`, and `deny = [...]`. Watch file mtime/notify to hot-reload atomically via `ArcSwap` (keep previous valid policy on parse error). DNS resolution always runs first via `tokio::net::lookup_host`, and every resolved IP is checked against the policy before connecting to prevent DNS-rebinding bypasses.
  - **Auto-start & Tray**: System tray icon via Win32 `Shell_NotifyIconW` (or lightweight Rust tray crate); toggle writes/deletes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\RdpTunnelAgent` pointing to the current executable path (no UAC).

### 6. Unified UI Design Workflow (`StyleKit` + `Stitch`)
- **Decision**:
  - **StyleKit style & token foundation**: Select a cohesive visual style for a network/ops desktop utility via StyleKit (`stylekit_search_styles` / `stylekit_get_style`), and codify color palette, typography scale, spacing/radius tokens, semantic status colors for all 7 host states (`Disconnected`, `Connecting`, `Connected`, `Reconnecting`, `Paused`, `AuthError`, `CertError`), and component recipes in `design/DESIGN.md`.
  - **Stitch Design System & high-fidelity prototypes**: Create a Stitch project (`stitch_create_project`), import `design/DESIGN.md` as a Stitch Design System (`stitch_create_design_system_from_design_md`), and generate high-fidelity screens (`stitch_generate_screen_from_text` / `stitch_apply_design_system`) covering: (1) menu-bar/tray quick popover, (2) main management console with multi-host list and live TCP/SOCKS5 rule editor, (3) live telemetry & searchable log viewer, and (4) takeover-paused and auth/cert-error states. Export reference HTML and screenshots under `design/stitch/`.
  - **Cross-platform implementation & lint**: The Windows Tauri 2 web UI implements the StyleKit tokens and Stitch layout structure directly and is verified with `stylekit_lint_code`; the macOS SwiftUI UI maps `design/DESIGN.md` into a shared `DesignTokens` module while respecting native macOS `MenuBarExtra` and light/dark conventions.
- **Rationale**: Prevents ad-hoc UI styling and visual divergence between the SwiftUI and Tauri 2 shells while giving both platforms an explicit, inspectable visual contract before frontend code is written.
- **Alternatives considered**:
  - *Styling each desktop app independently during coding*: Leads to mismatched status semantics, inconsistent layout density, and extra rework across SwiftUI and Tauri.

## Risks / Trade-offs

- **[IronRDP headless / Windows SKU quirks]** Certain Windows versions or policies may behave unexpectedly when a client suppresses display output or omits graphics capabilities, or may wrap/unwrap SVC PDU headers on `WTSVirtualFileHandle`.
  -> **Mitigation**: Execute Phase 1 Spike first (CLI client + minimal `win-agent.exe`) against real target Windows hosts to verify: (1) TLS/NLA + `rdptun` SVC framing on `WTSVirtualFileHandle`, (2) `SuppressOutputPdu` acceptance, (3) exact `ErrorInfo` codes emitted during Microsoft Windows App takeover, and (4) clean `WTSVirtualChannelOpenEx` re-open after disconnect/reconnect.
- **[Windows EDR / antivirus false positives on unsigned Rust `.exe`]** Self-compiled unsigned binaries on corporate Windows jump hosts may trigger Defender/EDR alerts.
  -> **Mitigation**: Keep `win-agent.exe` minimal (no packing/obfuscation, no `exec`/shell capabilities, standard Win32 WTS APIs only) and document optional internal code-signing steps.
- **[macOS Keychain authorization prompts on unsigned dev builds]** Ad-hoc signed or unsigned SwiftUI binaries can trigger repeated macOS Keychain password prompts after each rebuild.
  -> **Mitigation**: Configure a stable Apple Development signing identity (or self-signed local cert in Keychain) in the Xcode/SwiftPM build setup, and scope Keychain service/account entries cleanly per host ID.
- **[Dual-platform build & CI complexity]** macOS SwiftUI requires macOS/Xcode while Tauri 2 Windows bundle requires Windows tooling.
  -> **Mitigation**: Keep `crates/proto` and `crates/client-core` 100% testable with plain `cargo test` on any OS; use `cargo-xwin` for fast local cross-compilation of `win-agent.exe` from macOS during development, and GitHub Actions matrix (`macos-latest`, `windows-latest`) for release packaging.
- **[Dual-UI feature & visual drift]** Maintaining SwiftUI and Tauri 2 UIs can cause behavior or visual divergence.
  -> **Mitigation**: Drive both UIs from identical `client-core` DTOs, state enums, and command methods, and share a single visual source of truth in `design/DESIGN.md` (StyleKit tokens) plus `design/stitch/` prototypes (allowing native platform chrome conventions where appropriate).

## Migration Plan

1. **Coexistence**: Because `rdp-tunnel` uses a distinct SVC name (`rdptun`) and does not touch `~/.rdp-tunnel` FreeRDP scripts, users can test `rdp-tunnel` alongside their existing FreeRDP + RDPFlux setup without breaking daily workflows.
2. **Cutover**: Copy `win-agent.exe` to each target Windows host, run it once, enable "Launch at Login" from the tray menu, and import host profiles/forwarding rules into the macOS or Windows controller app.
3. **Cleanup / Rollback**: Once verified in daily use, remove the legacy `shell:startup\rdp-tunnel.bat` and `/drive` FreeRDP scripts. Rollback at any time simply means exiting `win-agent.exe` and running the previous `sdl-freerdp` command.

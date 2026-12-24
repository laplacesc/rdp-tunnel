<p align="center"><img src="design/app-icon.svg" width="128" height="128" alt="RDP Tunnel Desktop Icon" /></p>
<h1 align="center">RDP Tunnel Desktop</h1>

<p align="center">English | <a href="README.zh-CN.md">简体中文</a></p>

Standalone cross-platform desktop application for headless TCP port forwarding and SOCKS5 proxying over an RDP Static Virtual Channel (`rdptun`) — **zero dependency on FreeRDP or system RDP clients**.

Built on pure-Rust [IronRDP](https://github.com/Devolutions/IronRDP) (`ironrdp-connector`, `ironrdp-session`, `ironrdp-svc`, `ironrdp-tls`) with:
- **macOS native desktop app** (`apps/macos`): SwiftUI `MenuBarExtra` popover + `NavigationSplitView` management console, calling `crates/client-core` directly via UniFFI (`crates/client-ffi`). A separate **Settings** window (**Settings** in the sidebar footer or the menu-bar popover, or ⌘,) holds **Launch at Login**, **Keep in Dock When Closed**, **Appearance** (Follow System / Light / Dark) and **Language** (Follow System / 简体中文 / English); changes apply instantly without disconnecting hosts. The app stays in the menu bar, and clicking its Dock icon opens the console; turn off **Keep in Dock When Closed** to show the icon only while the console or the Settings window is open.
- **Windows desktop app** (`apps/windows`): Tauri 2 system-tray app + React management console, with **Launch at Login**, **Appearance** and **Language** under **Settings** in the sidebar footer; the tray menu follows the selected language. A login start goes to the system tray without opening the window. The VC runtime is linked statically too, so no Visual C++ Redistributable is required.
- **Windows target agent** (`crates/win-agent`): Standalone single-binary (`win-agent.exe`, no admin privileges required, VC runtime linked statically so `vcruntime140.dll` is not needed) using Win32 `WTSVirtualChannelOpenEx("rdptun")` with per-session singleton mutex, WTS session notifications, Win32 tray icon, `HKCU\...\Run` autostart, and hot-reloaded `agent.toml` egress allowlist policy.

## Screenshots

<table>
  <tr>
    <td align="center" width="38%">
      <img src="design/screenshots/macos-popover-en.png" alt="macOS Menu Bar Popover" /><br />
      <sub><b>Menu Bar Tray &amp; Popover</b></sub>
    </td>
    <td align="center" width="62%">
      <img src="design/screenshots/macos-console-en.png" alt="macOS Management Console" /><br />
      <sub><b>macOS Management Console</b></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="design/screenshots/windows-console-en.png" alt="Windows Management Console (dark)" width="49%" />
      <img src="design/screenshots/windows-console-light-en.png" alt="Windows Management Console (light)" width="49%" /><br />
      <sub><b>Windows Management Console (dark / light)</b></sub>
    </td>
  </tr>
</table>

## Architecture

```
macOS (SwiftUI + UniFFI) / Windows (Tauri 2)
  └─ crates/client-core
       ├─ Local TCP forwarders + RFC 1928 SOCKS5 proxy
       ├─ crates/proto (rdptun v1 binary mux, credit flow control, heartbeat)
       └─ Headless IronRDP (TLS/NLA/CredSSP, SuppressOutput, rdptun SVC)
            │
            │ TCP :3389 (standard RDP)
            ▼
Windows Target Host
  └─ win-agent.exe (WTSVirtualChannelOpenEx("rdptun"))
       ├─ Egress policy enforcement (agent.toml CIDR/domain/port allowlist, loopback/metadata denied)
       └─ Async TCP dialer → Intranet services
```

## Quick Start

### 1. Run Unit & Integration Tests
```bash
cargo test --workspace --exclude win-agent
cargo test -p win-agent
```

### 2. Run the Headless Spike CLI (`rdptun-cli`)
Once `win-agent.exe` is running inside the target Windows session:
```bash
cargo run -p client-core --bin rdptun-cli -- \
  --host 10.0.0.5 \
  --port 3389 \
  --user Administrator \
  --password '...' \
  --tls insecure \
  --socks5 127.0.0.1:1080
```
It connects via IronRDP, registers the `rdptun` static virtual channel, suppresses video output, completes the `HELLO` / `HELLO_ACK` handshake with `win-agent`, and logs `PING` / `PONG` heartbeats. If another RDP client (e.g. Microsoft Windows App) takes over the session, it prints the exact `ErrorInfo` disconnect classification so you can verify `OtherConnection -> Yielded`.

### 3. Build macOS Native App (`RdpTunnelDesktop.app`)
```bash
./scripts/build-macos-app.sh release
open dist/RdpTunnelDesktop.app
```

### 4. Build & Run Windows Agent (`win-agent.exe`)
On Windows (or cross-compile from macOS via `cargo xwin`):
```powershell
cargo build -p win-agent --release --target x86_64-pc-windows-msvc
# Optional ARM64:
cargo build -p win-agent --release --target aarch64-pc-windows-msvc
```
Double-clicking `win-agent.exe` launches silently into the Windows system tray with no console window (logs are written to `%APPDATA%\rdp-tunnel\win-agent.log`). Click or right-click the tray icon to view connection status / active streams, reconnect the channel, open `agent.toml`, view logs, toggle `Start with Windows` (`HKCU\...\Run`), switch the tray language from the `Language` submenu (Follow System / 简体中文 / English, stored in `HKCU\Software\RdpTunnelAgent\Language`, active streams unaffected), or exit cleanly.
CLI overrides: `--no-tray` (headless + echo logs to stderr), `--log-file <PATH>`, `--config <PATH>`, `--install-autostart`, `--remove-autostart`.

While a host is connected, click **Sign Out** on its detail page in the console to have the agent sign out of the remote Windows session. This is also worth trying when the remote desktop shows a black screen or stops responding. Signing out closes every program on the remote host and discards unsaved work; the tunnel then stays disconnected and does not reconnect automatically. The button is unavailable if the agent is too old; update the agent first. To have the tunnel available automatically after the next sign-in, turn on `Start with Windows` in the agent.

### 5. Configure Windows Agent Egress Policy (`agent.toml`)
`win-agent.exe` reads `%APPDATA%\rdp-tunnel\agent.toml` (auto-reloaded on save; selecting **Open Config** in the tray menu creates a default template if absent):
```toml
channel_name = "rdptun"
connect_timeout_ms = 10000
max_streams = 256
log_level = "info"

[policy]
allowed_cidrs = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fc00::/7"]
allowed_domains = []
allowed_ports = []              # empty = all ports allowed
denied_cidrs = ["169.254.0.0/16", "fe80::/10"]
allow_loopback = false          # denies 127.0.0.0/8, ::1, and ::ffff:127.x
allow_metadata = false          # denies 169.254.169.254 / 169.254.0.0/16
allow_all = false
```

### 6. Publish a Release
Bump the version everywhere (`Cargo.toml`, `apps/windows/package.json`, `apps/windows/src-tauri/Cargo.toml`, `apps/windows/src-tauri/tauri.conf.json`, `scripts/build-macos-app.sh`, plus both `Cargo.lock` files and `package-lock.json`), push to `main`, then push an annotated tag. CI builds every macOS and Windows package, writes `SHA256SUMS.txt`, and creates the GitHub Release:
```bash
# notes.md: first line is the tag subject; the body after a blank line (Markdown) becomes the release notes, CI appends the downloads table
git tag -a v1.0.3 --cleanup=verbatim -F notes.md
git push origin v1.0.3
```
CI fails without publishing if the tag does not match the `Cargo.toml` version. Suffixed tags such as `v1.0.3-rc1` publish as a Pre-release and never become Latest.

## Real-Host Spike Verification Checklist (Task 2.3)

Run against a real Windows host before production rollout:
1. Launch `win-agent.exe` inside the target Windows user session.
2. Run `rdptun-cli` from macOS and confirm `rdptun handshake complete` and `PONG` heartbeats.
3. Open Microsoft Windows App to the same Windows user account while `rdptun-cli` is connected:
   - Verify `rdptun-cli` logs `OtherConnection` / `LOGOFF_BY_OTHERCONNECTION` and enters `Yielded` without fighting the interactive session.
4. Close Microsoft Windows App and trigger manual Reconnect from the menu bar popover:
   - Verify `rdptun` re-handshakes with a fresh `generation` ID and resumes forwarding cleanly.
5. Verify SSH (`-p 2222`), HTTP (`curl --socks5-hostname`), and sustained 50+ MiB transfer without OOM or flow-control deadlock.

## Client Usage Tips & Migrating from FreeRDP + RDPFlux (`~/.rdp-tunnel`)

| FreeRDP + RDPFlux (`~/.rdp-tunnel`) | RDP Tunnel Desktop |
| --- | --- |
| `sdl-freerdp` + custom `librdp2tcp-client.dylib` | Built-in headless IronRDP (`RdpTunnelDesktop.app` / Windows Tauri app) |
| `client.json` (`local_forwards`, `socks`) + `ctl.sh` | Per-host TCP/SOCKS5 rules in the console (live add/toggle/remove without dropping RDP; cross-host port conflict checks built in) |
| `win-python` + `RDPFlux` over `\\tsclient\tunnel` + `start-agent.bat` | Single standalone `win-agent.exe` with system tray + `Start with Windows` (`HKCU\...\Run`) |
| `--allow-target 10.0.0.0/8:* ...` CLI flags | Hot-reloaded `%APPDATA%\rdp-tunnel\agent.toml` (`allowed_cidrs`, `allowed_domains`, `allowed_ports`, `denied_cidrs`) |

### `curl`, `git`, and Proxy Environment Notes
- **Shell `http_proxy` / `no_proxy` interference**: If your shell sets `http_proxy`/`https_proxy` or includes RFC1918 ranges in `no_proxy`, pass `--noproxy "*"` for local TCP forwards or `--noproxy ""` with `--socks5-hostname`:
  ```bash
  curl --noproxy "*" -Ik https://gitlab.internal.example:4433/
  curl --noproxy "" --socks5-hostname 127.0.0.1:1080 -I http://10.0.0.10:8081/
  ```
- **Git over SOCKS5 (`socks5h`, remote DNS) or `/etc/hosts` local forward**:
  ```bash
  git -c http.proxy=socks5h://127.0.0.1:1080 ls-remote https://gitlab.internal.example:4433/<group>/<repo>.git
  ```
- **Non-privileged / AirPlay port conflicts on macOS**: Bind non-root high ports (e.g. `8088` instead of `80`, `17000` instead of macOS AirPlay's `7000`).

# RDP Tunnel Desktop _(rdp-tunnel)_

<p align="center"><img src="design/app-icon.svg" width="128" height="128" alt="RDP Tunnel Desktop Icon" /></p>

[![standard-readme compliant](https://img.shields.io/badge/readme%20style-standard-brightgreen.svg)](https://github.com/RichardLitt/standard-readme)

Cross-platform desktop app for headless TCP and SOCKS5 forwarding over RDP static virtual channels

English | [简体中文](README.zh.md)

Standalone cross-platform desktop application for headless TCP port forwarding and SOCKS5 proxying over an RDP Static Virtual Channel (`rdptun`) — **zero dependency on FreeRDP or system RDP clients**.

Built on pure-Rust [IronRDP](https://github.com/Devolutions/IronRDP) (`ironrdp-connector`, `ironrdp-session`, `ironrdp-svc`, `ironrdp-tls`) with:
- **macOS native desktop app** (`apps/macos`): SwiftUI `MenuBarExtra` popover + `NavigationSplitView` management console, calling `crates/client-core` directly via UniFFI (`crates/client-ffi`). A separate **Settings** window (**Settings** in the sidebar footer or the menu-bar popover, or ⌘,) holds **Launch at Login**, **Keep in Dock When Closed**, **Appearance** (Follow System / Light / Dark) and **Language** (Follow System / 简体中文 / English); changes apply instantly without disconnecting hosts. The app stays in the menu bar, and clicking its Dock icon opens the console; turn off **Keep in Dock When Closed** to show the icon only while the console or the Settings window is open.
- **Windows desktop app** (`apps/windows`): Tauri 2 system-tray app + React management console, with **Launch at Login**, **Appearance** and **Language** under **Settings** in the sidebar footer; the tray menu follows the selected language. A login start goes to the system tray without opening the window. The VC runtime is linked statically too, so no Visual C++ Redistributable is required.
- **Windows target agent** (`crates/win-agent`): Standalone single-binary (`win-agent.exe`, no admin privileges required, VC runtime linked statically so `vcruntime140.dll` is not needed) using Win32 `WTSVirtualChannelOpenEx("rdptun")` with per-session singleton mutex, WTS session notifications, Win32 tray icon, `HKCU\...\Run` autostart, and hot-reloaded `agent.toml` egress allowlist policy.

## Table of Contents

- [Background](#background)
- [Install](#install)
- [Usage](#usage)
- [Publish a Release](#publish-a-release)
- [Real-Host Spike Verification Checklist (Task 2.3)](#real-host-spike-verification-checklist-task-23)
- [Client Usage Tips & Migrating from FreeRDP + RDPFlux (`~/.rdp-tunnel`)](#client-usage-tips--migrating-from-freerdp--rdpflux-rdp-tunnel)
- [Maintainers](#maintainers)
- [Contributing](#contributing)
- [License](#license)

## Background

### Screenshots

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

### Architecture

```mermaid
flowchart TD
    subgraph client["macOS (SwiftUI + UniFFI) / Windows (Tauri 2)"]
        subgraph core["crates/client-core"]
            forward["Local TCP forwarders + RFC 1928 SOCKS5 proxy"]
            proto["crates/proto<br/>rdptun v1 binary mux, credit flow control, heartbeat"]
            rdp["Headless IronRDP<br/>TLS/NLA/CredSSP, SuppressOutput, rdptun SVC"]
            forward --> proto --> rdp
        end
    end
    subgraph host["Windows Target Host"]
        subgraph agent["win-agent.exe"]
            channel["WTSVirtualChannelOpenEx(#quot;rdptun#quot;)"]
            demux["crates/proto<br/>rdptun v1 demux"]
            policy["Egress policy enforcement<br/>agent.toml CIDR/domain/port allowlist, loopback/metadata denied by default"]
            dialer["Async TCP dialer<br/>re-checks IPs after DNS resolution"]
            channel --> demux --> policy --> dialer
        end
    end
    rdp -->|"TCP :3389 (standard RDP)"| channel
    dialer --> intranet["Intranet services"]
```

## Install

Download a package from the [latest release](https://github.com/laplacesc/rdp-tunnel/releases/latest), or fetch it with the GitHub CLI and verify the checksum (macOS, Apple Silicon):

```bash
gh release download --repo laplacesc/rdp-tunnel -p 'rdp-tunnel_*_darwin_arm64.dmg' -p 'rdp-tunnel_*_checksums.txt'
shasum -a 256 --check --ignore-missing rdp-tunnel_*_checksums.txt
```

| File | Description |
| --- | --- |
| `rdp-tunnel_<version>_darwin_arm64.dmg` | macOS (Apple Silicon) disk image |
| `rdp-tunnel_<version>_darwin_arm64.zip` | macOS app archive |
| `rdp-tunnel_<version>_windows_amd64.zip` / `.exe` | Windows client (x64) |
| `win-agent_<version>_windows_amd64.zip` | Target-side win-agent (x64) |
| `win-agent_<version>_windows_arm64.zip` | Target-side win-agent (ARM64) |
| `rdp-tunnel_<version>_checksums.txt` | SHA-256 checksums of the files above |

The macOS app is not notarized; right-click it and choose "Open" the first time.

### Build macOS Native App (`RdpTunnelDesktop.app`)

```bash
./scripts/build-macos-app.sh release
open dist/RdpTunnelDesktop.app
```

### Build Windows Agent (`win-agent.exe`)

On Windows (or cross-compile from macOS via `cargo xwin`):
```powershell
cargo build -p win-agent --release --target x86_64-pc-windows-msvc
# Optional ARM64:
cargo build -p win-agent --release --target aarch64-pc-windows-msvc
```

## Usage

### CLI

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

### Windows Agent

Double-clicking `win-agent.exe` launches silently into the Windows system tray with no console window (logs are written to `%APPDATA%\rdp-tunnel\win-agent.log`). Click or right-click the tray icon to view connection status / active streams, reconnect the channel, open `agent.toml`, view logs, toggle `Start with Windows` (`HKCU\...\Run`), switch the tray language from the `Language` submenu (Follow System / 简体中文 / English, stored in `HKCU\Software\RdpTunnelAgent\Language`, active streams unaffected), or exit cleanly.
CLI overrides: `--no-tray` (headless + echo logs to stderr), `--log-file <PATH>`, `--config <PATH>`, `--install-autostart`, `--remove-autostart`.

While a host is connected, click **Sign Out** on its detail page in the console to have the agent sign out of the remote Windows session. This is also worth trying when the remote desktop shows a black screen or stops responding. Signing out closes every program on the remote host and discards unsaved work; the tunnel then stays disconnected and does not reconnect automatically. The button is unavailable if the agent is too old; update the agent first. To have the tunnel available automatically after the next sign-in, turn on `Start with Windows` in the agent.

### Windows Agent Egress Policy (`agent.toml`)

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

## Publish a Release

Bump the version everywhere (`Cargo.toml`, `apps/windows/package.json`, `apps/windows/src-tauri/Cargo.toml`, `apps/windows/src-tauri/tauri.conf.json`, `scripts/build-macos-app.sh`, plus both `Cargo.lock` files and `package-lock.json`), write `docs/releases/<tag>.md`, push to `main`, then push the tag. CI builds every macOS and Windows package, writes `rdp-tunnel_<version>_checksums.txt`, and creates the GitHub Release:
```bash
# docs/releases/v1.0.3.md: starts with a "##" section; the Release title is "<tag> — <publish date>", the whole file becomes the notes
node scripts/check-release-notes.mjs v1.0.3
git tag v1.0.3
git push origin v1.0.3
```
CI fails without publishing if the tag does not match the `Cargo.toml` version, or if the notes are missing or do not follow the [template](https://githubstart.com/zh-Hans/guides/github-release-notes-template/). Suffixed tags such as `v1.0.3-rc1` publish as a Pre-release and never become Latest.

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

## Maintainers

[@laplacesc](https://github.com/laplacesc)

## Contributing

Ask questions in [GitHub issues](https://github.com/laplacesc/rdp-tunnel/issues). Pull requests are accepted. CI checks that the design tokens are up to date, runs the tests and builds the macOS and Windows packages. Run the checks locally:

```bash
node scripts/gen-tokens.mjs --check
cargo test --workspace --exclude win-agent
cargo test -p win-agent
```

## License

[MIT](LICENSE) © laplacesc

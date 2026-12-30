# RDP Tunnel Desktop _(rdp-tunnel)_

<p align="center"><img src="design/app-icon.svg" width="128" height="128" alt="RDP Tunnel Desktop 图标" /></p>

[![standard-readme compliant](https://img.shields.io/badge/readme%20style-standard-brightgreen.svg)](https://github.com/RichardLitt/standard-readme)

跨平台桌面应用，通过 RDP 静态虚拟通道提供无界面的 TCP 与 SOCKS5 转发

[English](README.md) | 简体中文

基于 RDP 静态虚拟通道（`rdptun`）的独立跨平台桌面应用，提供无界面（headless）的 TCP 端口转发和 SOCKS5 代理，**完全不依赖 FreeRDP 或系统自带的 RDP 客户端**。

基于纯 Rust 的 [IronRDP](https://github.com/Devolutions/IronRDP)（`ironrdp-connector`、`ironrdp-session`、`ironrdp-svc`、`ironrdp-tls`）构建，包含：
- **macOS 原生桌面应用**（`apps/macos`）：SwiftUI `MenuBarExtra` 弹出面板 + `NavigationSplitView` 管理控制台，通过 UniFFI（`crates/client-ffi`）直接调用 `crates/client-core`。独立的「设置」窗口（侧边栏底部或菜单栏弹窗的「设置」，或按 ⌘,）提供「登录时启动」「关窗后保留程序坞图标」「外观」（跟随系统 / 浅色 / 深色）和「语言」（跟随系统 / 简体中文 / English），更改即时生效且不会断开已连接的主机。应用常驻菜单栏，点击程序坞图标可打开控制台；关闭「关窗后保留程序坞图标」后，程序坞图标只在控制台或设置窗口打开时显示。
- **Windows 桌面应用**（`apps/windows`）：Tauri 2 系统托盘应用 + React 管理控制台，点击侧边栏底部的「设置」可更改「登录时启动」「外观」和「语言」，托盘菜单随语言切换。登录时启动只进入系统托盘，不弹出窗口。同样静态链接 VC 运行库，无需安装 Visual C++ 运行库。
- **Windows 目标端 Agent**（`crates/win-agent`）：独立单文件程序（`win-agent.exe`，无需管理员权限，静态链接 VC 运行库，不依赖 `vcruntime140.dll`），使用 Win32 `WTSVirtualChannelOpenEx("rdptun")`，带有按会话的单例互斥锁、WTS 会话通知、Win32 托盘图标、`HKCU\...\Run` 开机自启，以及支持热重载的 `agent.toml` 出口白名单策略。

## 目录

- [背景](#背景)
- [安装](#安装)
- [使用](#使用)
- [发布新版本](#发布新版本)
- [真机验证清单（Task 2.3）](#真机验证清单task-23)
- [使用技巧与从 FreeRDP + RDPFlux（`~/.rdp-tunnel`）迁移](#使用技巧与从-freerdp--rdpfluxrdp-tunnel迁移)
- [维护者](#维护者)
- [贡献](#贡献)
- [许可证](#许可证)

## 背景

### 截图

<table>
  <tr>
    <td align="center" width="38%">
      <img src="design/screenshots/macos-popover.png" alt="macOS 菜单栏弹出面板" /><br />
      <sub><b>菜单栏托盘与弹出面板</b></sub>
    </td>
    <td align="center" width="62%">
      <img src="design/screenshots/macos-console.png" alt="macOS 管理控制台" /><br />
      <sub><b>macOS 管理控制台</b></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="design/screenshots/windows-console.png" alt="Windows 管理控制台（深色）" width="49%" />
      <img src="design/screenshots/windows-console-light.png" alt="Windows 管理控制台（浅色）" width="49%" /><br />
      <sub><b>Windows 管理控制台（深色 / 浅色）</b></sub>
    </td>
  </tr>
</table>

### 架构

```mermaid
flowchart TD
    subgraph client["macOS (SwiftUI + UniFFI) / Windows (Tauri 2)"]
        subgraph core["crates/client-core"]
            forward["本地 TCP 转发器 + RFC 1928 SOCKS5 代理"]
            proto["crates/proto<br/>rdptun v1 二进制多路复用、信用额度流控、心跳"]
            rdp["Headless IronRDP<br/>TLS/NLA/CredSSP、SuppressOutput、rdptun SVC"]
            forward --> proto --> rdp
        end
    end
    subgraph host["Windows 目标主机"]
        subgraph agent["win-agent.exe"]
            channel["WTSVirtualChannelOpenEx(#quot;rdptun#quot;)"]
            demux["crates/proto<br/>rdptun v1 解复用"]
            policy["出口策略校验<br/>agent.toml 的 CIDR/域名/端口白名单，默认拒绝回环/元数据地址"]
            dialer["异步 TCP 拨号<br/>DNS 解析后再次校验 IP"]
            channel --> demux --> policy --> dialer
        end
    end
    rdp -->|"TCP :3389（标准 RDP）"| channel
    dialer --> intranet["内网服务"]
```

## 安装

从[最新发布版本](https://github.com/laplacesc/rdp-tunnel/releases/latest)下载安装包，或用 GitHub CLI 下载并校验（macOS，Apple Silicon）：

```bash
gh release download --repo laplacesc/rdp-tunnel -p 'rdp-tunnel_*_darwin_arm64.dmg' -p 'rdp-tunnel_*_checksums.txt'
shasum -a 256 --check --ignore-missing rdp-tunnel_*_checksums.txt
```

| 文件 | 说明 |
| --- | --- |
| `rdp-tunnel_<version>_darwin_arm64.dmg` | macOS（Apple Silicon）安装镜像 |
| `rdp-tunnel_<version>_darwin_arm64.zip` | macOS 应用压缩包 |
| `rdp-tunnel_<version>_windows_amd64.zip` / `.exe` | Windows 控制端（x64） |
| `win-agent_<version>_windows_amd64.zip` | 被控端 win-agent（x64） |
| `win-agent_<version>_windows_arm64.zip` | 被控端 win-agent（ARM64） |
| `rdp-tunnel_<version>_checksums.txt` | 以上文件的 SHA-256 校验值 |

macOS 应用未经公证，首次打开时请右键选择“打开”。

### 构建 macOS 原生应用（`RdpTunnelDesktop.app`）

```bash
./scripts/build-macos-app.sh release
open dist/RdpTunnelDesktop.app
```

### 构建 Windows Agent（`win-agent.exe`）

在 Windows 上构建，或在 macOS 上通过 `cargo xwin` 交叉编译：
```powershell
cargo build -p win-agent --release --target x86_64-pc-windows-msvc
# 可选：ARM64
cargo build -p win-agent --release --target aarch64-pc-windows-msvc
```

## 使用

### CLI

`win-agent.exe` 在目标 Windows 会话内运行后：
```bash
cargo run -p client-core --bin rdptun-cli -- \
  --host 10.0.0.5 \
  --port 3389 \
  --user Administrator \
  --password '...' \
  --tls insecure \
  --socks5 127.0.0.1:1080
```
CLI 通过 IronRDP 建立连接，注册 `rdptun` 静态虚拟通道，关闭视频输出，与 `win-agent` 完成 `HELLO` / `HELLO_ACK` 握手，并记录 `PING` / `PONG` 心跳。如果其他 RDP 客户端（例如 Microsoft Windows App）接管了该会话，CLI 会打印具体的 `ErrorInfo` 断开分类，便于验证 `OtherConnection -> Yielded` 流程。

### Windows Agent

双击 `win-agent.exe` 会静默启动到 Windows 系统托盘，不显示控制台窗口（日志写入 `%APPDATA%\rdp-tunnel\win-agent.log`）。点击或右键托盘图标，可查看连接状态与活跃流数量、重新连接通道、打开 `agent.toml`、查看日志、切换 `Start with Windows`（`HKCU\...\Run`），通过 `Language` 子菜单切换托盘语言（跟随系统 / 简体中文 / English，保存在 `HKCU\Software\RdpTunnelAgent\Language`，不影响活跃连接），或正常退出。
命令行参数：`--no-tray`（无托盘，日志输出到 stderr）、`--log-file <PATH>`、`--config <PATH>`、`--install-autostart`、`--remove-autostart`。

主机已连接时，可在控制端主机详情页点击「注销」，由 Agent 注销远程 Windows 会话，远程桌面黑屏或无法操作时也可以尝试。注销会关闭远端所有程序，未保存的内容会丢失；之后隧道保持断开，不会自动重连。Agent 版本过旧时该按钮不可用，需要先更新 Agent；下次登录后要让隧道自动可用，请开启 Agent 的 `Start with Windows`。

### Windows Agent 出口策略（`agent.toml`）

`win-agent.exe` 读取 `%APPDATA%\rdp-tunnel\agent.toml`（保存后自动重载；在托盘菜单中选择 **Open Config** 时，若文件不存在会创建默认模板）：
```toml
channel_name = "rdptun"
connect_timeout_ms = 10000
max_streams = 256
log_level = "info"

[policy]
allowed_cidrs = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fc00::/7"]
allowed_domains = []
allowed_ports = []              # 为空表示允许所有端口
denied_cidrs = ["169.254.0.0/16", "fe80::/10"]
allow_loopback = false          # 拒绝 127.0.0.0/8、::1 和 ::ffff:127.x
allow_metadata = false          # 拒绝 169.254.169.254 / 169.254.0.0/16
allow_all = false
```

## 发布新版本

把各处版本号改成新版本（`Cargo.toml`、`apps/windows/package.json`、`apps/windows/src-tauri/Cargo.toml`、`apps/windows/src-tauri/tauri.conf.json`、`scripts/build-macos-app.sh`，以及两个 `Cargo.lock` 和 `package-lock.json`），编写 `docs/releases/<tag>.md`，推送到 `main` 后再推送 tag。CI 会构建 macOS 与 Windows 全部安装包，生成 `rdp-tunnel_<version>_checksums.txt` 并创建 GitHub Release：
```bash
# docs/releases/v1.0.3.md：正文从二级标题开始，整个文件作为发布说明；Release 标题自动写成 “<tag> — <发布日期>”
node scripts/check-release-notes.mjs v1.0.3
git tag v1.0.3
git push origin v1.0.3
```
tag 与 `Cargo.toml` 版本号不一致，或发布说明缺失、不符合[模板](https://githubstart.com/zh-Hans/guides/github-release-notes-template/)时，CI 会直接失败，不会发布。`v1.0.3-rc1` 这类带后缀的 tag 会发布为预发布版本（Pre-release），不会成为 Latest。

## 真机验证清单（Task 2.3）

正式使用前，请在真实 Windows 主机上完成以下验证：
1. 在目标 Windows 用户会话内启动 `win-agent.exe`。
2. 在 macOS 上运行 `rdptun-cli`，确认出现 `rdptun handshake complete` 和 `PONG` 心跳。
3. `rdptun-cli` 保持连接时，用 Microsoft Windows App 登录同一 Windows 账号：
   - 确认 `rdptun-cli` 输出 `OtherConnection` / `LOGOFF_BY_OTHERCONNECTION`，并进入 `Yielded` 状态，不与交互式会话争抢。
4. 关闭 Microsoft Windows App，在菜单栏弹出面板中手动点击重新连接：
   - 确认 `rdptun` 以新的 `generation` ID 重新握手，并正常恢复转发。
5. 验证 SSH（`-p 2222`）、HTTP（`curl --socks5-hostname`）以及持续 50 MiB 以上的传输，不出现 OOM 或流控死锁。

## 使用技巧与从 FreeRDP + RDPFlux（`~/.rdp-tunnel`）迁移

| FreeRDP + RDPFlux（`~/.rdp-tunnel`） | RDP Tunnel Desktop |
| --- | --- |
| `sdl-freerdp` + 自定义 `librdp2tcp-client.dylib` | 内置 headless IronRDP（`RdpTunnelDesktop.app` / Windows Tauri 应用） |
| `client.json`（`local_forwards`、`socks`）+ `ctl.sh` | 控制台中按主机配置 TCP/SOCKS5 规则（可在线新增/启停/删除而不中断 RDP，内置跨主机端口冲突检查） |
| `win-python` + 通过 `\\tsclient\tunnel` 运行的 `RDPFlux` + `start-agent.bat` | 单个独立的 `win-agent.exe`，带系统托盘与 `Start with Windows`（`HKCU\...\Run`） |
| `--allow-target 10.0.0.0/8:* ...` 命令行参数 | 支持热重载的 `%APPDATA%\rdp-tunnel\agent.toml`（`allowed_cidrs`、`allowed_domains`、`allowed_ports`、`denied_cidrs`） |

### `curl`、`git` 与代理环境变量注意事项
- **Shell 中的 `http_proxy` / `no_proxy` 干扰**：如果 shell 设置了 `http_proxy`/`https_proxy`，或在 `no_proxy` 中包含 RFC1918 网段，访问本地 TCP 转发端口时请加 `--noproxy "*"`，配合 `--socks5-hostname` 时请加 `--noproxy ""`：
  ```bash
  curl --noproxy "*" -Ik https://gitlab.internal.example:4433/
  curl --noproxy "" --socks5-hostname 127.0.0.1:1080 -I http://10.0.0.10:8081/
  ```
- **通过 SOCKS5（`socks5h`，远程解析 DNS）或 `/etc/hosts` + 本地转发使用 Git**：
  ```bash
  git -c http.proxy=socks5h://127.0.0.1:1080 ls-remote https://gitlab.internal.example:4433/<group>/<repo>.git
  ```
- **macOS 上的非特权端口 / AirPlay 端口冲突**：请绑定非 root 的高位端口（例如用 `8088` 代替 `80`，用 `17000` 代替 macOS AirPlay 占用的 `7000`）。

## 维护者

[@laplacesc](https://github.com/laplacesc)

## 贡献

问题请提交到 [GitHub issues](https://github.com/laplacesc/rdp-tunnel/issues)。欢迎提交 PR。CI 会检查设计令牌是否为最新、运行测试，并构建 macOS 与 Windows 安装包。可在本地运行以下检查：

```bash
node scripts/gen-tokens.mjs --check
cargo test --workspace --exclude win-agent
cargo test -p win-agent
```

## 许可证

[MIT](LICENSE) © laplacesc

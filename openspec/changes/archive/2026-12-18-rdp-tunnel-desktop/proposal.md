# Proposal

## Why

当前在仅开放 TCP `3389`（RDP）的隔离内网环境中，通过 FreeRDP 静态虚拟通道 + `RDPFlux` 转发内网服务存在明显运维负担：macOS 需随 FreeRDP 升级反复手工编译并打补丁 `librdp2tcp-client.dylib`，每次必须开启远程桌面窗口并挂载 `/drive` 共享盘、携带嵌入式 Windows Python 运行时并手动启动 Agent，且多主机与断线重连管理繁琐。我们需要一套不依赖 FreeRDP、不弹出远程桌面窗口、零外部运行时的独立双端桌面应用，让本机与被控机各自启动应用即可稳定打通内网 TCP 转发与 SOCKS5 代理。

## What Changes

- 引入纯 Rust 自研二进制多路复用隧道协议（`crates/proto`），运行于 RDP 静态虚拟通道（SVC），取代旧方案的 `RDPFlux`（不兼容 `R2TP` 协议），消除通道压缩标志与 raw/PDU 嗅探等补丁负担。
- 构建共享控制端核心引擎（`crates/client-core`），基于 `IronRDP` 实现无头（Headless）RDP 连接与 NLA/CredSSP 认证、发送 `SuppressOutputPdu` 抑制画面帧、支持多主机并行本地 TCP 转发、SOCKS5 代理及运行时热增删转发规则。
- 实现基于 RDP `ErrorInfo` 的断线分级状态机：网络闪断或休眠唤醒时指数退避自动重连；检测到被其他远程桌面（如 Microsoft Windows App）接管会话时自动进入让位暂停（`Paused`）状态并通知用户，避免双方互踢死循环，待用户关闭远程桌面后一键恢复。
- 新增无依赖单文件 Windows 被控端（`crates/win-agent`）：内置单例互斥锁、监听 WTS 会话连接事件并自动重建虚拟通道、默认放行回环与 RFC1918 内网段（支持同目录 `agent.toml` 热重载覆写）、提供系统托盘状态及免管理员权限的 `HKCU\...\Run` 登录自启开关。
- 提供双平台控制端桌面应用（均复用 `client-core` 与统一视觉设计系统）：
  - **统一 UI 设计资产**（`design/DESIGN.md` + `design/stitch/`）：基于 **StyleKit** 选型定稿风格规范与 Design Tokens，通过 **Stitch** 创建 Design System 与高保真界面原型指导双端实现。
  - **macOS 控制端**（`apps/macos` + `crates/client-ffi`）：SwiftUI 菜单栏常驻 + 按需主控台窗口，通过 UniFFI 调用 Rust 核心，映射共享 Design Tokens，凭据存入 macOS Keychain。
  - **Windows 控制端**（`apps/windows`）：Tauri 2 系统托盘常驻 + 按需主控台窗口，直接调用 `client-core`，遵循共享 Design Tokens 并通过 StyleKit 规则校验，凭据存入 Windows Credential Manager。
- **明确非目标（Out of Scope）**：不提供远程桌面画面渲染与键鼠控制；不提供远程命令执行（`exec`）或文件传输能力；不注册 Windows 系统服务（Service）。

## Capabilities

### New Capabilities
- `tunnel-protocol`: 基于 RDP 静态虚拟通道的二进制多路复用隧道协议，覆盖帧格式、会话代次握手、流生命周期、流控背压与心跳保活。
- `headless-rdp-transport`: 基于 IronRDP 的无头 RDP 会话管理，覆盖 TLS/NLA 认证、图形输出抑制、自定义 SVC 通道挂载，以及区分网络闪断与会话抢占的自动重连/让位状态机。
- `port-forwarding`: 控制端本地 TCP 端口转发、SOCKS5 代理（含远端域名解析）、多主机端口冲突校验与运行时热增删转发规则。
- `windows-agent`: Windows 被控端单文件可执行程序，覆盖单实例保护、WTS 会话通知与 SVC 自动重连、默认回环+RFC1918 出站目标策略与 `agent.toml` 热加载、系统托盘及用户态登录自启。
- `desktop-controller`: macOS（SwiftUI + UniFFI）与 Windows（Tauri 2）双平台控制端应用，覆盖托盘/菜单栏常驻、按需主控台窗口、多主机与规则管理、系统安全凭据存储、抢占让位通知与实时流量/日志视图。

### Modified Capabilities
<!-- 无既有能力变更 -->

## Impact

- **仓库结构**：初始化为 Rust Workspace（`crates/proto`、`crates/client-core`、`crates/client-ffi`、`crates/win-agent`）、共享 UI 设计资产（`design/DESIGN.md`、`design/stitch/`）搭配双端桌面外壳（`apps/macos` SwiftUI 工程、`apps/windows` Tauri 2 工程）。
- **核心依赖**：引入 `IronRDP` 系列 crate（无头连接/会话/SVC）、`tokio`、`uniffi`、`windows`（WTS/托盘/注册表）、`keyring` 及 Tauri 2。
- **系统边界与安全**：仅使用标准 TCP `3389` 与 Windows 原生 NLA 认证，不开放新端口、不需要被控机管理员权限；被控机首次需部署单个 `win-agent.exe` 文件。
- **验证方式**：优先以无头 CLI + 最小 `win-agent.exe` 在真实 Windows 目标机上完成 Spike，验证 IronRDP 无头 SVC 通信、抢占 `ErrorInfo` 码值与断线重连恢复；随后完成 StyleKit + Stitch 视觉设计系统与原型定稿，再展开双端 GUI 实现与 StyleKit 规则校验。

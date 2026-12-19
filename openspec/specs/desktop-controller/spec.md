# desktop-controller Specification

## Purpose

Defines the desktop controller user experience across macOS and Windows clients, including tray/menu-bar residency, on-demand management window, multi-host and rule administration, OS credential vaulting, takeover notifications, and live diagnostics.

## Requirements

### Requirement: Tray and menu-bar residency with on-demand management window
The desktop controller SHALL run as a lightweight background resident in the macOS menu bar and the Windows system tray, showing per-host connection state and quick connect, disconnect, and resume actions, while opening the full management window only on demand.

#### Scenario: Closing the management window keeps tunnels running
- **WHEN** the user closes the management window while one or more host tunnels are active
- **THEN** the application stays running in the menu bar or system tray without interrupting active tunnels or forwarded ports

#### Scenario: Quick resume from menu bar or system tray
- **WHEN** a host enters paused (yielded) state after an interactive remote desktop takeover
- **THEN** the menu bar or tray menu marks that host as paused and offers a one-click Resume action to reconnect the tunnel

### Requirement: Multi-host profile and forwarding rule management
The desktop controller SHALL allow users to create, edit, delete, connect, and disconnect multiple Windows host profiles (host, port, username, optional domain, certificate policy, local TCP forward rules, and optional SOCKS5 listener) from the management window and persist non-secret configuration locally.

#### Scenario: Persist host profile without writing plaintext passwords
- **WHEN** the user saves a host profile with RDP credentials
- **THEN** the application stores host metadata and forwarding rules in its local configuration file and stores the password exclusively in the operating system credential vault (macOS Keychain or Windows Credential Manager)

#### Scenario: Manage forwarding rules live on a connected host
- **WHEN** the user adds, toggles, or deletes a forwarding rule in the management window for a connected host
- **THEN** the controller applies the change dynamically to the active tunnel and reflects the updated bind status or port-conflict error immediately in the UI

### Requirement: Takeover and error user notifications
The desktop controller SHALL emit native OS notifications when a tunnel is yielded due to remote desktop takeover or encounters a non-recoverable authentication or certificate error.

#### Scenario: Interactive remote desktop takes over an active tunnel
- **WHEN** the transport reports a session-takeover pause event for a host
- **THEN** the controller sends a native OS notification identifying the host and explaining that the tunnel is paused until manually resumed

#### Scenario: Authentication failure stops retries and informs the user
- **WHEN** the RDP server rejects the stored credentials during NLA authentication
- **THEN** the controller halts automatic retries to avoid account lockout, marks the host in authentication-error state, and prompts the user to update credentials

### Requirement: Live connection telemetry and log viewer
The desktop controller SHALL display real-time per-host status (disconnected, connecting, connected, reconnecting, paused, error), active stream counts, cumulative bytes sent and received, and a searchable/exportable recent log view in the management window.

#### Scenario: User inspects live status and logs while troubleshooting
- **WHEN** the user opens a host detail view in the management window during active traffic or after a failed connection
- **THEN** the UI shows current connection state, active listener endpoints, live byte counters, and timestamped connection and forwarding logs without exposing passwords

### Requirement: Cross-platform functional parity
Both the macOS controller application and the Windows controller application MUST expose equivalent core host management, forwarding, SOCKS5, credential vaulting, takeover yielding, and telemetry capabilities backed by the shared core engine.

#### Scenario: Same host profile schema works across macOS and Windows controllers
- **WHEN** a user configures equivalent host profiles and forwarding rules on the macOS controller and the Windows controller
- **THEN** both applications establish headless tunnels to the same Windows agent and deliver identical forwarding, SOCKS5, and takeover-yield behavior

### Requirement: Unified design system and visual consistency
Both the macOS and Windows desktop controllers MUST implement a shared visual design system derived from StyleKit (`design/DESIGN.md`) and prototyped in Stitch (`design/stitch/`), maintaining consistent information hierarchy and status semantics across platforms. The design system MUST define a light and a dark variant of every color token, and both controllers MUST implement both variants.

#### Scenario: Consistent status semantics and tokens across platforms
- **WHEN** a host transitions across disconnected, connecting, connected, reconnecting, paused (yielded), authentication-error, or certificate-error states
- **THEN** both the macOS SwiftUI UI and the Windows Tauri 2 UI render matching semantic status indicators, layout hierarchy, and design tokens defined in `design/DESIGN.md` for the active theme

#### Scenario: Same theme looks equivalent on both platforms
- **WHEN** both controllers render the same theme (light or dark)
- **THEN** each surface (window background, sidebar, cards, log panel, hairlines, primary/secondary/tertiary text, accent and status colors) uses the token value defined for that theme in `design/DESIGN.md`

#### Scenario: Web UI code conforms to selected StyleKit rules
- **WHEN** the Windows Tauri 2 controller frontend is validated against StyleKit (`stylekit_lint_code`)
- **THEN** the UI code passes the selected style's lint rules without blocking visual or token violations, and the macOS SwiftUI `DesignTokens` layer mirrors the same token definitions


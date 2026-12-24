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

### Requirement: Platform-native design system with shared semantics
Both desktop controllers MUST take every color, typography, spacing and radius value from `design/tokens.json`, each from its own platform set: macOS-native on macOS and Fluent 2 on Windows. Both MUST keep the same information hierarchy, semantic surfaces and status semantics, and implement the light and dark variant of every color token.

#### Scenario: Consistent status semantics across platforms
- **WHEN** a host transitions across disconnected, connecting, connected, reconnecting, paused (yielded), authentication-error, or certificate-error states
- **THEN** both the macOS SwiftUI UI and the Windows Tauri 2 UI show the same localized status label with the color of the status role defined for that state in `design/tokens.json`, in the same position of the layout hierarchy

#### Scenario: Each platform renders its own token set
- **WHEN** both controllers render the same theme (light or dark)
- **THEN** each surface (window background, sidebar, cards, log panel, strokes, primary/secondary/tertiary text, accent and status colors) on macOS uses the `mac` value and on Windows uses the `win` value defined for that theme in `design/tokens.json`

#### Scenario: Platform-native typography
- **WHEN** the controllers render headings and body text
- **THEN** the macOS controller uses the system font (SF Pro) and the Windows controller uses Segoe UI Variable, and neither uses a serif typeface

### Requirement: Sign out the remote Windows session
Both desktop controllers SHALL offer a "注销" / "Sign Out" action in the detail header of a connected host. The action SHALL be enabled only when the connected agent supports sign-out and no sign-out is pending. When the agent does not support it, the disabled action SHALL explain that the agent needs an update.

#### Scenario: Agent supports sign-out
- **WHEN** the user views a connected host whose agent supports sign-out
- **THEN** the header shows an enabled Sign Out action next to Disconnect

#### Scenario: Agent is too old
- **WHEN** the user views a connected host whose agent completed the handshake without sign-out support
- **THEN** the action is disabled, and its tooltip says that the Windows agent must be updated

#### Scenario: Host is not connected
- **WHEN** the host is disconnected, connecting, reconnecting, paused or in an error state
- **THEN** the header shows no Sign Out action

### Requirement: Sign-out requires confirmation
Activating Sign Out SHALL open a confirmation dialog that names the host and warns that all programs in the remote session are closed and unsaved work is lost. The request SHALL be sent only after the user confirms, and the destructive button SHALL NOT be the default.

#### Scenario: Cancel
- **WHEN** the user cancels the confirmation
- **THEN** nothing is sent and the tunnel stays connected

#### Scenario: Confirm
- **WHEN** the user confirms
- **THEN** the controller sends the sign-out request, and the action is disabled and shows that sign-out is in progress

### Requirement: Sign-out outcome is visible
The controller SHALL record the sign-out request and its outcome in the host log. If the agent refuses, or the session is still connected 30 seconds after the request, the host detail view SHALL show the failure and its reason, and the action SHALL become available again.

#### Scenario: Sign-out succeeds
- **WHEN** the remote session ends after the request
- **THEN** the host shows as disconnected and the log states that the session ended after a sign-out request

#### Scenario: Agent reports a refusal
- **WHEN** the agent replies that Windows refused the sign-out
- **THEN** the detail view shows the reason, the tunnel stays connected, and the user can try again

#### Scenario: Session does not end
- **WHEN** the session is still connected 30 seconds after the request
- **THEN** the detail view states that the sign-out did not finish, and the user can try again

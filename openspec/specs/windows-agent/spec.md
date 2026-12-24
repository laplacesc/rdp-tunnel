# windows-agent Specification

## Purpose

Defines the standalone Windows user-session agent executable that bridges the RDP static virtual channel to outbound internal TCP targets with single-instance safety, automatic reconnect recovery, egress target policy, tray controls, and user-level auto-start.

## Requirements

### Requirement: Standalone single-instance execution
The Windows agent MUST run as a single self-contained user-mode executable requiring neither Python nor administrator privileges, and MUST enforce a per-session single-instance mutex so duplicate launches do not compete for the same static virtual channel.

#### Scenario: Second instance launched in the same user session
- **WHEN** a user or startup trigger launches the agent while another agent instance is already running in the same Windows session
- **THEN** the second instance detects the existing session mutex, exits immediately without disturbing the active channel, and logs or notifies the duplicate launch

### Requirement: Automatic virtual channel attachment and session reconnect recovery
The Windows agent MUST monitor Windows session state changes and automatically open, close, and re-open the custom static virtual channel whenever an RDP client connects, disconnects, or reconnects to the session, without requiring manual restart or user logoff.

#### Scenario: Headless controller connects while agent is idling
- **WHEN** the agent is running in the background and a controller establishes an RDP session with the custom static virtual channel
- **THEN** the agent detects the remote connection event, opens the static virtual channel, completes the tunnel handshake, and begins servicing stream requests

#### Scenario: Session disconnects and later reconnects
- **WHEN** an active RDP tunnel disconnects (including temporary takeover by an interactive remote desktop client) and the controller later reconnects
- **THEN** the agent tears down old streams, closes the stale channel handle, waits for the new connection, and cleanly attaches to the fresh virtual channel handle

### Requirement: Egress target allowlist with default internal ranges and hot reload
The Windows agent MUST validate every stream open destination (resolving domain names on the Windows host before checking IP rules) against an egress policy that defaults to loopback (`127.0.0.0/8`, `::1/128`) and RFC1918 private networks (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), and SHALL support an optional co-located `agent.toml` policy file that hot-reloads without restarting the agent.

#### Scenario: Internal RFC1918 destination permitted by default
- **WHEN** no `agent.toml` file is present and the controller requests a stream to `10.0.0.20:22` or an internal hostname resolving to `192.168.1.50`
- **THEN** the agent allows the connection and opens the outbound TCP socket

#### Scenario: Public internet IP blocked by default
- **WHEN** no `agent.toml` overrides allow public targets and the controller requests a stream to a public IP address
- **THEN** the agent rejects the stream open request with a policy-denied error code and logs the denied target

#### Scenario: Hot reload of agent.toml updates policy live
- **WHEN** the user edits or creates `agent.toml` next to the executable to tighten or add allowed CIDR/port rules
- **THEN** the agent validates and applies the updated policy for subsequent stream open requests without terminating the active tunnel; if the file is syntactically invalid, the agent retains the previous valid policy and logs an error

### Requirement: System tray presence and user-level login auto-start
The Windows agent SHALL run silently in the Windows system tray displaying connection state and active stream count, provide menu actions to view logs, toggle user-level login auto-start (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, no UAC required), and exit cleanly.

#### Scenario: Toggle login auto-start without administrator privileges
- **WHEN** a standard Windows user enables or disables the auto-start option from the tray menu
- **THEN** the agent adds or removes its current-user Run registry entry without requesting elevation and reflects the updated state in the tray menu

#### Scenario: Clean exit from tray menu
- **WHEN** the user selects Exit in the agent tray menu
- **THEN** the agent closes all active outbound TCP sockets, releases the virtual channel handle and single-instance mutex, removes its tray icon, and exits with status 0

### Requirement: Sign out its own Windows session on request
On a sign-out request from the controller, the Windows agent MUST ask Windows to sign out the session the agent runs in, and only that session. It MUST NOT require administrator privileges or a working desktop, and MUST log the request and its outcome.

#### Scenario: Sign out a session with an unusable desktop
- **WHEN** the session shows no picture or accepts no input, but the agent still answers over the tunnel, and a sign-out request arrives
- **THEN** the agent requests the sign-out from Windows without using the desktop or simulated input

#### Scenario: Other sessions are untouched
- **WHEN** several users are signed in to the same Windows host and one session's agent receives a sign-out request
- **THEN** only that agent's session is signed out

#### Scenario: Windows refuses the sign-out
- **WHEN** Windows returns an error for the sign-out
- **THEN** the agent logs the error, reports it to the controller, and keeps serving the tunnel

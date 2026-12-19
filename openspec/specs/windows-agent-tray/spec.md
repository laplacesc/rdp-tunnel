# windows-agent-tray Specification

## Purpose

Defines the silent, console-free default execution mode, notification-area icon and live status tooltip, interactive Win32 tray context menu, and persistent file logging for the Windows session agent (`win-agent.exe`).

## Requirements

### Requirement: Console-free default launch into the system tray
`win-agent.exe` MUST run as a Windows GUI-subsystem application that does not open or flash a command-line console window when launched directly by a user or via Windows login auto-start, and MUST enable the system tray icon and WTS session notification listener by default without requiring `--tray`.

#### Scenario: User double-clicks win-agent.exe in File Explorer
- **WHEN** a user launches `win-agent.exe` with no arguments on Windows
- **THEN** no console window is created or shown, the agent starts in the background, and its icon appears in the Windows notification area (system tray)

#### Scenario: Legacy --tray flag and headless --no-tray override
- **WHEN** `win-agent.exe` is invoked with `--tray`
- **THEN** it behaves identically to the default tray-enabled launch for backwards compatibility
- **WHEN** `win-agent.exe` is invoked with `--no-tray`
- **THEN** it runs without creating a tray icon while still servicing the virtual channel until terminated

#### Scenario: CLI utility flags invoked from a terminal
- **WHEN** a user runs `win-agent.exe --help`, `--install-autostart`, or `--remove-autostart` from an existing terminal (`cmd.exe` or PowerShell)
- **THEN** the agent attaches to the parent console if present, prints the command output, and exits with status 0 (or non-zero on error) without registering a tray icon

### Requirement: Visible tray icon and live status tooltip
The agent MUST register a visible icon in the Windows notification area and keep the tray tooltip updated to reflect the current virtual channel state (`Waiting for RDP` or `Connected`) and active proxied stream count, rendered in the agent's resolved UI language.

#### Scenario: Agent idling before controller connects
- **WHEN** `win-agent.exe` is running and no controller is currently attached to the `rdptun` virtual channel
- **THEN** the system tray shows a visible icon and hovering over it displays a tooltip indicating the agent is waiting for an RDP connection

#### Scenario: Controller connects and opens forwarded streams
- **WHEN** a controller completes the `rdptun` handshake and opens active TCP streams through the agent
- **THEN** the tray tooltip and menu status line update to show the `Connected` state and current active stream count, returning to `Waiting for RDP` when the session disconnects

#### Scenario: Tooltip in Chinese
- **WHEN** the agent's language resolves to Simplified Chinese and no controller is attached
- **THEN** the tray tooltip reads "RDP Tunnel Agent — 等待 RDP 连接"

### Requirement: Interactive tray context menu
Right-clicking (or activating) the agent's tray icon MUST display a native Windows popup context menu with actionable options instead of immediately exiting the process. All menu labels MUST be rendered in the agent's resolved UI language.

#### Scenario: Context menu displays status and all required actions
- **WHEN** the user right-clicks the `win-agent.exe` tray icon
- **THEN** a native popup menu opens at the cursor position containing:
  1. A non-clickable status item showing current state and active stream count
  2. `Reconnect` (reopens the virtual channel immediately)
  3. `Open Config` (opens `agent.toml` in the system default editor, creating a commented default file if it does not yet exist)
  4. `View Logs` (opens the persistent agent log file)
  5. `Start with Windows` (checked toggle item reflecting current `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registration)
  6. `Language` (submenu with radio items Follow System / 简体中文 / English, the current preference checked)
  7. `Exit` (cleanly shuts down the agent)

#### Scenario: Clicking away dismisses the menu cleanly
- **WHEN** the tray popup menu is open and the user clicks elsewhere on the desktop or presses Escape
- **THEN** the popup menu closes cleanly without triggering any action or exiting the agent

#### Scenario: Reconnect triggered from tray menu
- **WHEN** the user selects `Reconnect` in the tray menu while a session is active or while the agent is waiting in the channel retry loop
- **THEN** the agent tears down any current channel session or wakes immediately from backoff and attempts to open the `rdptun` virtual channel

#### Scenario: Open Config creates default template when absent
- **WHEN** the user selects `Open Config` and the configured `agent.toml` file does not exist
- **THEN** the agent creates the parent directory and writes a valid commented default `agent.toml` file before opening it in the default editor, without interrupting active streams

#### Scenario: Toggle Start with Windows without UAC
- **WHEN** the user clicks `Start with Windows` in the tray menu
- **THEN** the agent adds or removes its `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` entry (`RdpTunnelAgent`) without requiring administrator privileges, and the next time the menu opens the checkmark reflects the updated registry state

#### Scenario: Select a language from the tray menu
- **WHEN** the user selects an option in the `Language` submenu
- **THEN** the agent persists the choice without requiring administrator privileges, updates the tooltip immediately, renders the next opened menu in the resolved language with the selected option checked, and does not interrupt the virtual channel or active streams

#### Scenario: Clean Exit responds immediately in any state
- **WHEN** the user selects `Exit` in the tray menu (whether a tunnel is active or the agent is waiting for an RDP channel)
- **THEN** the agent immediately cancels any active streams or retry wait, closes the virtual channel handle, removes the tray icon from the notification area, releases the single-instance mutex, and exits with status 0

### Requirement: Persistent file logging for console-free operation
Because `win-agent.exe` runs without a console window, it MUST write structured runtime logs to a persistent log file by default (`%APPDATA%\rdp-tunnel\win-agent.log`, overridable via `--log-file <PATH>`) so that `View Logs` always opens current diagnostics.

#### Scenario: Default log file created on startup
- **WHEN** `win-agent.exe` starts without `--log-file`
- **THEN** it creates `%APPDATA%\rdp-tunnel\` if needed and appends timestamped logs to `%APPDATA%\rdp-tunnel\win-agent.log`

#### Scenario: View Logs opens the active log file
- **WHEN** the user selects `View Logs` from the tray menu
- **THEN** Windows opens the active log file path using the default `.log`/text viewer via the Windows shell

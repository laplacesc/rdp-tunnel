# app-settings Specification

## Purpose

Defines where the macOS and Windows desktop controllers keep their settings, how users open them, and how setting changes, failures and the macOS Dock icon behave.

## Requirements

### Requirement: Settings live in one place
Each controller SHALL show its application settings only on its settings surface. On macOS these are, in order, Launch at Login and Keep in Dock When Closed under "通用" / "General", then Appearance and Language under "外观与语言" / "Appearance & Language". Windows has the same groups without Keep in Dock When Closed. Every setting SHALL have a visible text label.

#### Scenario: macOS settings content
- **WHEN** the user opens Settings on macOS
- **THEN** all four settings are visible in their two groups without scrolling or switching tabs

#### Scenario: Windows settings content
- **WHEN** the user opens Settings on Windows
- **THEN** the page shows Launch at Login, Appearance and Language, each with its current value

#### Scenario: Old locations are cleared
- **WHEN** the user views the sidebar footer on either controller or the macOS menu-bar popover
- **THEN** no theme, language, Dock icon or launch-at-login control is shown there

### Requirement: Settings entry points
The management window's sidebar footer SHALL be a single row with a Settings button on the left, labeled "设置" / "Settings". On macOS, the menu-bar popover footer and the application menu SHALL also offer "设置" / "Settings", and ⌘, SHALL open Settings while the application is active.

#### Scenario: Open from the macOS popover
- **WHEN** no controller window is open and the user clicks "设置" in the menu-bar popover
- **THEN** the Settings window opens in front of other applications and the console stays closed

#### Scenario: Open by keyboard on macOS
- **WHEN** the console is active and the user presses ⌘,
- **THEN** the Settings window opens

### Requirement: Separate settings window on macOS
On macOS, Settings SHALL be a separate window sized to its content. At most one Settings window SHALL exist, and opening Settings again SHALL bring it to the front. Closing it SHALL NOT quit the application or affect tunnels.

#### Scenario: Already open
- **WHEN** the Settings window is behind the console and the user clicks "设置" in the sidebar
- **THEN** the existing Settings window comes to the front and no second one appears

#### Scenario: Close with tunnels running
- **WHEN** a host is connected and the user closes the Settings window
- **THEN** the application keeps running and the host stays connected

### Requirement: Settings page on Windows
On Windows, Settings SHALL replace the host detail in the main pane while the sidebar stays visible. The Settings button SHALL be shown as selected and no host SHALL be shown as selected. Selecting any host SHALL leave the page and show that host.

#### Scenario: Return to the same host
- **WHEN** the user opens Settings while viewing host A and then clicks host A in the sidebar
- **THEN** host A's detail is shown again and the Settings button is no longer selected

#### Scenario: No hosts configured
- **WHEN** no host exists and the user clicks "设置"
- **THEN** the Settings page is shown instead of the empty state

#### Scenario: Add a host from the Settings page
- **WHEN** the user adds a host while the Settings page is open and saves it
- **THEN** the new host's detail is shown

### Requirement: Changes apply immediately and failures are shown in place
A changed setting SHALL take effect and be saved at once, with no Save button. If a change cannot be saved, the control SHALL return to the value in effect, and the reason SHALL be shown in the window where the change was made.

#### Scenario: Change the language in Settings
- **WHEN** the user selects English while the UI is in Simplified Chinese
- **THEN** the settings surface, including the macOS window title, switches to English without closing

#### Scenario: Launch at Login is refused
- **WHEN** the user turns on "登录时启动" and macOS refuses the registration
- **THEN** the switch returns to off and the Settings window shows the reason

### Requirement: Launch at login on Windows
On Windows, "登录时启动" / "Launch at Login" SHALL default to off and SHALL apply to the current user without administrator rights. A login start SHALL place the controller in the notification area without showing its window. Any other start SHALL show the window.

#### Scenario: Sign in with the setting on
- **WHEN** the setting is on and the user signs in to Windows
- **THEN** the controller's tray icon appears and no window opens

#### Scenario: Starting the app again on Windows
- **WHEN** the controller is already running, with its window hidden or minimized, and the user starts it again
- **THEN** the running controller's window is shown and focused, and no second controller or tray icon remains

#### Scenario: Turned off
- **WHEN** the user turns the setting off and signs in again
- **THEN** the controller does not start

#### Scenario: Executable moved
- **WHEN** the setting was turned on and the executable is then moved and started from its new location
- **THEN** the setting reads as off, and turning it on registers the new location

### Requirement: Dock icon preference on macOS
"关窗后保留程序坞图标" / "Keep in Dock When Closed" SHALL default to on. The Dock icon SHALL be visible while the console or the Settings window is open. When both are closed, it SHALL be visible only if the preference is on.

#### Scenario: Turn off while Settings is open
- **WHEN** only the Settings window is open and the user turns the preference off
- **THEN** the window stays open and active with the Dock icon visible, and the icon disappears once the window is closed

#### Scenario: One of two windows closes
- **WHEN** the preference is off, both windows are open, and the user closes one of them
- **THEN** the Dock icon stays visible until the other is closed too

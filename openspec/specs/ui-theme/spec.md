# ui-theme Specification

## Purpose
Lets users run the macOS and Windows desktop controllers in a light or dark appearance, defaulting to the operating system appearance and tracking it live.

## Requirements

### Requirement: Theme preference with follow-system default
The macOS controller and the Windows controller SHALL each offer a theme preference with exactly three options: Follow System, Light, and Dark. The default for a fresh install or a configuration without the preference SHALL be Follow System.

#### Scenario: Fresh install follows system
- **WHEN** a user launches a controller for the first time
- **THEN** the theme preference is Follow System and the theme control shows that option as selected

#### Scenario: Existing configuration upgrades without a theme field
- **WHEN** the controller loads a configuration written by a version that had no theme preference
- **THEN** the file loads without error and the theme preference is Follow System

### Requirement: Follow System tracks OS appearance live
When the preference is Follow System, the controller SHALL render the light theme while the OS appearance is light and the dark theme while it is dark, and SHALL switch within one second of an OS appearance change without restart.

#### Scenario: OS switches from light to dark
- **WHEN** the preference is Follow System and the OS appearance changes from light to dark (manually or by an automatic schedule)
- **THEN** the management window, the menu-bar popover or tray-launched window, and any open sheet or dialog switch to the dark theme without restarting the application

#### Scenario: Explicit choice ignores OS appearance
- **WHEN** the preference is Light and the OS appearance changes to dark
- **THEN** the controller stays in the light theme

### Requirement: Live theme switching without interrupting tunnels
Changing the theme preference SHALL apply immediately to all open controller windows without restarting the application and without disconnecting, pausing, or rebinding any tunnel, forwarder, or SOCKS5 listener.

#### Scenario: Switch theme while connected
- **WHEN** a host tunnel is connected and the user switches the theme from Dark to Light
- **THEN** all open controller UI surfaces render in the light theme and the host stays connected with the same streams and byte counters

### Requirement: Theme preference persists across restarts
The selected theme preference SHALL be stored locally and restored on the next launch before the first window is shown, so the window does not flash the other theme.

#### Scenario: Explicit choice survives restart
- **WHEN** the user selects Dark on a light OS and then quits and relaunches the controller
- **THEN** the first rendered frame of the management window is dark and the theme control shows Dark selected

### Requirement: Readable contrast in both themes
In both themes, primary body text SHALL meet a contrast ratio of at least 4.5:1 against its background, and status indicators SHALL remain distinguishable by both color and label text.

#### Scenario: Light theme text contrast
- **WHEN** the controller renders the light theme
- **THEN** primary text on the window background, sidebar, cards, and log panel measures at least 4.5:1 contrast

#### Scenario: Status remains identifiable without color
- **WHEN** a host is in the paused state in either theme
- **THEN** its indicator shows the localized status label in addition to the status color

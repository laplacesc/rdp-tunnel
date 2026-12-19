# ui-localization Specification

## Purpose
Lets users run the macOS controller, Windows controller, and Windows agent tray in Simplified Chinese or English, defaulting to the operating system language and overridable per application.

## Requirements

### Requirement: Language preference with follow-system default
Each application (macOS controller, Windows controller, Windows agent) SHALL offer a language preference with exactly three options: Follow System, 简体中文 (Simplified Chinese), and English. The default for a fresh install or a configuration without the preference SHALL be Follow System.

#### Scenario: Fresh install uses Follow System
- **WHEN** a user launches any of the three applications for the first time
- **THEN** the language preference is Follow System and the language control shows that option as selected

#### Scenario: Existing configuration upgrades without a language field
- **WHEN** the application loads a configuration file written by a version that had no language preference
- **THEN** the file loads without error and the language preference is Follow System

### Requirement: Follow System resolves from the OS preferred language
When the preference is Follow System, the application SHALL display Simplified Chinese if the operating system's first preferred UI language is any Chinese locale (for example `zh-Hans`, `zh-CN`, `zh-TW`, `zh-HK`), and English for every other locale.

#### Scenario: Chinese OS language
- **WHEN** the preference is Follow System and the OS first preferred language is `zh-Hans-CN`
- **THEN** the application UI renders in Simplified Chinese

#### Scenario: Non-Chinese OS language
- **WHEN** the preference is Follow System and the OS first preferred language is `ja-JP` or `en-US`
- **THEN** the application UI renders in English

### Requirement: Live language switching without interrupting tunnels
Changing the language preference SHALL re-render all visible UI text in the new language immediately, without restarting the application and without disconnecting, pausing, or rebinding any tunnel, forwarder, SOCKS5 listener, or agent virtual channel.

#### Scenario: Switch language while a host is connected
- **WHEN** a host tunnel is connected with active streams and the user switches the language from English to 简体中文
- **THEN** the popover/tray menu, management console, and any open sheet or dialog show Chinese text, and the host stays connected with the same streams and byte counters

#### Scenario: Agent switches language while connected
- **WHEN** the agent is connected and the user selects 简体中文 from the agent tray `Language` submenu
- **THEN** the tray tooltip and the next opened tray menu are in Chinese, and the virtual channel and active streams are not interrupted

### Requirement: Language preference persists across restarts
The selected language preference SHALL be stored locally per application and restored on the next launch.

#### Scenario: Explicit choice survives restart
- **WHEN** the user selects English on a Chinese OS and then quits and relaunches the application
- **THEN** the UI renders in English and the language control shows English selected

### Requirement: Complete coverage of user-facing text
In the selected language, the application SHALL render every user-facing label, button, menu item, placeholder, validation message, status name, confirmation dialog, empty state, and native OS notification (title and body). Host names, rule names, addresses, ports, file paths, protocol identifiers, and raw log lines SHALL be displayed as-is.

#### Scenario: Notification in Chinese
- **WHEN** the language resolves to Simplified Chinese and a host is paused by an interactive remote desktop takeover
- **THEN** the native OS notification title and body are in Chinese and include the host's name unchanged

#### Scenario: Status names localized consistently
- **WHEN** the language resolves to Simplified Chinese
- **THEN** every connection status (disconnected, connecting, connected, reconnecting, paused, authentication error, certificate error) is shown with the same Chinese term in the popover/tray, the host list, and the host detail header

#### Scenario: Engine log lines are not translated
- **WHEN** the user views the log panel with the language set to Simplified Chinese
- **THEN** log messages produced by the core engine appear in their original English text with localized column headers and controls

### Requirement: Pluralization and number formatting
Strings that include counts SHALL use grammatically correct forms for the selected language, and byte sizes SHALL keep the existing unit format (B, KB, MB, GB, TB) in both languages.

#### Scenario: Stream count in agent tooltip
- **WHEN** the agent is connected with 1 active stream
- **THEN** the English tooltip reads "RDP Tunnel Agent — Connected (1 stream)" and the Chinese tooltip reads "RDP Tunnel Agent — 已连接（1 个数据流）"

#### Scenario: Stream count plural in English
- **WHEN** the agent is connected with 4 active streams and the language is English
- **THEN** the tooltip reads "RDP Tunnel Agent — Connected (4 streams)"

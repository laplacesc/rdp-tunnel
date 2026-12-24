# Spec Delta

## MODIFIED Requirements

### Requirement: Version button in the sidebar footer
Both controllers SHALL show the running version as `v<major>.<minor>.<patch>` at the right end of the management window's one-row sidebar footer, beside the Settings button. The version text SHALL be a button whose tooltip reads "检查更新" / "Check for Updates" and whose accessibility label starts with that text followed by the running version, and names the newer version when one is available. The displayed version SHALL be the same value the update check compares against.

#### Scenario: Version is visible on launch
- **WHEN** the user opens the management window of controller version 1.1.1
- **THEN** the sidebar footer shows "v1.1.1" at its right end, and hovering it shows "检查更新"

#### Scenario: Version replaces the old footer text
- **WHEN** the user views the sidebar footer on either controller
- **THEN** the text "rdptun v1 · IronRDP" is no longer shown

#### Scenario: Long status text at minimum sidebar width
- **WHEN** the sidebar is at its minimum width and the button shows "检查失败：无法连接 GitHub"
- **THEN** the text is truncated on one line, its tooltip carries the full text, and the Settings button stays fully visible

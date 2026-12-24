# ui-interaction Specification

## Purpose

Defines interaction conventions shared by the macOS and Windows desktop controllers: labeled buttons, where destructive actions live and how they are confirmed, how the diagnostic log is presented, and consistent terminology across platforms.

## Requirements

### Requirement: Buttons carry a text label
Every button in the management window, its sheets and the settings surface SHALL show a visible text label, optionally with an icon. Only these may be icon-only: closing or dismissing a banner or sheet, and window chrome controls. Each icon-only control SHALL have an accessibility label and a hover tooltip in the selected language.

#### Scenario: Rule row actions are labeled
- **WHEN** the user views a forwarding rule row on either controller
- **THEN** the row's action button reads "编辑" / "Edit" as text, and no row button is an unlabeled pencil or trash icon

#### Scenario: Icon-only exception is still named
- **WHEN** a screen reader focuses the button that dismisses an error banner in the macOS popover
- **THEN** it announces the localized name for Dismiss, and hovering shows the same name as a tooltip

#### Scenario: Theme options are readable as text
- **WHEN** the user views the Appearance setting on either controller
- **THEN** its options read "跟随系统", "浅色" and "深色" / "Follow System", "Light" and "Dark" as text

### Requirement: Destructive actions live in the editor, not beside common actions
Deleting a host or a forwarding rule SHALL only be available from the bottom of that item's editor sheet. It SHALL be in red, state its consequence on one line, and be separated from Save and Cancel. The host detail header and rule rows SHALL NOT contain a delete action. Signing out the remote session acts on the live connection rather than on saved configuration, so it SHALL be in the host detail header.

#### Scenario: Header has no delete button
- **WHEN** the user views a host's detail header on either controller
- **THEN** the header offers Edit, Connect or Disconnect, and, while connected, Sign Out, and no Delete button

#### Scenario: Deleting a host from its editor
- **WHEN** the user opens a host's editor sheet
- **THEN** the bottom of the sheet shows a red "删除此主机…" / "Delete Host…" action with a one-line note that the tunnel and all its forwarding rules are removed, set apart from Save and Cancel

### Requirement: Destructive actions require confirmation
Activating a delete action SHALL open a confirmation dialog that names the item and the consequence. The item SHALL be removed only after the user confirms, and the destructive dialog button SHALL not be the default.

#### Scenario: Cancel keeps the host
- **WHEN** the user clicks Delete Host in the editor and then cancels the confirmation
- **THEN** the host, its rules and any active tunnel remain unchanged

#### Scenario: Confirm deletes a connected host
- **WHEN** the user confirms deleting a host that is currently connected
- **THEN** the tunnel is disconnected, its listeners are released, and the host disappears from the host list, the tray or menu-bar list, and the configuration file

### Requirement: Host and rule editing on both controllers
Both controllers SHALL let the user edit an existing host profile and an existing forwarding rule in a sheet that is pre-filled with the current values, using the same fields as the add sheet.

#### Scenario: Edit a host on Windows
- **WHEN** the user clicks Edit in a host's detail header on the Windows controller, changes the RDP port and saves
- **THEN** the host profile is saved with the new port and its stored password is kept unless a new one was entered

#### Scenario: Edit a rule on a connected host
- **WHEN** the user edits the local port of a forwarding rule on a connected host and saves
- **THEN** the controller applies the change to the active tunnel and the row shows the new bind status or a port-conflict error

### Requirement: Diagnostic log collapsed by default
The host detail view SHALL show the diagnostic log collapsed by default to one line with the latest entry's time, level and message. Expanding SHALL reveal the full log with filter and copy controls. A warning or error entry SHALL be identifiable by level text, not color alone.

#### Scenario: Default view
- **WHEN** the user selects a host in the management window
- **THEN** the forwarding rules use the space below the metrics, and the log shows only a one-line latest-entry summary with an expand control

#### Scenario: Expand to troubleshoot
- **WHEN** the user expands the log
- **THEN** the full timestamped log with its filter field and copy (redacted) action appears, and collapsing returns to the one-line summary

### Requirement: Same concept, same term across controllers
For each selected language, a concept SHALL use the same term on the macOS controller and the Windows controller, including metric titles, rule status text, and action labels.

#### Scenario: Agent metric title matches
- **WHEN** both controllers show the agent metric card in Simplified Chinese
- **THEN** both use the identical title

#### Scenario: Rule activity text matches
- **WHEN** a listening rule has 2 active streams and the language is Simplified Chinese
- **THEN** both controllers show the identical rule status text

# Spec Delta

## MODIFIED Requirements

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

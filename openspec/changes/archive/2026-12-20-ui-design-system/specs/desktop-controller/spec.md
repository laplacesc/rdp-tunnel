# Spec Delta

## REMOVED Requirements

### Requirement: Unified design system and visual consistency
**Reason**: It required identical token values on both platforms, taken from the StyleKit template `design/DESIGN.md` and the Stitch prototype, and validated by StyleKit lint. The Windows controller now uses a Fluent 2 style with its own values, so identical values and the StyleKit lint no longer apply.
**Migration**: Replaced by "Platform-native design system with shared semantics" below. Token values come from `design/tokens.json` (see the `ui-tokens` capability). The StyleKit lint check is dropped in favor of the token generator's `--check`.

## ADDED Requirements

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

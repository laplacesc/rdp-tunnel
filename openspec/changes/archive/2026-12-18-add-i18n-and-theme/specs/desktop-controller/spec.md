# Spec Delta

## MODIFIED Requirements

### Requirement: Unified design system and visual consistency
Both the macOS and Windows desktop controllers MUST implement a shared visual design system derived from StyleKit (`design/DESIGN.md`) and prototyped in Stitch (`design/stitch/`), maintaining consistent information hierarchy and status semantics across platforms. The design system MUST define a light and a dark variant of every color token, and both controllers MUST implement both variants.

#### Scenario: Consistent status semantics and tokens across platforms
- **WHEN** a host transitions across disconnected, connecting, connected, reconnecting, paused (yielded), authentication-error, or certificate-error states
- **THEN** both the macOS SwiftUI UI and the Windows Tauri 2 UI render matching semantic status indicators, layout hierarchy, and design tokens defined in `design/DESIGN.md` for the active theme

#### Scenario: Same theme looks equivalent on both platforms
- **WHEN** both controllers render the same theme (light or dark)
- **THEN** each surface (window background, sidebar, cards, log panel, hairlines, primary/secondary/tertiary text, accent and status colors) uses the token value defined for that theme in `design/DESIGN.md`

#### Scenario: Web UI code conforms to selected StyleKit rules
- **WHEN** the Windows Tauri 2 controller frontend is validated against StyleKit (`stylekit_lint_code`)
- **THEN** the UI code passes the selected style's lint rules without blocking visual or token violations, and the macOS SwiftUI `DesignTokens` layer mirrors the same token definitions

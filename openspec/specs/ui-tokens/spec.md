# ui-tokens Specification

## Purpose

Defines the single design-token source that both desktop controllers derive their colors, typography, spacing, radii and status semantics from, with platform-specific value sets and generated, drift-checked outputs.

## Requirements

### Requirement: Single token source with per-platform sets
The project SHALL keep one machine-readable token file, `design/tokens.json`, as the only place where controller color, typography, spacing, radius and elevation values are defined. It SHALL contain a `mac` set and a `win` set. Each set SHALL give a light and a dark value for every color token.

#### Scenario: Changing a value happens in one place
- **WHEN** a designer changes the Windows dark card background
- **THEN** the only hand-edited file is `design/tokens.json`, and the Windows controller picks up the new value after the outputs are regenerated

#### Scenario: Every color has both themes
- **WHEN** the token file is validated
- **THEN** validation fails if any color token in either set lacks a light or a dark value

### Requirement: Shared semantic key set across platforms
The `mac` and `win` sets SHALL define exactly the same semantic token names, so a surface or role named on one platform exists on the other, even when the values differ.

#### Scenario: Missing key on one platform is rejected
- **WHEN** a `surface.card` token is added to the `mac` set but not to the `win` set
- **THEN** token validation fails and names the missing key and platform

### Requirement: Generated platform outputs with drift check
Platform token code for the macOS controller and the Windows controller SHALL be generated from `design/tokens.json` and SHALL NOT be edited by hand. A check mode SHALL fail when the committed outputs differ from what the token file generates, and CI SHALL run it.

#### Scenario: Stale output fails CI
- **WHEN** a contributor edits `design/tokens.json` without regenerating the platform outputs
- **THEN** the token check exits non-zero and the CI run fails

#### Scenario: Hand edit to generated output fails CI
- **WHEN** a contributor edits a color directly in a generated platform output
- **THEN** the token check reports the file as out of date and the CI run fails

### Requirement: Shared status-to-role mapping
The token file SHALL map each connection status (disconnected, connecting, connected, reconnecting, paused, authentication error, certificate error, generic error) to one semantic status role (neutral, progress, success, warning, danger). Both controllers SHALL render a status using the color tokens of its mapped role.

#### Scenario: Same status, same role on both platforms
- **WHEN** a host is in the reconnecting state
- **THEN** both controllers render its indicator with the color tokens of the status role that `design/tokens.json` maps reconnecting to, each using its own platform's values for that role

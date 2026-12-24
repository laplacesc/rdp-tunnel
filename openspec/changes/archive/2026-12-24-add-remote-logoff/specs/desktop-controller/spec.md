# Spec Delta

## ADDED Requirements

### Requirement: Sign out the remote Windows session
Both desktop controllers SHALL offer a "注销" / "Sign Out" action in the detail header of a connected host. The action SHALL be enabled only when the connected agent supports sign-out and no sign-out is pending. When the agent does not support it, the disabled action SHALL explain that the agent needs an update.

#### Scenario: Agent supports sign-out
- **WHEN** the user views a connected host whose agent supports sign-out
- **THEN** the header shows an enabled Sign Out action next to Disconnect

#### Scenario: Agent is too old
- **WHEN** the user views a connected host whose agent completed the handshake without sign-out support
- **THEN** the action is disabled, and its tooltip says that the Windows agent must be updated

#### Scenario: Host is not connected
- **WHEN** the host is disconnected, connecting, reconnecting, paused or in an error state
- **THEN** the header shows no Sign Out action

### Requirement: Sign-out requires confirmation
Activating Sign Out SHALL open a confirmation dialog that names the host and warns that all programs in the remote session are closed and unsaved work is lost. The request SHALL be sent only after the user confirms, and the destructive button SHALL NOT be the default.

#### Scenario: Cancel
- **WHEN** the user cancels the confirmation
- **THEN** nothing is sent and the tunnel stays connected

#### Scenario: Confirm
- **WHEN** the user confirms
- **THEN** the controller sends the sign-out request, and the action is disabled and shows that sign-out is in progress

### Requirement: Sign-out outcome is visible
The controller SHALL record the sign-out request and its outcome in the host log. If the agent refuses, or the session is still connected 30 seconds after the request, the host detail view SHALL show the failure and its reason, and the action SHALL become available again.

#### Scenario: Sign-out succeeds
- **WHEN** the remote session ends after the request
- **THEN** the host shows as disconnected and the log states that the session ended after a sign-out request

#### Scenario: Agent reports a refusal
- **WHEN** the agent replies that Windows refused the sign-out
- **THEN** the detail view shows the reason, the tunnel stays connected, and the user can try again

#### Scenario: Session does not end
- **WHEN** the session is still connected 30 seconds after the request
- **THEN** the detail view states that the sign-out did not finish, and the user can try again

# Spec Delta

## ADDED Requirements

### Requirement: Sign out its own Windows session on request
On a sign-out request from the controller, the Windows agent MUST ask Windows to sign out the session the agent runs in, and only that session. It MUST NOT require administrator privileges or a working desktop, and MUST log the request and its outcome.

#### Scenario: Sign out a session with an unusable desktop
- **WHEN** the session shows no picture or accepts no input, but the agent still answers over the tunnel, and a sign-out request arrives
- **THEN** the agent requests the sign-out from Windows without using the desktop or simulated input

#### Scenario: Other sessions are untouched
- **WHEN** several users are signed in to the same Windows host and one session's agent receives a sign-out request
- **THEN** only that agent's session is signed out

#### Scenario: Windows refuses the sign-out
- **WHEN** Windows returns an error for the sign-out
- **THEN** the agent logs the error, reports it to the controller, and keeps serving the tunnel

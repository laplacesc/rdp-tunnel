# Spec Delta

## ADDED Requirements

### Requirement: Optional features are announced in the handshake
A peer MUST announce each optional feature it supports in the capabilities of every handshake frame it sends. A peer MUST NOT send a frame belonging to an optional feature that the other side has not announced for its current generation, and MUST ignore announced capabilities it does not know.

#### Scenario: Agent without sign-out support
- **WHEN** the agent's handshake does not announce sign-out support
- **THEN** the controller sends no sign-out request on that session, and forwarding works as before

#### Scenario: Older controller with a newer agent
- **WHEN** a controller that knows no optional features receives a handshake announcing sign-out support
- **THEN** the handshake completes and forwarding works as before

#### Scenario: Agent is replaced by an older version
- **WHEN** a new generation handshake arrives without sign-out support after an earlier generation announced it
- **THEN** the controller treats sign-out as unsupported

### Requirement: Session sign-out request and result
The protocol SHALL provide a sign-out request from the controller to the agent and a result from the agent to the controller. The result MUST state whether Windows accepted the request and, on refusal, carry a readable reason. An agent MUST NOT be able to trigger a sign-out on the controller side.

#### Scenario: Request accepted
- **WHEN** the controller sends a sign-out request on a ready session whose agent announced support
- **THEN** the agent acts on it and replies with an accepted result, unless the session ends before the result can be delivered

#### Scenario: Request refused
- **WHEN** Windows refuses the sign-out
- **THEN** the agent replies with a refused result and the reason, and existing streams continue

#### Scenario: Controller receives a sign-out request
- **WHEN** a controller receives a sign-out request frame
- **THEN** it ignores the request and the session continues

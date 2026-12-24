# Spec Delta

## ADDED Requirements

### Requirement: No reconnect after a requested sign-out
When the RDP session ends while a sign-out requested by the user is pending, or ends with a logoff reason after that request timed out, the transport MUST enter the idle disconnected state and MUST NOT reconnect automatically, whatever the host's yield policy is. A takeover by another RDP client MUST still be handled as a takeover.

#### Scenario: Session ends after sign-out
- **WHEN** a sign-out is pending and the server ends the session with a logoff reason or by closing the connection
- **THEN** the host becomes disconnected, its local listeners are released, and no reconnect or auto-reclaim is scheduled

#### Scenario: Sign-out finishes after the timeout
- **WHEN** a sign-out request timed out and the server later ends the session with a logoff reason
- **THEN** the host becomes disconnected, and no reconnect or auto-reclaim is scheduled

#### Scenario: Takeover while a sign-out is pending
- **WHEN** a sign-out is pending and the server reports that another connection took over the session
- **THEN** the host enters the paused (yielded) state as for any other takeover

#### Scenario: Connection drops after a failed sign-out
- **WHEN** a sign-out was refused or timed out and the network connection drops later
- **THEN** the transport reconnects with exponential backoff as usual

#### Scenario: Connect again after sign-out
- **WHEN** the user clicks Connect on a host that was signed out
- **THEN** the transport establishes a new RDP session normally

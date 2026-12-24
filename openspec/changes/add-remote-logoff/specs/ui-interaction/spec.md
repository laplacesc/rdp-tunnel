# Spec Delta

## MODIFIED Requirements

### Requirement: Destructive actions live in the editor, not beside common actions
Deleting a host or a forwarding rule SHALL only be available from the bottom of that item's editor sheet. It SHALL be in red, state its consequence on one line, and be separated from Save and Cancel. The host detail header and rule rows SHALL NOT contain a delete action. Signing out the remote session acts on the live connection rather than on saved configuration, so it SHALL be in the host detail header.

#### Scenario: Header has no delete button
- **WHEN** the user views a host's detail header on either controller
- **THEN** the header offers Edit, Connect or Disconnect, and, while connected, Sign Out, and no Delete button

#### Scenario: Deleting a host from its editor
- **WHEN** the user opens a host's editor sheet
- **THEN** the bottom of the sheet shows a red "删除此主机…" / "Delete Host…" action with a one-line note that the tunnel and all its forwarding rules are removed, set apart from Save and Cancel

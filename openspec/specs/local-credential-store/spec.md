# local-credential-store Specification

## Purpose

Persist RDP host passwords in a local encrypted credential file beside the application configuration instead of OS Keychain or Windows Credential Manager, eliminating OS Keychain authorization prompts while keeping passwords encrypted at rest and excluded from plaintext config and logs.

## Requirements

### Requirement: Local encrypted credential persistence
The client core SHALL store host passwords in a local encrypted file located in the same directory as the active configuration file (`credentials.enc` alongside `config.toml`), using authenticated encryption (AEAD) with a locally persisted random symmetric key stored in a sibling restricted-permission key file (`.credentials.key`).

#### Scenario: Save and reload host password across restarts
- **WHEN** a user saves a host profile with a password and later restarts the application using the same configuration directory
- **THEN** the application retrieves the exact saved password without prompting the OS Keychain or Credential Manager
- **AND** the raw plaintext password does not appear in `config.toml` or `credentials.enc`

#### Scenario: Delete host removes stored credential
- **WHEN** a user deletes a configured host
- **THEN** its password entry is removed from the encrypted credential store and subsequent lookups for that host return not-found

#### Scenario: Missing credential reports clear error
- **WHEN** a user attempts to connect to a host that has no saved password in the local encrypted store
- **THEN** the connection transitions to authentication failed with a clear message instructing the user to re-enter the host password (without referencing OS Keychain)

### Requirement: No OS Keychain or Credential Manager dependency
The desktop applications and client core SHALL NOT call macOS Keychain or Windows Credential Manager APIs when saving, reading, or deleting host passwords.

#### Scenario: Connect and reconnect without OS prompts
- **WHEN** the macOS or Windows desktop application connects, yields, or reconnects to a saved host across rebuilds
- **THEN** credential lookup completes silently from local encrypted storage with zero OS Keychain or Credential Manager authorization dialogs

### Requirement: Atomic writes and restricted file permissions
The credential store SHALL write both the encryption key file and encrypted credential vault atomically (write temporary file, apply restricted permissions, then rename) and SHALL enforce owner-only permissions (`0600`) on Unix platforms.

#### Scenario: Key and vault files created with restricted permissions on Unix
- **WHEN** the first password is saved to a new configuration directory on macOS or Linux
- **THEN** `.credentials.key` and `credentials.enc` are created atomically with `0600` permissions

### Requirement: Tamper and corruption detection
The credential store SHALL verify authenticated encryption tags on read and return a backend error rather than silently returning corrupted plaintext if the vault file or key has been tampered with or corrupted.

#### Scenario: Corrupted ciphertext rejected on read
- **WHEN** bytes in `credentials.enc` are modified or truncated externally
- **THEN** reading credentials fails with a decryption/backend error rather than returning malformed password data

### Requirement: Non-secret config and UI copy alignment
The desktop UIs SHALL keep `config.toml` free of passwords and SHALL NOT describe password storage as OS Keychain.

#### Scenario: Password field copy reflects local encrypted storage
- **WHEN** a user opens the Add Host or Edit Host form on macOS or Windows
- **THEN** the password input placeholder describes local encrypted storage (or leaving blank to keep the existing password) rather than OS Keychain

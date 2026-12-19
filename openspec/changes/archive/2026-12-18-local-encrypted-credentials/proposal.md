# Proposal

## Why

Storing RDP host passwords in the OS Keychain (`OsKeyringStore` via `keyring`) causes repeated macOS Keychain authorization dialogs on every connect/reconnect—especially because ad-hoc signed desktop builds (`codesign --sign -`) produce a new `cdhash` on each rebuild and break the Keychain item ACL, prompting the user for their macOS password up to twice per connection. Moving password persistence to an encrypted local file alongside `config.toml` eliminates OS Keychain prompts completely while keeping passwords encrypted at rest and never written in plaintext to `config.toml`.

## What Changes

- Replace `OsKeyringStore` (`keyring` crate / macOS Keychain / Windows Credential Manager) with a local encrypted file credential store (`FileCredentialStore`) in `crates/client-core`.
- Store host passwords in an encrypted sibling file (`credentials.enc`) next to `config.toml`, encrypted with AES-256-GCM using a locally generated random 256-bit key stored in a sibling restricted-permission key file (`.credentials.key`, `0600` on Unix) so passwords are never stored in plaintext in `config.toml` or on disk.
- Remove the `keyring` dependency from `Cargo.toml` and `crates/client-core/Cargo.toml`.
- Update `TunnelManager::with_default_os_store`, `crates/client-ffi`, and `apps/windows/src-tauri` to use `FileCredentialStore` derived from the config file's parent directory.
- Update user-facing UI labels and error messages (`apps/macos/Sources/RdpTunnelApp/Sheets.swift`, `apps/windows/src/App.tsx`, `crates/client-core/src/manager.rs`) to remove Keychain references.
- **BREAKING**: Existing passwords previously stored only in macOS Keychain / Windows Credential Manager will no longer be read automatically; users re-enter host passwords once in Edit Host to store them in the local encrypted file.

## Capabilities

### New Capabilities
- `local-credential-store`: Local encrypted file-based credential storage (`FileCredentialStore`) replacing OS Keychain / Credential Manager across desktop clients, with atomic restricted-permission writes, AEAD encryption at rest, in-memory caching, and secret redaction.

### Modified Capabilities
<!-- No existing main specs under openspec/specs/ yet -->

## Impact

- Affected crates: `crates/client-core` (`src/keyring.rs`, `src/lib.rs`, `src/manager.rs`, `Cargo.toml`), `crates/client-ffi` (`src/lib.rs`).
- Affected desktop UIs: `apps/macos/Sources/RdpTunnelApp/Sheets.swift`, `apps/windows/src-tauri/src/main.rs`, `apps/windows/src/App.tsx`.
- Affected workspace dependencies: remove `keyring` from root `Cargo.toml`; promote `aes-gcm` and `base64` (already present in `Cargo.lock`) as direct dependencies of `crates/client-core`.
- Existing host `config.toml` schema is unchanged; passwords remain out of `config.toml`.

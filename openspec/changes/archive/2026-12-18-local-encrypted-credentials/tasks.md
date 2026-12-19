# Tasks

## 1. Dependencies & Encrypted File Credential Store

- [x] 1.1 Remove `keyring` from root `Cargo.toml` and `crates/client-core/Cargo.toml`, and add direct dependencies `aes-gcm` and `base64` for `crates/client-core`
- [x] 1.2 Implement `FileCredentialStore` in `crates/client-core/src/keyring.rs` (AES-256-GCM versioned JSON vault `credentials.enc`, random 256-bit key file `.credentials.key`, atomic temp-write + `0600` Unix permissions + rename, in-memory cache, tamper/missing-key detection) and remove `OsKeyringStore`
- [x] 1.3 Export `FileCredentialStore` from `crates/client-core/src/lib.rs` and add unit tests in `crates/client-core/src/keyring.rs` covering round-trip persistence across instances, delete, `0600` Unix permissions, plaintext absence on disk, and corrupted ciphertext / missing key error handling

## 2. Core Manager, FFI & Desktop Integration

- [x] 2.1 Update `crates/client-core/src/manager.rs` and `crates/client-core/src/config.rs` to construct `FileCredentialStore::from_config_path(&config_path)` by default (`TunnelManager::with_default_store`), surface credential save errors via `ConfigError::Credential`, and update missing-password error messaging to remove OS Keychain references
- [x] 2.2 Update `crates/client-ffi/src/lib.rs` and `apps/windows/src-tauri/src/main.rs` to use `FileCredentialStore` / `TunnelManager::with_default_store`
- [x] 2.3 Update UI password placeholder copy in `apps/macos/Sources/RdpTunnelApp/Sheets.swift` and `apps/windows/src/App.tsx` (if present) so it describes local encrypted storage instead of OS Keychain

## 3. Verification & Bundling

- [x] 3.1 Run `cargo test -p client-core` and `cargo check --workspace` to confirm all unit tests and workspace crates pass without `keyring`
- [x] 3.2 Rebuild `dist/RdpTunnelDesktop.app` via `./scripts/build-macos-app.sh` and confirm no `keyring` / `Security.framework` Keychain calls are used for credentials

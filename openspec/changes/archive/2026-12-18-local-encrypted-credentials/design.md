# Design

## Context

See `proposal.md` for motivation. Currently `crates/client-core/src/keyring.rs` defines the `CredentialStore` trait with two implementations: `OsKeyringStore` (backed by the `keyring` crate → macOS `SecKeychainFindGenericPassword` / Windows Credential Manager) and `MemoryCredentialStore` (for tests and CLI overrides). `TunnelManager::with_default_os_store(config_path)` and `crates/client-ffi` construct `OsKeyringStore`.

`Cargo.lock` already includes `aes-gcm` (0.10), `base64`, and `rand` (0.9) from existing dependencies. `crates/client-core/src/config.rs` already establishes the atomic-write + `0600` Unix permission convention for `config.toml` in the per-user app config directory (`~/Library/Application Support/rdp-tunnel/` on macOS, `%APPDATA%\rdp-tunnel\` on Windows).

## Goals / Non-Goals

**Goals:**
- Completely remove runtime calls to macOS Keychain / Windows Credential Manager and drop the `keyring` crate dependency.
- Store all host passwords encrypted at rest with AES-256-GCM in `<config_dir>/credentials.enc`, using a randomly generated 32-byte key stored in `<config_dir>/.credentials.key`.
- Keep the existing `CredentialStore` trait interface and `MemoryCredentialStore` intact so tests and CLI callers stay clean.
- Support thread-safe concurrent access with an in-memory `Mutex` cache hydrated on demand so reconnects do not re-hit disk unnecessarily.
- Guarantee atomic writes and `0600` file permissions on Unix for both `.credentials.key` and `credentials.enc`.

**Non-Goals:**
- Master password / interactive unlock prompt on app startup (explicitly against the goal of zero password prompts on connect).
- Automatic migration of existing passwords from macOS Keychain (reading them from Keychain would trigger the exact Keychain prompt being eliminated).
- Changing `config.toml` schema or putting encrypted password fields inside `config.toml` (keeping credentials in a separate file preserves clean config sharing/inspection).

## Decisions

### 1. Cipher & File Format: AES-256-GCM + versioned JSON envelope
- **Choice**: Use `aes-gcm` (`Aes256Gcm`) with a fresh random 96-bit (12-byte) nonce per write. Serialize the `HashMap<String, String>` (`host_id -> password`) as JSON bytes, encrypt with AES-256-GCM using the 32-byte key, and write a compact versioned JSON envelope to `credentials.enc`:
  ```json
  { "version": 1, "nonce": "<base64 12B>", "ciphertext": "<base64>" }
  ```
- **Rationale**: `aes-gcm` and `base64` are already in `Cargo.lock` (no heavy new crypto stack); AEAD provides confidentiality + tamper detection; fresh random nonce on every save prevents nonce reuse; JSON envelope is self-describing and trivially forward-compatible via `version`.
- **Alternatives considered**:
  - Storing ciphertext inside `config.toml`: mixes secrets with user-editable config, risks accidental sharing of `config.toml`.
  - Deriving key from hardware UUID / machine ID without a key file: platform-specific, fragile across OS updates or VM clones, and adds zero real security over an owner-only local key file while increasing platform code.

### 2. Local Key Management: `<config_dir>/.credentials.key`
- **Choice**: On first write (if `.credentials.key` does not exist), generate 32 cryptographically random bytes via `rand::rng().fill_bytes(&mut key)`, encode as hex or base64, and persist atomically to `<config_dir>/.credentials.key` with `0600` permissions on Unix. If `.credentials.key` exists, read and validate it is 32 bytes.
- **Rationale**: Zero OS prompts on macOS/Windows/Linux, works identically across unsigned/ad-hoc/signed builds, relies on OS user-account filesystem isolation (same threat model as `~/.ssh` or `~/.aws/credentials`) plus at-rest encryption of `credentials.enc`.
- **Edge case**: If `credentials.enc` exists while `.credentials.key` is missing or invalid, fail clearly with `CredentialError::Backend` instead of silently overwriting `.credentials.key` and losing track of the mismatch.

### 3. Store Structure & API Surface
- **Choice**: Replace `OsKeyringStore` with `FileCredentialStore` in `crates/client-core/src/keyring.rs` (keeping module/trait names stable to minimize churn):
  - `FileCredentialStore::from_config_path(config_path: &Path) -> Self` derives `dir = config_path.parent().unwrap_or(Path::new("."))`, `key_path = dir.join(".credentials.key")`, `vault_path = dir.join("credentials.enc")`.
  - Hold an internal `Mutex<Option<HashMap<String, String>>>` cache: first read or write loads from disk (returning empty map if `vault_path` does not exist), mutations update the map and atomically persist `credentials.enc`.
  - `TunnelManager::with_default_store(config_path)` (and keep `with_default_os_store` updated or cleanly migrated at all call sites—there are only two: `apps/windows/src-tauri/src/main.rs` and `crates/client-core/src/manager.rs`). Clean cutover: rename `with_default_os_store` → `with_default_store` and update all callers (`crates/client-ffi`, `apps/windows/src-tauri`, tests).
  - In `crates/client-core/src/manager.rs::upsert_host`, propagate or log credential save errors cleanly instead of silently discarding `let _ = self.credentials.set_password(...)`? Wait: `upsert_host` returns `Result<(), ConfigError>`, so logging `LogLevel::Error` on failure (or surfacing via `ConfigError`) avoids silent failure; let's log at `Error` level and return `ConfigError` or keep signature simple—even better, add `ConfigError::Credential(String)` so `upsert_host` surfaces local disk write errors directly to the UI banner.
  - Keep `crates/client-ffi` constructor parameter `use_memory_keyring: bool` unchanged (or rename? It's an FFI boundary used by `TunnelStore.swift`, keeping the parameter name or updating both Swift + Rust together is trivial; keep `use_memory_keyring` false = `FileCredentialStore::from_config_path(&path)` to avoid unnecessary Swift API churn, or check all callers—there's only `TunnelStore.swift:32`). Keeping `use_memory_keyring` avoids touching UniFFI signature unnecessarily while changing its backing store from Keychain to `FileCredentialStore`.

### 4. Cleanup of `keyring` Dependency & UI Copy
- Remove `keyring` from root `Cargo.toml` and `crates/client-core/Cargo.toml`.
- Update `crates/client-core/src/manager.rs:239` error text from `"missing credential in OS keyring: ..."` to `"missing saved password for host; please edit the host and re-enter the password"`.
- Update `apps/macos/Sources/RdpTunnelApp/Sheets.swift:41` placeholder from `"Password (stored in Keychain)"` to `"Password (encrypted locally)"`.
- Check `apps/windows/src/App.tsx` for any Keychain / Credential Manager copy and update it similarly.

## Risks / Trade-offs

- **[Local attacker with same user UID]** Because `.credentials.key` sits beside `credentials.enc` in the same user-private config directory (`0600`), any process running as the same OS user that can read both files can decrypt saved passwords.
  → **Mitigation**: Enforce `0600` on Unix for both files (and `0700` when creating the config dir if absent), keep `credentials.enc` encrypted with AES-256-GCM so accidental leakage/copy of `config.toml` or `credentials.enc` alone does not expose plaintext passwords, and never log secrets (`telemetry_hub.register_secret`).
- **[Breaking change for existing Keychain entries]** Passwords previously saved in macOS Keychain are not auto-migrated, so existing hosts will report missing password until re-entered once in Edit Host.
  → **Mitigation**: Clear error message in `AuthFailed` state guiding the user to Edit Host and re-enter the password once.
- **[Windows ACL granularity]** On Windows, `std::fs::Permissions` does not set per-user NTFS DACLs directly; `%APPDATA%\rdp-tunnel` already inherits the user's profile folder ACL (`Users\<name>` restricted to the user and SYSTEM/Administrators).
  → **Mitigation**: Rely on `%APPDATA%` per-user directory ACL inheritance (consistent with `config.toml` and `win-agent.log`).

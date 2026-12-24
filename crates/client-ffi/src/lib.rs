//! UniFFI bindings exposing `client-core` (`TunnelManager`) to the macOS SwiftUI controller app.

use client_core::config::{
    ForwardRule, HostProfile, RuleKind, TlsPolicy, UiLanguage, UiTheme, YieldPolicy,
    default_config_path, resolve_language,
};
use client_core::keyring::{FileCredentialStore, MemoryCredentialStore};
use client_core::manager::TunnelManager;
use client_core::state::HostState;
use client_core::telemetry::{
    CoreEvent, HostTelemetry, LogEntry, LogLevel, LogoffStatus, RuleTelemetry,
};
use client_core::update::{ReleaseInfo, UpdateError};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::runtime::Runtime;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("{message}")]
    Message { message: String },
}

impl From<String> for FfiError {
    fn from(message: String) -> Self {
        Self::Message { message }
    }
}

impl From<client_core::config::ConfigError> for FfiError {
    fn from(err: client_core::config::ConfigError) -> Self {
        Self::Message {
            message: err.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiUiLanguage {
    System,
    ZhHans,
    En,
}

impl From<UiLanguage> for FfiUiLanguage {
    fn from(v: UiLanguage) -> Self {
        match v {
            UiLanguage::System => Self::System,
            UiLanguage::ZhHans => Self::ZhHans,
            UiLanguage::En => Self::En,
        }
    }
}

impl From<FfiUiLanguage> for UiLanguage {
    fn from(v: FfiUiLanguage) -> Self {
        match v {
            FfiUiLanguage::System => Self::System,
            FfiUiLanguage::ZhHans => Self::ZhHans,
            FfiUiLanguage::En => Self::En,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiUiTheme {
    System,
    Light,
    Dark,
}

impl From<UiTheme> for FfiUiTheme {
    fn from(v: UiTheme) -> Self {
        match v {
            UiTheme::System => Self::System,
            UiTheme::Light => Self::Light,
            UiTheme::Dark => Self::Dark,
        }
    }
}

impl From<FfiUiTheme> for UiTheme {
    fn from(v: FfiUiTheme) -> Self {
        match v {
            FfiUiTheme::System => Self::System,
            FfiUiTheme::Light => Self::Light,
            FfiUiTheme::Dark => Self::Dark,
        }
    }
}

/// Resolves a language preference against the OS first preferred language tag (never returns `System`).
#[uniffi::export]
pub fn ffi_resolve_language(pref: FfiUiLanguage, os_tag: Option<String>) -> FfiUiLanguage {
    resolve_language(pref.into(), os_tag.as_deref()).into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiRuleKind {
    Tcp,
    Socks5,
}

impl From<RuleKind> for FfiRuleKind {
    fn from(v: RuleKind) -> Self {
        match v {
            RuleKind::Tcp => Self::Tcp,
            RuleKind::Socks5 => Self::Socks5,
        }
    }
}

impl From<FfiRuleKind> for RuleKind {
    fn from(v: FfiRuleKind) -> Self {
        match v {
            FfiRuleKind::Tcp => Self::Tcp,
            FfiRuleKind::Socks5 => Self::Socks5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiTlsPolicy {
    Strict,
    Tofu,
    Insecure,
}

impl From<TlsPolicy> for FfiTlsPolicy {
    fn from(v: TlsPolicy) -> Self {
        match v {
            TlsPolicy::Strict => Self::Strict,
            TlsPolicy::Tofu => Self::Tofu,
            TlsPolicy::Insecure => Self::Insecure,
        }
    }
}

impl From<FfiTlsPolicy> for TlsPolicy {
    fn from(v: FfiTlsPolicy) -> Self {
        match v {
            FfiTlsPolicy::Strict => Self::Strict,
            FfiTlsPolicy::Tofu => Self::Tofu,
            FfiTlsPolicy::Insecure => Self::Insecure,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiYieldPolicy {
    WaitManual,
    AutoReclaim { delay_secs: u64 },
}

impl From<YieldPolicy> for FfiYieldPolicy {
    fn from(v: YieldPolicy) -> Self {
        match v {
            YieldPolicy::WaitManual => Self::WaitManual,
            YieldPolicy::AutoReclaim { delay_secs } => Self::AutoReclaim { delay_secs },
        }
    }
}

impl From<FfiYieldPolicy> for YieldPolicy {
    fn from(v: FfiYieldPolicy) -> Self {
        match v {
            FfiYieldPolicy::WaitManual => Self::WaitManual,
            FfiYieldPolicy::AutoReclaim { delay_secs } => Self::AutoReclaim { delay_secs },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiForwardRule {
    pub id: String,
    pub name: String,
    pub kind: FfiRuleKind,
    pub bind_addr: String,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
    pub enabled: bool,
    pub allow_non_loopback: bool,
}

impl From<ForwardRule> for FfiForwardRule {
    fn from(r: ForwardRule) -> Self {
        Self {
            id: r.id,
            name: r.name,
            kind: r.kind.into(),
            bind_addr: r.bind_addr,
            bind_port: r.bind_port,
            target_host: r.target_host,
            target_port: r.target_port,
            enabled: r.enabled,
            allow_non_loopback: r.allow_non_loopback,
        }
    }
}

impl From<FfiForwardRule> for ForwardRule {
    fn from(r: FfiForwardRule) -> Self {
        Self {
            id: r.id,
            name: r.name,
            kind: r.kind.into(),
            bind_addr: r.bind_addr,
            bind_port: r.bind_port,
            target_host: r.target_host,
            target_port: r.target_port,
            enabled: r.enabled,
            allow_non_loopback: r.allow_non_loopback,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiHostProfile {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub domain: Option<String>,
    pub tls_policy: FfiTlsPolicy,
    pub pinned_cert_sha256: Option<String>,
    pub yield_policy: FfiYieldPolicy,
    pub auto_connect: bool,
    pub rules: Vec<FfiForwardRule>,
}

impl From<HostProfile> for FfiHostProfile {
    fn from(h: HostProfile) -> Self {
        Self {
            id: h.id,
            name: h.name,
            host: h.host,
            port: h.port,
            username: h.username,
            domain: h.domain,
            tls_policy: h.tls_policy.into(),
            pinned_cert_sha256: h.pinned_cert_sha256,
            yield_policy: h.yield_policy.into(),
            auto_connect: h.auto_connect,
            rules: h.rules.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<FfiHostProfile> for HostProfile {
    fn from(h: FfiHostProfile) -> Self {
        Self {
            id: h.id,
            name: h.name,
            host: h.host,
            port: h.port,
            username: h.username,
            domain: h.domain,
            tls_policy: h.tls_policy.into(),
            pinned_cert_sha256: h.pinned_cert_sha256,
            yield_policy: h.yield_policy.into(),
            auto_connect: h.auto_connect,
            rules: h.rules.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiHostState {
    Idle,
    Connecting,
    Connected,
    Reconnecting {
        attempt: u32,
        next_retry_secs: u64,
        reason: String,
    },
    Yielded {
        reason: String,
        auto_reclaim_secs: Option<u64>,
    },
    AuthFailed {
        reason: String,
    },
    CertUntrusted {
        endpoint: String,
        sha256: String,
        detail: String,
    },
    Error {
        reason: String,
    },
}

impl From<HostState> for FfiHostState {
    fn from(s: HostState) -> Self {
        match s {
            HostState::Idle => Self::Idle,
            HostState::Connecting => Self::Connecting,
            HostState::Connected => Self::Connected,
            HostState::Reconnecting {
                attempt,
                next_retry_secs,
                reason,
            } => Self::Reconnecting {
                attempt,
                next_retry_secs,
                reason,
            },
            HostState::Yielded {
                reason,
                auto_reclaim_secs,
            } => Self::Yielded {
                reason,
                auto_reclaim_secs,
            },
            HostState::AuthFailed { reason } => Self::AuthFailed { reason },
            HostState::CertUntrusted {
                endpoint,
                sha256,
                detail,
            } => Self::CertUntrusted {
                endpoint,
                sha256,
                detail,
            },
            HostState::Error { reason } => Self::Error { reason },
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiRuleTelemetry {
    pub rule_id: String,
    pub listening: bool,
    pub active_connections: u32,
    pub bytes_tx: u64,
    pub bytes_rx: u64,
    pub last_error: Option<String>,
}

impl From<RuleTelemetry> for FfiRuleTelemetry {
    fn from(r: RuleTelemetry) -> Self {
        Self {
            rule_id: r.rule_id,
            listening: r.listening,
            active_connections: r.active_connections,
            bytes_tx: r.bytes_tx,
            bytes_rx: r.bytes_rx,
            last_error: r.last_error,
        }
    }
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiLogoffStatus {
    Unknown,
    Unsupported,
    Available,
    Pending,
    Failed { reason: String },
    TimedOut,
}

impl From<LogoffStatus> for FfiLogoffStatus {
    fn from(s: LogoffStatus) -> Self {
        match s {
            LogoffStatus::Unknown => Self::Unknown,
            LogoffStatus::Unsupported => Self::Unsupported,
            LogoffStatus::Available => Self::Available,
            LogoffStatus::Pending => Self::Pending,
            LogoffStatus::Failed { reason } => Self::Failed { reason },
            LogoffStatus::TimedOut => Self::TimedOut,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiHostTelemetry {
    pub host_id: String,
    pub state: FfiHostState,
    pub active_streams: u32,
    pub total_bytes_tx: u64,
    pub total_bytes_rx: u64,
    pub rtt_ms: Option<u32>,
    pub remote_generation: Option<u64>,
    pub logoff: FfiLogoffStatus,
    pub rules: Vec<FfiRuleTelemetry>,
}

impl From<HostTelemetry> for FfiHostTelemetry {
    fn from(t: HostTelemetry) -> Self {
        Self {
            host_id: t.host_id,
            state: t.state.into(),
            active_streams: t.active_streams,
            total_bytes_tx: t.total_bytes_tx,
            total_bytes_rx: t.total_bytes_rx,
            rtt_ms: t.rtt_ms,
            remote_generation: t.remote_generation,
            logoff: t.logoff.into(),
            rules: t.rules.into_values().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiLogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl From<LogLevel> for FfiLogLevel {
    fn from(l: LogLevel) -> Self {
        match l {
            LogLevel::Debug => Self::Debug,
            LogLevel::Info => Self::Info,
            LogLevel::Warn => Self::Warn,
            LogLevel::Error => Self::Error,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiLogEntry {
    pub timestamp_ms: u64,
    pub level: FfiLogLevel,
    pub host_id: Option<String>,
    pub message: String,
}

impl From<LogEntry> for FfiLogEntry {
    fn from(e: LogEntry) -> Self {
        Self {
            timestamp_ms: e.timestamp_ms,
            level: e.level.into(),
            host_id: e.host_id,
            message: e.message,
        }
    }
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiCoreEvent {
    HostStateChanged {
        host_id: String,
        state: FfiHostState,
    },
    TelemetryUpdated {
        telemetry: FfiHostTelemetry,
    },
    LogAppended {
        entry: FfiLogEntry,
    },
    ConfigUpdated,
}

impl From<CoreEvent> for FfiCoreEvent {
    fn from(ev: CoreEvent) -> Self {
        match ev {
            CoreEvent::HostStateChanged { host_id, state } => Self::HostStateChanged {
                host_id,
                state: state.into(),
            },
            CoreEvent::TelemetryUpdated { telemetry } => Self::TelemetryUpdated {
                telemetry: telemetry.into(),
            },
            CoreEvent::LogAppended { entry } => Self::LogAppended {
                entry: entry.into(),
            },
            CoreEvent::ConfigUpdated => Self::ConfigUpdated,
        }
    }
}

#[uniffi::export(callback_interface)]
pub trait EventObserver: Send + Sync {
    fn on_event(&self, event: FfiCoreEvent);
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiReleaseInfo {
    pub version: String,
    pub published_at: String,
    pub notes: String,
    pub html_url: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub sums_url: String,
}

impl From<ReleaseInfo> for FfiReleaseInfo {
    fn from(r: ReleaseInfo) -> Self {
        Self {
            version: r.version,
            published_at: r.published_at,
            notes: r.notes,
            html_url: r.html_url,
            asset_name: r.asset_name,
            asset_url: r.asset_url,
            asset_size: r.asset_size,
            sums_url: r.sums_url,
        }
    }
}

impl From<FfiReleaseInfo> for ReleaseInfo {
    fn from(r: FfiReleaseInfo) -> Self {
        Self {
            version: r.version,
            published_at: r.published_at,
            notes: r.notes,
            html_url: r.html_url,
            asset_name: r.asset_name,
            asset_url: r.asset_url,
            asset_size: r.asset_size,
            sums_url: r.sums_url,
        }
    }
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiUpdateError {
    #[error("{detail}")]
    Network { detail: String },
    #[error("rate limited")]
    RateLimited,
    #[error("asset missing: {name}")]
    AssetMissing { name: String },
    #[error("checksum mismatch")]
    Checksum,
    #[error("cancelled")]
    Cancelled,
    #[error("not writable")]
    NotWritable,
    #[error("{detail}")]
    Io { detail: String },
}

impl From<UpdateError> for FfiUpdateError {
    fn from(e: UpdateError) -> Self {
        match e {
            UpdateError::Network(detail) => Self::Network { detail },
            UpdateError::RateLimited => Self::RateLimited,
            UpdateError::AssetMissing(name) => Self::AssetMissing { name },
            UpdateError::Checksum => Self::Checksum,
            UpdateError::Cancelled => Self::Cancelled,
            UpdateError::NotWritable => Self::NotWritable,
            UpdateError::Io(detail) => Self::Io { detail },
        }
    }
}

#[uniffi::export(callback_interface)]
pub trait UpdateProgressObserver: Send + Sync {
    fn on_progress(&self, downloaded: u64, total: u64);
}

static UPDATE_CANCEL: AtomicBool = AtomicBool::new(false);

#[uniffi::export]
pub fn app_version() -> String {
    client_core::update::current_version().to_string()
}

/// Blocking network call; run off the main thread. `None` = up to date.
#[uniffi::export]
pub fn check_for_update() -> Result<Option<FfiReleaseInfo>, FfiUpdateError> {
    Ok(client_core::update::check_latest()?.map(Into::into))
}

/// Blocking; returns the verified file path. One download at a time.
#[uniffi::export]
pub fn download_update(
    info: FfiReleaseInfo,
    observer: Box<dyn UpdateProgressObserver>,
) -> Result<String, FfiUpdateError> {
    UPDATE_CANCEL.store(false, Ordering::Relaxed);
    let path = client_core::update::download(
        &info.into(),
        |done, total| observer.on_progress(done, total),
        &UPDATE_CANCEL,
    )?;
    Ok(path.display().to_string())
}

#[uniffi::export]
pub fn cancel_update_download() {
    UPDATE_CANCEL.store(true, Ordering::Relaxed);
}

#[derive(uniffi::Object)]
pub struct RdpTunnelController {
    rt: Runtime,
    manager: Arc<TunnelManager>,
}

#[uniffi::export]
impl RdpTunnelController {
    #[uniffi::constructor]
    pub fn new(
        config_path: Option<String>,
        use_memory_keyring: bool,
    ) -> Result<Arc<Self>, FfiError> {
        let rt = Runtime::new().map_err(|e| FfiError::from(format!("tokio runtime: {e}")))?;
        let path = config_path
            .map(PathBuf::from)
            .unwrap_or_else(default_config_path);

        let manager = if use_memory_keyring {
            TunnelManager::new(path, Arc::new(MemoryCredentialStore::default()))?
        } else {
            let store = Arc::new(FileCredentialStore::from_config_path(&path));
            TunnelManager::new(path, store)?
        };

        Ok(Arc::new(Self { rt, manager }))
    }

    pub fn list_hosts(&self) -> Vec<FfiHostProfile> {
        self.manager
            .get_config()
            .hosts
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn upsert_host(
        &self,
        profile: FfiHostProfile,
        password: Option<String>,
    ) -> Result<(), FfiError> {
        let _guard = self.rt.enter();
        self.manager
            .upsert_host(profile.into(), password.as_deref())
            .map_err(Into::into)
    }

    pub fn set_host_rules(
        &self,
        host_id: String,
        rules: Vec<FfiForwardRule>,
    ) -> Result<(), FfiError> {
        let _guard = self.rt.enter();
        self.manager
            .set_host_rules(&host_id, rules.into_iter().map(Into::into).collect())
            .map_err(Into::into)
    }

    pub fn ui_language(&self) -> FfiUiLanguage {
        self.manager.get_ui_prefs().0.into()
    }

    pub fn ui_theme(&self) -> FfiUiTheme {
        self.manager.get_ui_prefs().1.into()
    }

    pub fn set_ui_prefs(&self, language: FfiUiLanguage, theme: FfiUiTheme) -> Result<(), FfiError> {
        self.manager
            .set_ui_prefs(language.into(), theme.into())
            .map_err(Into::into)
    }

    pub fn delete_host(&self, host_id: String) -> Result<(), FfiError> {
        let _guard = self.rt.enter();
        self.manager.delete_host(&host_id).map_err(Into::into)
    }

    pub fn trust_certificate(&self, host_id: String, sha256: String) -> Result<(), FfiError> {
        self.manager
            .trust_host_certificate(&host_id, &sha256)
            .map_err(Into::into)
    }

    pub fn connect_host(&self, host_id: String) -> Result<(), FfiError> {
        let _guard = self.rt.enter();
        self.manager.connect_host(&host_id).map_err(Into::into)
    }

    pub fn disconnect_host(&self, host_id: String) {
        let _guard = self.rt.enter();
        self.manager.disconnect_host(&host_id);
    }

    pub fn logoff_host(&self, host_id: String) -> Result<(), FfiError> {
        self.manager.logoff_host(&host_id).map_err(Into::into)
    }

    pub fn disconnect_all(&self) {
        let _guard = self.rt.enter();
        self.manager.disconnect_all();
    }

    pub fn telemetry_snapshot(&self) -> Vec<FfiHostTelemetry> {
        self.manager
            .list_telemetry()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn recent_logs(&self, limit: u32, host_id: Option<String>) -> Vec<FfiLogEntry> {
        self.manager
            .recent_logs(limit as usize, host_id.as_deref())
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn export_logs(&self, host_id: Option<String>) -> String {
        self.manager.export_logs(host_id.as_deref())
    }

    pub fn register_observer(&self, observer: Box<dyn EventObserver>) {
        let mut rx = self.manager.subscribe_events();
        self.rt.spawn(async move {
            while let Ok(ev) = rx.recv().await {
                observer.on_event(ev.into());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_ui_prefs_persist_and_resolve() {
        let dir = std::env::temp_dir().join(format!("rdp-tun-ffi-ui-{}", std::process::id()));
        let cfg = dir.join("config.toml");
        let ctrl = RdpTunnelController::new(Some(cfg.display().to_string()), true).unwrap();
        assert_eq!(ctrl.ui_language(), FfiUiLanguage::System);
        assert_eq!(ctrl.ui_theme(), FfiUiTheme::System);
        ctrl.set_ui_prefs(FfiUiLanguage::ZhHans, FfiUiTheme::Dark).unwrap();
        let ctrl2 = RdpTunnelController::new(Some(cfg.display().to_string()), true).unwrap();
        assert_eq!(ctrl2.ui_language(), FfiUiLanguage::ZhHans);
        assert_eq!(ctrl2.ui_theme(), FfiUiTheme::Dark);
        assert_eq!(
            ffi_resolve_language(FfiUiLanguage::System, Some("zh-Hans-CN".into())),
            FfiUiLanguage::ZhHans
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ffi_controller_roundtrip_crud() {
        let dir = std::env::temp_dir().join(format!("rdp-tun-ffi-{}", std::process::id()));
        let cfg = dir.join("config.toml");
        let ctrl = RdpTunnelController::new(Some(cfg.display().to_string()), true).unwrap();
        assert!(ctrl.list_hosts().is_empty());

        let host = FfiHostProfile {
            id: "h1".into(),
            name: "Jump".into(),
            host: "10.0.0.5".into(),
            port: 3389,
            username: "admin".into(),
            domain: None,
            tls_policy: FfiTlsPolicy::Tofu,
            pinned_cert_sha256: None,
            yield_policy: FfiYieldPolicy::WaitManual,
            auto_connect: false,
            rules: vec![FfiForwardRule {
                id: "r1".into(),
                name: "SSH".into(),
                kind: FfiRuleKind::Tcp,
                bind_addr: "127.0.0.1".into(),
                bind_port: 2222,
                target_host: "10.0.0.10".into(),
                target_port: 22,
                enabled: true,
                allow_non_loopback: false,
            }],
        };
        ctrl.upsert_host(host, Some("s3cr3t".into())).unwrap();
        assert_eq!(ctrl.list_hosts().len(), 1);
        ctrl.delete_host("h1".into()).unwrap();
        assert!(ctrl.list_hosts().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

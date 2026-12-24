use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, oneshot, watch};

use crate::config::{AppConfig, ConfigError, ForwardRule, HostProfile, UiLanguage, UiTheme, load_config, save_config};
use crate::keyring::{CredentialError, CredentialStore, FileCredentialStore};
use crate::proxy::{EngineControl, EngineTelemetrySnapshot};
use crate::rdp::{RdpSessionParams, run_rdp_session};
use crate::state::{BackoffPolicy, DisconnectReason, HostState, ReconnectAction, decide_reconnect_action};
use crate::telemetry::{
    CoreEvent, DEFAULT_LOG_CAPACITY, HostTelemetry, LogEntry, LogLevel, LogoffStatus, TelemetryHub,
};

struct HostRuntime {
    stop_tx: watch::Sender<bool>,
    reclaim_tx: tokio::sync::mpsc::UnboundedSender<()>,
    engine_control: Arc<Mutex<Option<EngineControl>>>,
    task: tokio::task::JoinHandle<()>,
}

/// Top-level multi-host controller shared by macOS (Swift/UniFFI) and Windows (Tauri 2) apps.
pub struct TunnelManager {
    config_path: PathBuf,
    config: Mutex<AppConfig>,
    credentials: Arc<dyn CredentialStore>,
    telemetry_hub: Arc<TelemetryHub>,
    host_telemetry: Arc<Mutex<HashMap<String, HostTelemetry>>>,
    runtimes: Mutex<HashMap<String, HostRuntime>>,
}

impl TunnelManager {
    pub fn new(config_path: PathBuf, credentials: Arc<dyn CredentialStore>) -> Result<Arc<Self>, ConfigError> {
        let cfg = load_config(&config_path)?;
        let mut initial_telemetry = HashMap::new();
        for host in &cfg.hosts {
            initial_telemetry.insert(host.id.clone(), HostTelemetry::idle(&host.id));
        }

        Ok(Arc::new(Self {
            config_path,
            config: Mutex::new(cfg),
            credentials,
            telemetry_hub: TelemetryHub::new(DEFAULT_LOG_CAPACITY),
            host_telemetry: Arc::new(Mutex::new(initial_telemetry)),
            runtimes: Mutex::new(HashMap::new()),
        }))
    }

    pub fn with_default_store(config_path: PathBuf) -> Result<Arc<Self>, ConfigError> {
        let store = Arc::new(FileCredentialStore::from_config_path(&config_path));
        Self::new(config_path, store)
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<CoreEvent> {
        self.telemetry_hub.subscribe()
    }

    pub fn get_config(&self) -> AppConfig {
        self.config.lock().unwrap().clone()
    }

    pub fn get_ui_prefs(&self) -> (UiLanguage, UiTheme) {
        let cfg = self.config.lock().unwrap();
        (cfg.ui_language, cfg.ui_theme)
    }

    /// Persists UI preferences only; host profiles and running tunnels are untouched.
    pub fn set_ui_prefs(&self, language: UiLanguage, theme: UiTheme) -> Result<(), ConfigError> {
        let mut cfg = self.config.lock().unwrap();
        let mut next = cfg.clone();
        next.ui_language = language;
        next.ui_theme = theme;
        save_config(&self.config_path, &next)?;
        *cfg = next;
        Ok(())
    }

    pub fn list_telemetry(&self) -> Vec<HostTelemetry> {
        let cfg = self.config.lock().unwrap();
        let map = self.host_telemetry.lock().unwrap();
        cfg.hosts
            .iter()
            .map(|h| {
                map.get(&h.id)
                    .cloned()
                    .unwrap_or_else(|| HostTelemetry::idle(&h.id))
            })
            .collect()
    }

    pub fn recent_logs(&self, limit: usize, host_id: Option<&str>) -> Vec<LogEntry> {
        self.telemetry_hub.recent_logs(limit, host_id)
    }

    pub fn export_logs(&self, host_id: Option<&str>) -> String {
        self.telemetry_hub.export_logs_text(host_id)
    }

    pub fn upsert_host(&self, profile: HostProfile, password: Option<&str>) -> Result<(), ConfigError> {
        {
            let mut cfg = self.config.lock().unwrap();
            let mut next = cfg.clone();
            if let Some(existing) = next.find_host_mut(&profile.id) {
                *existing = profile.clone();
            } else {
                next.hosts.push(profile.clone());
            }
            save_config(&self.config_path, &next)?;
            *cfg = next;
        }

        if let Some(pw) = password
            && !pw.is_empty()
        {
            self.telemetry_hub.register_secret(pw);
            self.credentials
                .set_password(&profile.id, pw)
                .map_err(|e| ConfigError::Credential(e.to_string()))?;
        }

        self.host_telemetry
            .lock()
            .unwrap()
            .entry(profile.id.clone())
            .or_insert_with(|| HostTelemetry::idle(&profile.id));

        // Push dynamic rule updates to running engine if this host is currently connected
        if let Some(rt) = self.runtimes.lock().unwrap().get(&profile.id)
            && let Some(ctrl) = rt.engine_control.lock().unwrap().as_ref()
        {
            ctrl.update_rules(profile.rules.clone());
        }

        self.telemetry_hub.emit(CoreEvent::ConfigUpdated);
        Ok(())
    }

    pub fn delete_host(&self, host_id: &str) -> Result<(), ConfigError> {
        self.disconnect_host(host_id);
        {
            let mut cfg = self.config.lock().unwrap();
            let mut next = cfg.clone();
            let prev_len = next.hosts.len();
            next.hosts.retain(|h| h.id != host_id);
            if next.hosts.len() == prev_len {
                return Err(ConfigError::HostNotFound(host_id.to_string()));
            }
            save_config(&self.config_path, &next)?;
            *cfg = next;
        }
        let _ = self.credentials.delete_password(host_id);
        self.host_telemetry.lock().unwrap().remove(host_id);
        self.telemetry_hub.emit(CoreEvent::ConfigUpdated);
        Ok(())
    }

    pub fn set_host_rules(&self, host_id: &str, rules: Vec<ForwardRule>) -> Result<(), ConfigError> {
        let updated_rules = {
            let mut cfg = self.config.lock().unwrap();
            let mut next = cfg.clone();
            let Some(host) = next.find_host_mut(host_id) else {
                return Err(ConfigError::HostNotFound(host_id.to_string()));
            };
            host.rules = rules.clone();
            save_config(&self.config_path, &next)?;
            *cfg = next;
            rules
        };

        if let Some(rt) = self.runtimes.lock().unwrap().get(host_id)
            && let Some(ctrl) = rt.engine_control.lock().unwrap().as_ref()
        {
            ctrl.update_rules(updated_rules);
        }

        self.telemetry_hub.log(
            LogLevel::Info,
            Some(host_id),
            "forwarding rules updated and reconciled",
        );
        self.telemetry_hub.emit(CoreEvent::ConfigUpdated);
        Ok(())
    }

    /// Trust and pin a host's SHA-256 certificate fingerprint (TOFU confirmation), then optionally reconnect.
    pub fn trust_host_certificate(&self, host_id: &str, sha256: &str) -> Result<(), ConfigError> {
        {
            let mut cfg = self.config.lock().unwrap();
            let mut next = cfg.clone();
            let Some(host) = next.find_host_mut(host_id) else {
                return Err(ConfigError::HostNotFound(host_id.to_string()));
            };
            host.pinned_cert_sha256 = Some(sha256.to_string());
            save_config(&self.config_path, &next)?;
            *cfg = next;
        }
        self.telemetry_hub.log(
            LogLevel::Info,
            Some(host_id),
            format!("pinned TLS certificate SHA-256 {sha256}"),
        );
        self.telemetry_hub.emit(CoreEvent::ConfigUpdated);
        Ok(())
    }

    pub fn set_password(&self, host_id: &str, password: &str) -> Result<(), CredentialError> {
        self.telemetry_hub.register_secret(password);
        self.credentials.set_password(host_id, password)
    }

    pub fn has_password(&self, host_id: &str) -> bool {
        self.credentials.has_password(host_id)
    }

    pub fn connect_host(self: &Arc<Self>, host_id: &str) -> Result<(), ConfigError> {
        let profile = self
            .config
            .lock()
            .unwrap()
            .find_host(host_id)
            .cloned()
            .ok_or_else(|| ConfigError::HostNotFound(host_id.to_string()))?;

        // If already running (e.g. Yielded or Reconnecting), trigger immediate reclaim/retry
        if let Some(rt) = self.runtimes.lock().unwrap().get(host_id)
            && !rt.task.is_finished()
        {
            let _ = rt.reclaim_tx.send(());
            return Ok(());
        }

        let (stop_tx, stop_rx) = watch::channel(false);
        let (reclaim_tx, mut reclaim_rx) = tokio::sync::mpsc::unbounded_channel::<()>();
        let engine_control = Arc::new(Mutex::new(None));

        let mgr = Arc::clone(self);
        let id = profile.id.clone();
        let engine_control_task = Arc::clone(&engine_control);

        let task = tokio::spawn(async move {
            let mut backoff = BackoffPolicy::default();
            loop {
                if *stop_rx.borrow() {
                    mgr.update_host_state(&id, HostState::Idle);
                    break;
                }

                let Some(current_profile) = mgr.config.lock().unwrap().find_host(&id).cloned() else {
                    mgr.update_host_state(&id, HostState::Idle);
                    break;
                };

                let password = match mgr.credentials.get_password(&id) {
                    Ok(pw) => {
                        mgr.telemetry_hub.register_secret(&pw);
                        pw
                    }
                    Err(err) => {
                        let msg = match err {
                            CredentialError::NotFound(_) => {
                                "missing saved password for host; edit the host and re-enter the password".to_string()
                            }
                            other => format!("failed to load saved password: {other}"),
                        };
                        mgr.telemetry_hub.log(LogLevel::Error, Some(&id), &msg);
                        mgr.update_host_state(&id, HostState::AuthFailed { reason: msg });
                        // Wait for manual reclaim or stop
                        if !wait_for_reclaim_or_stop(&mut reclaim_rx, &mut stop_rx.clone(), None).await {
                            mgr.update_host_state(&id, HostState::Idle);
                            break;
                        }
                        continue;
                    }
                };

                mgr.update_host_state(&id, HostState::Connecting);
                mgr.telemetry_hub.log(
                    LogLevel::Info,
                    Some(&id),
                    format!("connecting headless RDP to {}", current_profile.endpoint()),
                );

                let (connected_tx, connected_rx) = oneshot::channel::<String>();
                let (tel_tx, mut tel_rx) = watch::channel(EngineTelemetrySnapshot::default());
                let (ctrl_tx, ctrl_rx) = oneshot::channel::<EngineControl>();

                // Forward engine telemetry & control handle while session runs
                let mgr_tel = Arc::clone(&mgr);
                let id_tel = id.clone();
                let ctrl_slot = Arc::clone(&engine_control_task);
                let forwarder = tokio::spawn(async move {
                    if let Ok(ctrl) = ctrl_rx.await {
                        *ctrl_slot.lock().unwrap() = Some(ctrl);
                    }
                    while tel_rx.changed().await.is_ok() {
                        let snap = tel_rx.borrow().clone();
                        mgr_tel.apply_engine_telemetry(&id_tel, snap);
                    }
                });

                let mgr_conn = Arc::clone(&mgr);
                let id_conn = id.clone();
                let conn_watcher = tokio::spawn(async move {
                    if let Ok(sha256) = connected_rx.await {
                        mgr_conn.update_host_state(&id_conn, HostState::Connected);
                        mgr_conn.telemetry_hub.log(
                            LogLevel::Info,
                            Some(&id_conn),
                            format!("connected (TLS SHA-256: {sha256})"),
                        );
                    }
                });

                let params = RdpSessionParams {
                    host: current_profile.host.clone(),
                    port: current_profile.port,
                    username: current_profile.username.clone(),
                    password,
                    domain: current_profile.domain.clone(),
                    tls_policy: current_profile.tls_policy,
                    pinned_cert_sha256: current_profile.pinned_cert_sha256.clone(),
                    rules: current_profile.rules.clone(),
                };

                let was_connected = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let reason = run_rdp_session(
                    params,
                    stop_rx.clone(),
                    Some(connected_tx),
                    tel_tx,
                    Some(ctrl_tx),
                )
                .await;

                forwarder.abort();
                conn_watcher.abort();
                let logoff_intent = engine_control_task
                    .lock()
                    .unwrap()
                    .take()
                    .map(|ctrl| ctrl.logoff_intent())
                    .unwrap_or_default();
                let signed_out = logoff_intent.explains(&reason);
                let reason = if signed_out { DisconnectReason::UserStopped } else { reason };

                if mgr
                    .host_telemetry
                    .lock()
                    .unwrap()
                    .get(&id)
                    .is_some_and(|t| t.state == HostState::Connected)
                {
                    was_connected.store(true, std::sync::atomic::Ordering::Relaxed);
                    backoff.reset();
                }

                let action = decide_reconnect_action(&reason, &current_profile.yield_policy, &mut backoff);
                match action {
                    ReconnectAction::StayIdle => {
                        let msg = if signed_out {
                            "remote session ended after a sign-out request"
                        } else {
                            "disconnected by user"
                        };
                        mgr.telemetry_hub.log(LogLevel::Info, Some(&id), msg);
                        mgr.update_host_state(&id, HostState::Idle);
                        break;
                    }
                    ReconnectAction::Yield { auto_reclaim } => {
                        let reason_str = format!("session yielded ({reason:?})");
                        mgr.telemetry_hub.log(LogLevel::Warn, Some(&id), &reason_str);
                        mgr.update_host_state(
                            &id,
                            HostState::Yielded {
                                reason: reason_str,
                                auto_reclaim_secs: auto_reclaim.map(|d| d.as_secs()),
                            },
                        );
                        if !wait_for_reclaim_or_stop(&mut reclaim_rx, &mut stop_rx.clone(), auto_reclaim).await {
                            mgr.update_host_state(&id, HostState::Idle);
                            break;
                        }
                    }
                    ReconnectAction::PauseAuthFailed => {
                        let reason_str = "RDP authentication failed (verify credentials)".to_string();
                        mgr.telemetry_hub.log(LogLevel::Error, Some(&id), &reason_str);
                        mgr.update_host_state(&id, HostState::AuthFailed { reason: reason_str });
                        if !wait_for_reclaim_or_stop(&mut reclaim_rx, &mut stop_rx.clone(), None).await {
                            mgr.update_host_state(&id, HostState::Idle);
                            break;
                        }
                    }
                    ReconnectAction::PauseCertUntrusted {
                        endpoint,
                        sha256,
                        detail,
                    } => {
                        mgr.telemetry_hub.log(
                            LogLevel::Warn,
                            Some(&id),
                            format!("untrusted TLS cert on {endpoint}: {sha256}"),
                        );
                        mgr.update_host_state(
                            &id,
                            HostState::CertUntrusted {
                                endpoint,
                                sha256,
                                detail,
                            },
                        );
                        if !wait_for_reclaim_or_stop(&mut reclaim_rx, &mut stop_rx.clone(), None).await {
                            mgr.update_host_state(&id, HostState::Idle);
                            break;
                        }
                    }
                    ReconnectAction::RetryAfter(delay) => {
                        let reason_str = format!("{reason:?}");
                        mgr.telemetry_hub.log(
                            LogLevel::Warn,
                            Some(&id),
                            format!("reconnecting in {}s ({reason_str})", delay.as_secs()),
                        );
                        mgr.update_host_state(
                            &id,
                            HostState::Reconnecting {
                                attempt: backoff.attempt(),
                                next_retry_secs: delay.as_secs(),
                                reason: reason_str,
                            },
                        );
                        if !wait_for_reclaim_or_stop(&mut reclaim_rx, &mut stop_rx.clone(), Some(delay)).await {
                            mgr.update_host_state(&id, HostState::Idle);
                            break;
                        }
                    }
                    ReconnectAction::EnterError => {
                        let reason_str = format!("{reason:?}");
                        mgr.telemetry_hub.log(LogLevel::Error, Some(&id), &reason_str);
                        mgr.update_host_state(&id, HostState::Error { reason: reason_str });
                        break;
                    }
                }
            }
        });

        self.runtimes.lock().unwrap().insert(
            host_id.to_string(),
            HostRuntime {
                stop_tx,
                reclaim_tx,
                engine_control,
                task,
            },
        );
        Ok(())
    }

    pub fn disconnect_host(&self, host_id: &str) {
        if let Some(rt) = self.runtimes.lock().unwrap().remove(host_id) {
            let _ = rt.stop_tx.send(true);
            if let Some(ctrl) = rt.engine_control.lock().unwrap().as_ref() {
                ctrl.shutdown();
            }
        }
        self.update_host_state(host_id, HostState::Idle);
    }

    /// Asks the agent to sign out the remote Windows session. The outcome arrives through telemetry.
    pub fn logoff_host(&self, host_id: &str) -> Result<(), ConfigError> {
        let available = self
            .host_telemetry
            .lock()
            .unwrap()
            .get(host_id)
            .is_some_and(|t| t.state == HostState::Connected && t.logoff.can_request());
        let ctrl = self
            .runtimes
            .lock()
            .unwrap()
            .get(host_id)
            .and_then(|rt| rt.engine_control.lock().unwrap().clone());
        let Some(ctrl) = ctrl.filter(|_| available) else {
            return Err(ConfigError::LogoffUnavailable);
        };
        self.telemetry_hub
            .log(LogLevel::Info, Some(host_id), "signing out the remote session");
        ctrl.request_logoff();
        Ok(())
    }

    pub fn disconnect_all(&self) {
        let ids: Vec<String> = self.runtimes.lock().unwrap().keys().cloned().collect();
        for id in ids {
            self.disconnect_host(&id);
        }
    }

    fn update_host_state(&self, host_id: &str, state: HostState) {
        {
            let mut map = self.host_telemetry.lock().unwrap();
            let entry = map
                .entry(host_id.to_string())
                .or_insert_with(|| HostTelemetry::idle(host_id));
            entry.state = state.clone();
            if !matches!(state, HostState::Connected) {
                entry.active_streams = 0;
                entry.rtt_ms = None;
                entry.remote_generation = None;
                entry.logoff = LogoffStatus::Unknown;
            }
        }
        self.telemetry_hub.emit(CoreEvent::HostStateChanged {
            host_id: host_id.to_string(),
            state,
        });
    }

    fn apply_engine_telemetry(&self, host_id: &str, snap: EngineTelemetrySnapshot) {
        let mut logoff_problem = None;
        let updated = {
            let mut map = self.host_telemetry.lock().unwrap();
            let entry = map
                .entry(host_id.to_string())
                .or_insert_with(|| HostTelemetry::idle(host_id));
            entry.active_streams = snap.active_streams;
            entry.total_bytes_tx = snap.total_bytes_tx;
            entry.total_bytes_rx = snap.total_bytes_rx;
            entry.rtt_ms = snap.rtt_ms;
            entry.remote_generation = snap.remote_generation;
            if entry.logoff != snap.logoff {
                logoff_problem = match &snap.logoff {
                    LogoffStatus::Failed { reason } => Some(format!("Windows refused the sign-out: {reason}")),
                    LogoffStatus::TimedOut => {
                        Some("sign-out did not finish: the session is still connected".to_string())
                    }
                    _ => None,
                };
                entry.logoff = snap.logoff;
            }
            entry.rules = snap.rules;
            entry.clone()
        };
        if let Some(msg) = logoff_problem {
            self.telemetry_hub.log(LogLevel::Warn, Some(host_id), msg);
        }
        self.telemetry_hub
            .emit(CoreEvent::TelemetryUpdated { telemetry: updated });
    }
}

async fn wait_for_reclaim_or_stop(
    reclaim_rx: &mut tokio::sync::mpsc::UnboundedReceiver<()>,
    stop_rx: &mut watch::Receiver<bool>,
    timeout: Option<std::time::Duration>,
) -> bool {
    match timeout {
        Some(dur) => {
            tokio::select! {
                _ = tokio::time::sleep(dur) => true,
                maybe = reclaim_rx.recv() => maybe.is_some(),
                _ = stop_rx.changed() => !*stop_rx.borrow(),
            }
        }
        None => {
            tokio::select! {
                maybe = reclaim_rx.recv() => maybe.is_some(),
                _ = stop_rx.changed() => !*stop_rx.borrow(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyring::MemoryCredentialStore;

    #[test]
    fn set_ui_prefs_persists_without_touching_hosts() {
        let dir = std::env::temp_dir().join(format!("rdptun-mgr-{}", uuid::Uuid::new_v4()));
        let path = dir.join("config.toml");
        let mgr = TunnelManager::new(path.clone(), Arc::new(MemoryCredentialStore::default())).unwrap();
        let mut host = HostProfile::new("H", "10.0.0.1", 3389, "u");
        host.rules.push(ForwardRule::new_tcp("SSH", "127.0.0.1", 2222, "10.0.0.2", 22));
        let mut cfg = mgr.get_config();
        cfg.hosts.push(host);
        save_config(&path, &cfg).unwrap();
        let mgr = TunnelManager::new(path.clone(), Arc::new(MemoryCredentialStore::default())).unwrap();
        let hosts_before = mgr.get_config().hosts;

        mgr.set_ui_prefs(UiLanguage::ZhHans, UiTheme::Dark).unwrap();

        assert_eq!(mgr.get_ui_prefs(), (UiLanguage::ZhHans, UiTheme::Dark));
        assert_eq!(mgr.get_config().hosts, hosts_before);
        let reloaded = load_config(&path).unwrap();
        assert_eq!((reloaded.ui_language, reloaded.ui_theme), (UiLanguage::ZhHans, UiTheme::Dark));
        assert_eq!(reloaded.hosts, hosts_before);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

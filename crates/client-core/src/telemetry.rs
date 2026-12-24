use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

use crate::state::HostState;

pub const DEFAULT_LOG_CAPACITY: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp_ms: u64,
    pub level: LogLevel,
    pub host_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleTelemetry {
    pub rule_id: String,
    pub active_connections: u32,
    pub bytes_tx: u64,
    pub bytes_rx: u64,
    pub listening: bool,
    pub last_error: Option<String>,
}

/// Whether the remote Windows session can be signed out, and how the last request went.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LogoffStatus {
    /// No agent handshake yet.
    #[default]
    Unknown,
    Unsupported,
    Available,
    Pending,
    /// Windows refused the request.
    Failed { reason: String },
    /// The session is still up long after the request.
    TimedOut,
}

impl LogoffStatus {
    pub fn can_request(&self) -> bool {
        matches!(self, Self::Available | Self::Failed { .. } | Self::TimedOut)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostTelemetry {
    pub host_id: String,
    pub state: HostState,
    pub active_streams: u32,
    pub total_bytes_tx: u64,
    pub total_bytes_rx: u64,
    pub rtt_ms: Option<u32>,
    pub remote_generation: Option<u64>,
    pub logoff: LogoffStatus,
    pub rules: HashMap<String, RuleTelemetry>,
}

impl HostTelemetry {
    pub fn idle(host_id: impl Into<String>) -> Self {
        Self {
            host_id: host_id.into(),
            state: HostState::Idle,
            active_streams: 0,
            total_bytes_tx: 0,
            total_bytes_rx: 0,
            rtt_ms: None,
            remote_generation: None,
            logoff: LogoffStatus::Unknown,
            rules: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum CoreEvent {
    HostStateChanged {
        host_id: String,
        state: HostState,
    },
    TelemetryUpdated {
        telemetry: HostTelemetry,
    },
    LogAppended {
        entry: LogEntry,
    },
    ConfigUpdated,
}

/// Redact secrets (passwords, tokens, credentials) from any log string before storage or emission.
pub fn redact_secrets(message: &str, secrets: &[String]) -> String {
    let mut out = message.to_string();
    for secret in secrets {
        if !secret.is_empty() && out.contains(secret.as_str()) {
            out = out.replace(secret.as_str(), "[REDACTED]");
        }
    }
    // Also scrub common key=value patterns if a literal slipped through
    for key in ["password=", "passwd=", "secret=", "token="] {
        if let Some(idx) = out.to_ascii_lowercase().find(key) {
            let val_start = idx + key.len();
            let val_end = out[val_start..]
                .find(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '&')
                .map(|rel| val_start + rel)
                .unwrap_or(out.len());
            out.replace_range(val_start..val_end, "[REDACTED]");
        }
    }
    out
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Format Unix epoch milliseconds as ISO-8601 UTC (`YYYY-MM-DDTHH:MM:SS.mmmZ`).
pub fn format_timestamp_utc(timestamp_ms: u64) -> String {
    let total_secs = timestamp_ms / 1000;
    let millis = timestamp_ms % 1000;
    let days = (total_secs / 86_400) as i64;
    let rem_secs = total_secs % 86_400;
    let hour = rem_secs / 3600;
    let minute = (rem_secs % 3600) / 60;
    let second = rem_secs % 60;

    // Howard Hinnant's civil-from-days algorithm (1970-01-01 == day 0).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        year, month, day, hour, minute, second, millis
    )
}

#[derive(Debug)]
pub struct TelemetryHub {
    logs: Mutex<VecDeque<LogEntry>>,
    secrets: Mutex<Vec<String>>,
    capacity: usize,
    events_tx: broadcast::Sender<CoreEvent>,
}

impl TelemetryHub {
    pub fn new(capacity: usize) -> Arc<Self> {
        let (events_tx, _) = broadcast::channel(512);
        Arc::new(Self {
            logs: Mutex::new(VecDeque::with_capacity(capacity)),
            secrets: Mutex::new(Vec::new()),
            capacity,
            events_tx,
        })
    }

    pub fn register_secret(&self, secret: &str) {
        if secret.is_empty() {
            return;
        }
        let mut secrets = self.secrets.lock().unwrap();
        if !secrets.iter().any(|s| s == secret) {
            secrets.push(secret.to_string());
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.events_tx.subscribe()
    }

    pub fn emit(&self, event: CoreEvent) {
        let _ = self.events_tx.send(event);
    }

    pub fn log(&self, level: LogLevel, host_id: Option<&str>, message: impl AsRef<str>) {
        let redacted = {
            let secrets = self.secrets.lock().unwrap();
            redact_secrets(message.as_ref(), &secrets)
        };
        let entry = LogEntry {
            timestamp_ms: now_ms(),
            level,
            host_id: host_id.map(ToOwned::to_owned),
            message: redacted,
        };
        {
            let mut buf = self.logs.lock().unwrap();
            if buf.len() >= self.capacity {
                buf.pop_front();
            }
            buf.push_back(entry.clone());
        }
        self.emit(CoreEvent::LogAppended { entry });
    }

    pub fn recent_logs(&self, limit: usize, host_id: Option<&str>) -> Vec<LogEntry> {
        let buf = self.logs.lock().unwrap();
        let iter = buf.iter().rev().filter(|e| match host_id {
            Some(id) => e.host_id.as_deref() == Some(id),
            None => true,
        });
        let mut entries: Vec<LogEntry> = iter.take(limit).cloned().collect();
        entries.reverse();
        entries
    }

    pub fn export_logs_text(&self, host_id: Option<&str>) -> String {
        self.recent_logs(self.capacity, host_id)
            .into_iter()
            .map(|e| {
                let host = e.host_id.as_deref().unwrap_or("-");
                format!(
                    "{} [{:?}] [{}] {}",
                    format_timestamp_utc(e.timestamp_ms),
                    e.level,
                    host,
                    e.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_registered_secrets_and_ring_buffer_caps() {
        let hub = TelemetryHub::new(3);
        hub.register_secret("SuperSecret#99");
        hub.log(
            LogLevel::Info,
            Some("h1"),
            "connecting with SuperSecret#99 and password=rawpass ok",
        );
        hub.log(LogLevel::Info, Some("h1"), "line 2");
        hub.log(LogLevel::Info, Some("h1"), "line 3");
        hub.log(LogLevel::Info, Some("h1"), "line 4");

        let logs = hub.recent_logs(10, None);
        assert_eq!(logs.len(), 3);
        assert_eq!(logs[0].message, "line 2");
        assert_eq!(logs[2].message, "line 4");

        let red = redact_secrets(
            "auth failed for SuperSecret#99 password=abc123 done",
            &["SuperSecret#99".to_string()],
        );
        assert!(!red.contains("SuperSecret#99"));
        assert!(!red.contains("abc123"));
        assert!(red.contains("[REDACTED]"));
    }

    #[test]
    fn formats_utc_timestamps_and_exports_readable_logs() {
        assert_eq!(format_timestamp_utc(0), "1970-01-01T00:00:00.000Z");
        // 2024-02-29T12:34:56.789Z (leap day)
        assert_eq!(
            format_timestamp_utc(1_709_210_096_789),
            "2024-02-29T12:34:56.789Z"
        );
        // 2026-12-18T08:55:47.123Z
        assert_eq!(
            format_timestamp_utc(1_797_584_147_123),
            "2026-12-18T08:55:47.123Z"
        );

        let hub = TelemetryHub::new(8);
        hub.log(LogLevel::Warn, Some("h1"), "hello world");
        let exported = hub.export_logs_text(Some("h1"));
        assert!(exported.contains("[Warn] [h1] hello world"));
        // Verify ISO-8601 UTC prefix YYYY-MM-DDTHH:MM:SS.mmmZ
        let ts = exported.split(' ').next().unwrap_or("");
        assert_eq!(ts.len(), 24);
        assert!(ts.ends_with('Z'));
        assert_eq!(&ts[4..5], "-");
        assert_eq!(&ts[10..11], "T");
    }
}

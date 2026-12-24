use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::config::YieldPolicy;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum HostState {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisconnectReason {
    UserStopped,
    OtherConnection,
    AdminDisconnect,
    IdleTimeout,
    AuthFailure,
    CertUntrusted {
        endpoint: String,
        sha256: String,
        detail: String,
    },
    NetworkDrop,
    HeartbeatTimeout,
    Other(String),
}

/// What the end of the RDP session means after the user asked to sign out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LogoffIntent {
    #[default]
    None,
    Pending,
    TimedOut,
}

impl LogoffIntent {
    /// True when `reason` is the outcome of the sign-out, so reconnecting would sign straight back in.
    pub fn explains(self, reason: &DisconnectReason) -> bool {
        match self {
            Self::None => false,
            Self::Pending => !matches!(
                reason,
                DisconnectReason::OtherConnection | DisconnectReason::UserStopped
            ),
            // Windows can finish an accepted sign-out late.
            Self::TimedOut => *reason == DisconnectReason::AdminDisconnect,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconnectAction {
    StayIdle,
    RetryAfter(Duration),
    Yield { auto_reclaim: Option<Duration> },
    PauseAuthFailed,
    PauseCertUntrusted {
        endpoint: String,
        sha256: String,
        detail: String,
    },
    EnterError,
}

/// Classify an IronRDP `ErrorInfo` description or disconnect message into a structured `DisconnectReason`.
///
/// Observed real-host Windows RDP codes (IronRDP `ironrdp-session 0.14` surfaces
/// `ServerSetErrorInfoPdu` via `ActiveStageOutput::Terminate(GracefulDisconnectReason::Other(info.description()))`):
/// - `0x00000005` (`ProtocolIndependentCode::DisconnectedByOtherconnection`):
///   `"[Protocol independent error] Another user connected to the server, forcing the disconnection of the current connection"`
///   → `DisconnectReason::OtherConnection` (yield without fighting the interactive RDP client)
/// - `0x00000001` / `0x00000002` / `0x0000000B` / `0x0000000C` (`RpcInitiated*` / `LogoffByUser`)
///   → `DisconnectReason::AdminDisconnect`
/// - `0x00000003` / `0x00000004` (`IdleTimeout` / `LogonTimeout`)
///   → `DisconnectReason::IdleTimeout`
/// - `0x00000007` / `0x00000009` / `0x0000000A` (`ServerDeniedConnection` / `ServerInsufficientPrivileges` / `ServerFreshCredentialsRequired`)
///   and CredSSP NTLM/Negotiate `NStatusCode(0xc000006d)` (`STATUS_LOGON_FAILURE`)
///   → `DisconnectReason::AuthFailure`
/// - `0x00000019` / `0x0000001A` (`ServerShutdown` / `ServerReboot`) and TCP EOF/reset/timeout
///   → `DisconnectReason::NetworkDrop`
pub fn classify_disconnect_description(desc: &str) -> DisconnectReason {
    let lower = desc.to_ascii_lowercase();
    if lower.contains("another user connected")
        || lower.contains("disconnectedbyotherconnection")
        || lower.contains("0x00000005")
        || lower.contains("0x0000_0005")
    {
        return DisconnectReason::OtherConnection;
    }
    if lower.contains("administrative tool")
        || lower.contains("forced logoff")
        || lower.contains("logging off")
        || lower.contains("rpcinitiateddisconnect")
        || lower.contains("rpcinitiatedlogoff")
        || lower.contains("logoffbyuser")
    {
        return DisconnectReason::AdminDisconnect;
    }
    if lower.contains("idle session limit")
        || lower.contains("active session limit")
        || lower.contains("idletimeout")
        || lower.contains("logontimeout")
    {
        return DisconnectReason::IdleTimeout;
    }
    if lower.contains("denied the connection")
        || lower.contains("insufficient access")
        || lower.contains("fresh credentials")
        || lower.contains("logon_failure")
        || lower.contains("wrong_password")
        || lower.contains("credssp")
        || lower.contains("authentication")
        || lower.contains("access_denied")
        || lower.contains("0xc000006d")
        || lower.contains("0xc000006e")
        || lower.contains("0xc0000071")
        || lower.contains("0xc0000072")
        || lower.contains("0xc0000234")
    {
        return DisconnectReason::AuthFailure;
    }
    if lower.contains("eof")
        || lower.contains("reset by peer")
        || lower.contains("broken pipe")
        || lower.contains("timed out")
        || lower.contains("connection refused")
        || lower.contains("unreachable")
        || lower.contains("shutting down")
        || lower.contains("rebooting")
    {
        return DisconnectReason::NetworkDrop;
    }
    DisconnectReason::Other(desc.to_string())
}

#[derive(Debug, Clone)]
pub struct BackoffPolicy {
    pub initial: Duration,
    pub max: Duration,
    attempt: u32,
}

impl Default for BackoffPolicy {
    fn default() -> Self {
        Self {
            initial: Duration::from_secs(1),
            max: Duration::from_secs(30),
            attempt: 0,
        }
    }
}

impl BackoffPolicy {
    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    pub fn next_delay(&mut self) -> Duration {
        let exp = self.attempt.min(10);
        let base_secs = self
            .initial
            .as_secs()
            .saturating_mul(1u64 << exp)
            .min(self.max.as_secs());
        self.attempt = self.attempt.saturating_add(1);
        Duration::from_secs(base_secs.max(1))
    }
}

/// Decide the next supervisor action given a disconnect reason and yield policy.
pub fn decide_reconnect_action(
    reason: &DisconnectReason,
    yield_policy: &YieldPolicy,
    backoff: &mut BackoffPolicy,
) -> ReconnectAction {
    match reason {
        DisconnectReason::UserStopped => {
            backoff.reset();
            ReconnectAction::StayIdle
        }
        DisconnectReason::OtherConnection | DisconnectReason::AdminDisconnect => {
            backoff.reset();
            let auto_reclaim = match yield_policy {
                YieldPolicy::WaitManual => None,
                YieldPolicy::AutoReclaim { delay_secs } => {
                    Some(Duration::from_secs((*delay_secs).max(5)))
                }
            };
            ReconnectAction::Yield { auto_reclaim }
        }
        DisconnectReason::AuthFailure => {
            backoff.reset();
            ReconnectAction::PauseAuthFailed
        }
        DisconnectReason::CertUntrusted {
            endpoint,
            sha256,
            detail,
        } => {
            backoff.reset();
            ReconnectAction::PauseCertUntrusted {
                endpoint: endpoint.clone(),
                sha256: sha256.clone(),
                detail: detail.clone(),
            }
        }
        DisconnectReason::IdleTimeout
        | DisconnectReason::NetworkDrop
        | DisconnectReason::HeartbeatTimeout
        | DisconnectReason::Other(_) => ReconnectAction::RetryAfter(backoff.next_delay()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_connection_triggers_yield_not_reconnect_loop() {
        let reason = classify_disconnect_description(
            "Another user connected to the server, forcing the disconnection of the current connection",
        );
        assert_eq!(reason, DisconnectReason::OtherConnection);

        let mut backoff = BackoffPolicy::default();
        assert_eq!(
            decide_reconnect_action(&reason, &YieldPolicy::WaitManual, &mut backoff),
            ReconnectAction::Yield { auto_reclaim: None }
        );
        assert_eq!(
            decide_reconnect_action(
                &reason,
                &YieldPolicy::AutoReclaim { delay_secs: 60 },
                &mut backoff
            ),
            ReconnectAction::Yield {
                auto_reclaim: Some(Duration::from_secs(60))
            }
        );
    }

    #[test]
    fn logoff_intent_only_explains_the_end_of_the_signed_out_session() {
        use DisconnectReason::*;
        for (intent, reason, explained) in [
            (LogoffIntent::Pending, AdminDisconnect, true),
            (LogoffIntent::Pending, NetworkDrop, true),
            (LogoffIntent::Pending, Other("closed".into()), true),
            (LogoffIntent::Pending, OtherConnection, false),
            (LogoffIntent::TimedOut, AdminDisconnect, true),
            (LogoffIntent::TimedOut, NetworkDrop, false),
            (LogoffIntent::TimedOut, OtherConnection, false),
            (LogoffIntent::None, AdminDisconnect, false),
            (LogoffIntent::None, NetworkDrop, false),
        ] {
            assert_eq!(intent.explains(&reason), explained, "{intent:?} {reason:?}");
        }
    }

    #[test]
    fn auth_failure_pauses_and_network_drop_uses_capped_backoff() {
        let mut backoff = BackoffPolicy::default();
        assert_eq!(
            decide_reconnect_action(
                &DisconnectReason::AuthFailure,
                &YieldPolicy::WaitManual,
                &mut backoff
            ),
            ReconnectAction::PauseAuthFailed
        );

        let expected = [1, 2, 4, 8, 16, 30, 30];
        for secs in expected {
            assert_eq!(
                decide_reconnect_action(
                    &DisconnectReason::NetworkDrop,
                    &YieldPolicy::WaitManual,
                    &mut backoff
                ),
                ReconnectAction::RetryAfter(Duration::from_secs(secs))
            );
        }
        backoff.reset();
        assert_eq!(backoff.next_delay(), Duration::from_secs(1));
    }

    #[test]
    fn observed_windows_error_info_and_credssp_codes_classify_correctly() {
        assert_eq!(
            classify_disconnect_description(
                "[Protocol independent error] Another user connected to the server, forcing the disconnection of the current connection"
            ),
            DisconnectReason::OtherConnection
        );
        assert_eq!(
            classify_disconnect_description("CredSSP: NStatusCode(0xc000006d)"),
            DisconnectReason::AuthFailure
        );
        assert_eq!(
            classify_disconnect_description("NStatusCode(0xc0000234)"),
            DisconnectReason::AuthFailure
        );
        assert_eq!(
            classify_disconnect_description(
                "[Protocol independent error] The disconnection was initiated by the user logging off his or her session on the server"
            ),
            DisconnectReason::AdminDisconnect
        );
        assert_eq!(
            classify_disconnect_description(
                "[Protocol independent error] The remote server is busy rebooting"
            ),
            DisconnectReason::NetworkDrop
        );
    }
}

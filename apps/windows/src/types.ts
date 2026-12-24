export type RuleKind = "tcp" | "socks5";
export type TlsPolicy = "strict" | "tofu" | "insecure";

export type YieldPolicy =
  | { mode: "wait_manual" }
  | { mode: "auto_reclaim"; delay_secs: number };

export interface ForwardRule {
  id: string;
  name: string;
  kind: RuleKind;
  bind_addr: string;
  bind_port: number;
  target_host: string;
  target_port: number;
  enabled: boolean;
  allow_non_loopback: boolean;
}

export interface HostProfile {
  id: string;
  name: string;
  host: string;
  port: number;
  username: string;
  domain: string | null;
  tls_policy: TlsPolicy;
  pinned_cert_sha256: string | null;
  yield_policy: YieldPolicy;
  auto_connect: boolean;
  rules: ForwardRule[];
}

export type HostState =
  | { state: "idle" }
  | { state: "connecting" }
  | { state: "connected" }
  | { state: "reconnecting"; attempt: number; next_retry_secs: number; reason: string }
  | { state: "yielded"; reason: string; auto_reclaim_secs: number | null }
  | { state: "auth_failed"; reason: string }
  | { state: "cert_untrusted"; endpoint: string; sha256: string; detail: string }
  | { state: "error"; reason: string };

export interface RuleTelemetry {
  rule_id: string;
  active_connections: number;
  bytes_tx: number;
  bytes_rx: number;
  listening: boolean;
  last_error: string | null;
}

export type LogoffStatus =
  | { status: "unknown" }
  | { status: "unsupported" }
  | { status: "available" }
  | { status: "pending" }
  | { status: "failed"; reason: string }
  | { status: "timed_out" };

export interface HostTelemetry {
  host_id: string;
  state: HostState;
  active_streams: number;
  total_bytes_tx: number;
  total_bytes_rx: number;
  rtt_ms: number | null;
  remote_generation: number | null;
  logoff: LogoffStatus;
  rules: Record<string, RuleTelemetry>;
}

export interface LogEntry {
  timestamp_ms: number;
  level: "debug" | "info" | "warn" | "error";
  host_id: string | null;
  message: string;
}

export type CoreEvent =
  | { event: "host_state_changed"; host_id: string; state: HostState }
  | { event: "telemetry_updated"; telemetry: HostTelemetry }
  | { event: "log_appended"; entry: LogEntry }
  | { event: "config_updated" };

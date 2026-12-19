// Dev-only fake backend for README screenshots: `npm run dev`, open http://localhost:1420/?demo.
// Uses documentation addresses (RFC 5737) and no real hosts or accounts.
import { mockIPC } from "@tauri-apps/api/mocks";
import type { HostProfile, HostTelemetry, LogEntry } from "./types";
import type { UiPrefs } from "./i18n";

const rule = (id: string, name: string, bind_port: number, target_host: string, target_port: number) => ({
  id,
  name,
  kind: "tcp" as const,
  bind_addr: "127.0.0.1",
  bind_port,
  target_host,
  target_port,
  enabled: true,
  allow_non_loopback: false,
});

const host = (id: string, name: string, ip: string, rules: HostProfile["rules"]): HostProfile => ({
  id,
  name,
  host: ip,
  port: 3389,
  username: "demo",
  domain: null,
  tls_policy: "tofu",
  pinned_cert_sha256: "00".repeat(32),
  yield_policy: { mode: "wait_manual" },
  auto_connect: false,
  rules,
});

const hosts: HostProfile[] = [
  host("lab", "Lab Jump Host", "192.0.2.10", [
    rule("web", "Web admin", 8080, "10.0.0.10", 80),
    { ...rule("socks", "SOCKS5", 1080, "", 0), kind: "socks5" },
    rule("pg", "Postgres", 15432, "10.0.0.21", 5432),
  ]),
  host("build", "Build Server", "192.0.2.20", [rule("ssh", "SSH", 2222, "10.0.1.5", 22)]),
  host("staging", "Staging", "198.51.100.30", []),
];

const ruleTel = (rule_id: string, active_connections: number, bytes_tx: number, bytes_rx: number) => ({
  rule_id,
  active_connections,
  bytes_tx,
  bytes_rx,
  listening: true,
  last_error: null,
});

const telemetry: HostTelemetry[] = [
  {
    host_id: "lab",
    state: { state: "connected" },
    active_streams: 3,
    total_bytes_tx: 1_887_436,
    total_bytes_rx: 24_117_248,
    rtt_ms: 18,
    remote_generation: 0x5f3a9c21,
    rules: {
      web: ruleTel("web", 2, 1_258_291, 20_971_520),
      socks: ruleTel("socks", 1, 629_145, 3_145_728),
      pg: ruleTel("pg", 0, 0, 0),
    },
  },
  {
    host_id: "staging",
    state: { state: "reconnecting", attempt: 2, next_retry_secs: 8, reason: "connection reset" },
    active_streams: 0,
    total_bytes_tx: 0,
    total_bytes_rx: 0,
    rtt_ms: null,
    remote_generation: null,
    rules: {},
  },
];

const t0 = Date.now() - 5 * 60_000;
const logs: LogEntry[] = [
  [0, "info", "lab", "Connecting to 192.0.2.10:3389"],
  [2_000, "info", "lab", "TLS certificate matches pinned fingerprint"],
  [3_500, "info", "lab", "Agent ready, generation 5f3a9c21"],
  [4_000, "info", "lab", "Listening on 127.0.0.1:8080 (Web admin)"],
  [4_100, "info", "lab", "Listening on 127.0.0.1:1080 (SOCKS5)"],
  [4_200, "info", "lab", "Listening on 127.0.0.1:15432 (Postgres)"],
  [240_000, "warn", "staging", "Connection reset, retry #2 in 8s"],
].map(([dt, level, host_id, message]) => ({
  timestamp_ms: t0 + (dt as number),
  level: level as LogEntry["level"],
  host_id: host_id as string,
  message: message as string,
}));

export function installDemoBackend() {
  const params = new URLSearchParams(location.search);
  const theme = params.get("theme");
  const prefs: UiPrefs = {
    language: "system",
    theme: theme === "light" || theme === "dark" ? theme : "system",
    resolvedLanguage: params.get("lang") === "en" ? "en" : "zh-Hans",
  };
  mockIPC(
    (cmd) => {
      switch (cmd) {
        case "get_ui_prefs":
          return prefs;
        case "list_hosts":
          return hosts;
        case "telemetry_snapshot":
          return telemetry;
        case "recent_logs":
          return logs;
      }
    },
    { shouldMockEvents: true }
  );
}

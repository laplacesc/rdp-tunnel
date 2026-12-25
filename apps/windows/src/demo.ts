// Dev-only fake backend for README screenshots: `npm run dev`, open http://localhost:1420/?demo.
// Uses documentation addresses (RFC 5737) and no real hosts or accounts.
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { version } from "../package.json";
import type { ReleaseInfo } from "./update";
import type { HostProfile, HostTelemetry, LogEntry, LogoffStatus } from "./types";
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

// ?logoff=unsupported|pending|failed|timed_out shows the other sign-out states.
const demoLogoff = (): LogoffStatus => {
  const status = new URLSearchParams(location.search).get("logoff");
  switch (status) {
    case "unsupported":
    case "pending":
    case "timed_out":
      return { status };
    case "failed":
      return { status, reason: "Access is denied. (0x80070005)" };
    default:
      return { status: "available" };
  }
};

const telemetry: HostTelemetry[] = [
  {
    host_id: "lab",
    state: { state: "connected" },
    active_streams: 3,
    total_bytes_tx: 1_887_436,
    total_bytes_rx: 24_117_248,
    rtt_ms: 18,
    remote_generation: 0x5f3a9c21,
    logoff: demoLogoff(),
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
    logoff: { status: "unknown" },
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

const demoRelease: ReleaseInfo = {
  version: "1.4.0",
  published_at: "2026-12-20T08:00:00Z",
  notes:
    "# v1.4.0 — 2026-12-20\n\n## 重点变化\n- 控制端左下角显示版本号，可检查更新\n- 后台每日自动检查新版本并在版本号上提示\n- 下载更新前校验 `SHA-256`\n\n## 修复\n- 修复诊断日志展开后无法滚动、底部被截断\n\n## 贡献者\n感谢 @laplacesc 的贡献。查看 [完整变更日志](https://github.com/laplacesc/rdp-tunnel/compare/v1.3.0...v1.4.0)。",
  html_url: "https://github.com/laplacesc/rdp-tunnel/releases/tag/v1.4.0",
  asset_name: "rdp-tunnel_1.4.0_windows_amd64.exe",
  asset_url: "https://example.invalid/rdp-tunnel_1.4.0_windows_amd64.exe",
  asset_size: 20 * 1048576,
  sums_url: "https://example.invalid/rdp-tunnel_1.4.0_checksums.txt",
};

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Fake download: ~4 s of progress, then reports failure so the demo never "installs". */
async function demoDownload(cancelled: () => boolean) {
  for (let done = 0; done <= demoRelease.asset_size; done += 1048576) {
    if (cancelled()) throw { kind: "cancelled" };
    await emit("rdptun://update-progress", { downloaded: done, total: demoRelease.asset_size });
    await sleep(200);
  }
  return "demo";
}

export function installDemoBackend() {
  const params = new URLSearchParams(location.search);
  // ?update shows the background-check badge; otherwise the demo is up to date.
  const hasUpdate = params.has("update");
  let cancelled = false;
  if (hasUpdate) setTimeout(() => void emit("rdptun://update-available", demoRelease), 500);
  const theme = params.get("theme");
  const prefs: UiPrefs = {
    language: "system",
    theme: theme === "light" || theme === "dark" ? theme : "system",
    resolvedLanguage: params.get("lang") === "en" ? "en" : "zh-Hans",
  };
  let launchAtLogin = false;
  mockIPC(
    (cmd, args) => {
      switch (cmd) {
        case "get_ui_prefs":
          return prefs;
        case "get_launch_at_login":
          return launchAtLogin;
        case "set_launch_at_login":
          launchAtLogin = !!args && "enabled" in args && args.enabled === true;
          return;
        case "list_hosts":
          return hosts;
        case "telemetry_snapshot":
          return telemetry;
        case "recent_logs":
          return logs;
        case "app_version":
          return version;
        case "check_for_update":
          return sleep(800).then(() => (hasUpdate ? demoRelease : null));
        case "download_update":
          cancelled = false;
          return demoDownload(() => cancelled);
        case "cancel_update_download":
          cancelled = true;
          return;
        case "install_update":
          throw { kind: "io", detail: "demo mode: install disabled" };
      }
    },
    { shouldMockEvents: true }
  );
}

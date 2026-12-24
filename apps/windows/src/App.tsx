import React, { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  CoreEvent,
  ForwardRule,
  HostProfile,
  HostState,
  HostTelemetry,
  LogEntry,
  RuleKind,
} from "./types";
import { useI18n, type LanguagePref, type Messages, type ThemePref } from "./i18n";
import { UpdateDialog, useUpdater, VersionButton } from "./update";

function formatBytes(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx += 1;
  }
  return idx === 0 ? `${bytes} B` : `${val.toFixed(1)} ${units[idx]}`;
}

// Same tags as the macOS console.
const LEVEL_TAG: Record<LogEntry["level"], string> = { debug: "DBG", info: "INF", warn: "WRN", error: "ERR" };

function formatTime(ms: number): string {
  const d = new Date(ms);
  return d.toTimeString().slice(0, 8);
}

function statusLabel(s: HostState, t: Messages): string {
  switch (s.state) {
    case "idle":
      return t.status.idle;
    case "connecting":
      return t.status.connecting;
    case "connected":
      return t.status.connected;
    case "reconnecting":
      return t.status.retry(s.attempt, s.next_retry_secs);
    case "yielded":
      return s.auto_reclaim_secs ? t.status.yieldedFor(s.auto_reclaim_secs) : t.status.yielded;
    case "auth_failed":
      return t.status.authFailed;
    case "cert_untrusted":
      return t.status.trustCert;
    case "error":
      return t.status.error;
  }
}

type HostModal = null | { mode: "add" } | { mode: "edit"; host: HostProfile };
type RuleModal = null | { mode: "add" } | { mode: "edit"; rule: ForwardRule };
type Confirm =
  | null
  | { kind: "host"; host: HostProfile }
  | { kind: "rule"; rule: ForwardRule }
  | { kind: "logoff"; host: HostProfile };

function confirmText(c: NonNullable<Confirm>, t: Messages) {
  switch (c.kind) {
    case "host":
      return {
        title: t.confirmHostTitle,
        message: t.confirmHostMessage(c.host.name, c.host.host, c.host.port),
        confirmLabel: t.delete,
      };
    case "rule":
      return {
        title: t.confirmRuleTitle,
        message: t.confirmRuleMessage(c.rule.name, c.rule.bind_addr, c.rule.bind_port),
        confirmLabel: t.delete,
      };
    case "logoff":
      return {
        title: t.logoffTitle,
        message: t.logoffMessage(c.host.name),
        confirmLabel: t.logoffConfirm,
      };
  }
}

const emptyHostForm = { name: "", host: "", port: "3389", username: "", password: "" };
const emptyRuleForm = {
  name: "",
  kind: "tcp" as RuleKind,
  bind_addr: "127.0.0.1",
  bind_port: "2222",
  target_host: "10.0.0.10",
  target_port: "22",
};

function ConfirmDialog(props: {
  title: string;
  message: string;
  cancelLabel: string;
  confirmLabel: string;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  // Return focus to the opener (e.g. "Delete rule…") so keyboard use continues in the parent dialog.
  // Captured at first render: by effect time autoFocus has already moved focus to Cancel.
  const [opener] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => () => opener?.focus(), [opener]);
  return (
    <div className="modal-backdrop modal-top">
      <div
        className="modal-card modal-confirm"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-title"
        aria-describedby="confirm-message"
      >
        <h2 id="confirm-title">{props.title}</h2>
        <p id="confirm-message" className="text-secondary">
          {props.message}
        </p>
        <div className="actions-row modal-actions">
          <button className="btn" type="button" autoFocus onClick={props.onCancel}>
            {props.cancelLabel}
          </button>
          <button className="btn btn-danger" type="button" onClick={props.onConfirm}>
            {props.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

function emptyTelemetry(hostId: string): HostTelemetry {
  return {
    host_id: hostId,
    state: { state: "idle" },
    active_streams: 0,
    total_bytes_tx: 0,
    total_bytes_rx: 0,
    rtt_ms: null,
    remote_generation: null,
    logoff: { status: "unknown" },
    rules: {},
  };
}

export function App() {
  const { t, prefs, setPrefs } = useI18n();
  const themeOptions = [
    ["system", t.followSystem],
    ["light", t.light],
    ["dark", t.dark],
  ] as const satisfies readonly (readonly [ThemePref, string])[];
  const languageOptions = [
    ["system", t.followSystem],
    ["zh-Hans", "简体中文"],
    ["en", "English"],
  ] as const satisfies readonly (readonly [LanguagePref, string])[];
  const [showSettings, setShowSettings] = useState(false);
  const [launchAtLogin, setLaunchAtLogin] = useState(false);
  const [hosts, setHosts] = useState<HostProfile[]>([]);
  const [selectedHostId, setSelectedHostId] = useState<string | null>(null);
  const [telemetryMap, setTelemetryMap] = useState<Record<string, HostTelemetry>>({});
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [logFilter, setLogFilter] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [hostModal, setHostModal] = useState<HostModal>(null);
  const [ruleModal, setRuleModal] = useState<RuleModal>(null);
  const [confirm, setConfirm] = useState<Confirm>(null);
  const updater = useUpdater(t);

  // Read on every visit: the registry entry can change outside the app.
  useEffect(() => {
    if (showSettings) void invoke<boolean>("get_launch_at_login").then(setLaunchAtLogin);
  }, [showSettings]);

  const toggleLaunchAtLogin = async () => {
    try {
      await invoke("set_launch_at_login", { enabled: !launchAtLogin });
      setLaunchAtLogin(!launchAtLogin);
    } catch (err) {
      setErrorMsg(t.launchAtLoginFailed(String(err)));
    }
  };

  // Window-level so Escape still works after focus falls to <body> (e.g. the confirm dialog unmounted).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (confirm) setConfirm(null);
      else if (ruleModal) setRuleModal(null);
      else if (hostModal) setHostModal(null);
      else updater.close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [confirm, ruleModal, hostModal, updater.close]);
  const [hostForm, setHostForm] = useState(emptyHostForm);
  const [ruleForm, setRuleForm] = useState(emptyRuleForm);

  const openHostModal = (m: NonNullable<HostModal>) => {
    setHostForm(
      m.mode === "edit"
        ? {
            name: m.host.name,
            host: m.host.host,
            port: String(m.host.port),
            username: m.host.username,
            password: "",
          }
        : emptyHostForm
    );
    setHostModal(m);
  };

  const openRuleModal = (m: NonNullable<RuleModal>) => {
    setRuleForm(
      m.mode === "edit"
        ? {
            name: m.rule.name,
            kind: m.rule.kind,
            bind_addr: m.rule.bind_addr,
            bind_port: String(m.rule.bind_port),
            target_host: m.rule.target_host || emptyRuleForm.target_host,
            target_port: m.rule.target_port ? String(m.rule.target_port) : emptyRuleForm.target_port,
          }
        : emptyRuleForm
    );
    setRuleModal(m);
  };

  const refresh = async () => {
    try {
      const [h, t, l] = await Promise.all([
        invoke<HostProfile[]>("list_hosts"),
        invoke<HostTelemetry[]>("telemetry_snapshot"),
        invoke<LogEntry[]>("recent_logs", { limit: 200, hostId: null }),
      ]);
      setHosts(h);
      setSelectedHostId((prev) => (prev && h.some((x) => x.id === prev) ? prev : h[0]?.id ?? null));
      const nextMap: Record<string, HostTelemetry> = {};
      for (const item of t) {
        nextMap[item.host_id] = item;
      }
      setTelemetryMap(nextMap);
      setLogs(l);
    } catch (e) {
      setErrorMsg(String(e));
    }
  };

  useEffect(() => {
    void refresh();
    const unlistenPromise = listen<CoreEvent>("rdptun://event", (ev) => {
      const payload = ev.payload;
      if (payload.event === "config_updated") {
        void refresh();
      } else if (payload.event === "telemetry_updated") {
        setTelemetryMap((prev) => ({
          ...prev,
          [payload.telemetry.host_id]: payload.telemetry,
        }));
      } else if (payload.event === "host_state_changed") {
        setTelemetryMap((prev) => {
          const cur = prev[payload.host_id] ?? emptyTelemetry(payload.host_id);
          return { ...prev, [payload.host_id]: { ...cur, state: payload.state } };
        });
      } else if (payload.event === "log_appended") {
        setLogs((prev) => [...prev.slice(-499), payload.entry]);
      }
    });

    return () => {
      void unlistenPromise.then((u) => u());
    };
  }, []);

  const selectedHost = useMemo(
    () => hosts.find((h) => h.id === selectedHostId) ?? hosts[0] ?? null,
    [hosts, selectedHostId]
  );

  const selectedTel = selectedHost
    ? telemetryMap[selectedHost.id] ?? emptyTelemetry(selectedHost.id)
    : null;

  const isRunning =
    selectedTel?.state.state === "connected" ||
    selectedTel?.state.state === "connecting" ||
    selectedTel?.state.state === "reconnecting";

  const handleSaveHost = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!hostModal) return;
    const fields = {
      name: hostForm.name.trim() || hostForm.host.trim(),
      host: hostForm.host.trim(),
      port: Number(hostForm.port) || 3389,
      username: hostForm.username.trim(),
    };
    // Edit keeps the id and every field the form does not show.
    const profile: HostProfile =
      hostModal.mode === "edit"
        ? { ...hostModal.host, ...fields }
        : {
            id: crypto.randomUUID(),
            ...fields,
            domain: null,
            tls_policy: "tofu",
            pinned_cert_sha256: null,
            yield_policy: { mode: "wait_manual" },
            auto_connect: false,
            rules: [],
          };
    try {
      await invoke("upsert_host", { profile, password: hostForm.password || null });
      setHostModal(null);
      setSelectedHostId(profile.id);
      setShowSettings(false);
      await refresh();
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const saveRules = async (hostId: string, rules: ForwardRule[]) => {
    await invoke("set_host_rules", { hostId, rules });
    await refresh();
  };

  const handleSaveRule = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedHost || !ruleModal) return;
    const fields = {
      name:
        ruleForm.name.trim() ||
        (ruleForm.kind === "socks5" ? "SOCKS5" : `TCP ${ruleForm.bind_port}`),
      kind: ruleForm.kind,
      bind_addr: ruleForm.bind_addr.trim(),
      bind_port: Number(ruleForm.bind_port) || 2222,
      target_host: ruleForm.kind === "tcp" ? ruleForm.target_host.trim() : "",
      target_port: ruleForm.kind === "tcp" ? Number(ruleForm.target_port) || 22 : 0,
    };
    const rules =
      ruleModal.mode === "edit"
        ? selectedHost.rules.map((r) => (r.id === ruleModal.rule.id ? { ...r, ...fields } : r))
        : [
            ...selectedHost.rules,
            { id: crypto.randomUUID(), ...fields, enabled: true, allow_non_loopback: false },
          ];
    try {
      await saveRules(selectedHost.id, rules);
      setRuleModal(null);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const logoffStatus = selectedTel?.logoff.status;
  const canLogoff =
    logoffStatus === "available" || logoffStatus === "failed" || logoffStatus === "timed_out";

  const handleConfirm = async () => {
    const c = confirm;
    if (!c || !selectedHost) return;
    // Close first: the error banner sits behind the modals.
    setConfirm(null);
    setHostModal(null);
    setRuleModal(null);
    try {
      if (c.kind === "host") {
        await invoke("delete_host", { hostId: c.host.id });
        await refresh(); // selection falls back to the first remaining host
      } else if (c.kind === "logoff") {
        await invoke("logoff_host", { hostId: c.host.id });
      } else {
        await saveRules(selectedHost.id, selectedHost.rules.filter((r) => r.id !== c.rule.id));
      }
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const toggleRule = async (rule: ForwardRule) => {
    if (!selectedHost) return;
    const updated = selectedHost.rules.map((r) =>
      r.id === rule.id ? { ...r, enabled: !r.enabled } : r
    );
    try {
      await invoke("set_host_rules", { hostId: selectedHost.id, rules: updated });
      await refresh();
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const hostLogs = useMemo(
    () => logs.filter((e) => !selectedHost || !e.host_id || e.host_id === selectedHost.id),
    [logs, selectedHost]
  );
  const filteredLogs = useMemo(() => {
    const q = logFilter.toLowerCase();
    return (q ? hostLogs.filter((e) => e.message.toLowerCase().includes(q)) : hostLogs).slice(-120);
  }, [hostLogs, logFilter]);
  const latestLog = hostLogs[hostLogs.length - 1];

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="sidebar-header">
          <h2 className="sidebar-title">{t.hosts}</h2>
          <button className="btn btn-sm" type="button" onClick={() => openHostModal({ mode: "add" })}>
            {t.add}
          </button>
        </div>

        <div className="sidebar-list">
          {hosts.map((host) => {
            const tel = telemetryMap[host.id] ?? emptyTelemetry(host.id);
            return (
              <button
                key={host.id}
                type="button"
                className={`host-item ${!showSettings && selectedHost?.id === host.id ? "selected" : ""}`}
                onClick={() => {
                  setSelectedHostId(host.id);
                  setShowSettings(false);
                }}
              >
                <div className="host-item-meta">
                  <span className="host-name">{host.name}</span>
                  <span className="mono text-secondary host-addr">
                    {host.host}:{host.port}
                  </span>
                </div>
                <span className="badge" data-status={tel.state.state}>
                  <span className="badge-dot" />
                  {statusLabel(tel.state, t)}
                </span>
              </button>
            );
          })}
        </div>

        <div className="sidebar-footer">
          <button
            type="button"
            className={`settings-button ${showSettings ? "selected" : ""}`}
            aria-current={showSettings ? "page" : undefined}
            onClick={() => setShowSettings(true)}
          >
            <svg className="icon" viewBox="0 0 16 16" aria-hidden="true">
              <path d="M2 4.5h5.5M11.5 4.5H14M2 11.5h2.5M8.5 11.5H14" />
              <circle cx="9.5" cy="4.5" r="2" />
              <circle cx="6.5" cy="11.5" r="2" />
            </svg>
            {t.settings}
          </button>
          <VersionButton u={updater} t={t} />
        </div>
      </aside>

      <main className="detail-pane">
        {errorMsg && (
          <div className="banner banner-danger" role="alert">
            <span>{errorMsg}</span>
            <button className="btn btn-sm" type="button" onClick={() => setErrorMsg(null)}>
              {t.dismiss}
            </button>
          </div>
        )}

        {showSettings ? (
          <>
            <h1>{t.settings}</h1>
            <section className="settings-group">
              <h2>{t.general}</h2>
              <div className="card-surface setting-row">
                <svg className="icon" viewBox="0 0 16 16" aria-hidden="true">
                  <path d="M8 1.75v6M4.75 3.6a5.75 5.75 0 1 0 6.5 0" />
                </svg>
                <span>{t.launchAtLogin}</span>
                <button
                  type="button"
                  role="switch"
                  className="switch"
                  aria-checked={launchAtLogin}
                  aria-label={t.launchAtLogin}
                  onClick={() => void toggleLaunchAtLogin()}
                />
              </div>
            </section>
            <section className="settings-group">
              <h2>{t.appearanceAndLanguage}</h2>
              <label className="card-surface setting-row">
                <svg className="icon" viewBox="0 0 16 16" aria-hidden="true">
                  <circle cx="8" cy="8" r="5.75" />
                  <path d="M8 2.25a5.75 5.75 0 0 1 0 11.5z" fill="currentColor" />
                </svg>
                <span>{t.appearance}</span>
                <select
                  value={prefs.theme}
                  onChange={(e) =>
                    void setPrefs(prefs.language, e.target.value as ThemePref).catch((err) =>
                      setErrorMsg(String(err))
                    )
                  }
                >
                  {themeOptions.map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <label className="card-surface setting-row">
                <svg className="icon" viewBox="0 0 16 16" aria-hidden="true">
                  <circle cx="8" cy="8" r="6.25" />
                  <path d="M1.75 8h12.5M8 1.75c-3.5 3.6-3.5 8.9 0 12.5M8 1.75c3.5 3.6 3.5 8.9 0 12.5" />
                </svg>
                <span>{t.language}</span>
                <select
                  value={prefs.language}
                  onChange={(e) =>
                    void setPrefs(e.target.value as LanguagePref, prefs.theme).catch((err) =>
                      setErrorMsg(String(err))
                    )
                  }
                >
                  {languageOptions.map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
            </section>
          </>
        ) : !selectedHost || !selectedTel ? (
          <div className="empty-state">
            <h1>{t.emptyTitle}</h1>
            <p className="text-secondary empty-body">{t.emptyBody}</p>
            <button className="btn btn-primary" type="button" onClick={() => openHostModal({ mode: "add" })}>
              {t.addWindowsHost}
            </button>
          </div>
        ) : (
          <>
            <header className="header-bar">
              <div>
                <div className="header-title-row">
                  <h1>{selectedHost.name}</h1>
                  <span className="badge" data-status={selectedTel.state.state}>
                    <span className="badge-dot" />
                    {statusLabel(selectedTel.state, t)}
                  </span>
                </div>
                <div className="mono text-secondary header-sub">
                  {selectedHost.username}@{selectedHost.host}:{selectedHost.port} · TLS:{" "}
                  {t.tls[selectedHost.tls_policy]}
                </div>
              </div>

              <div className="actions-row">
                <button
                  className="btn"
                  type="button"
                  onClick={() => openHostModal({ mode: "edit", host: selectedHost })}
                >
                  {t.edit}
                </button>
                {selectedTel.state.state === "connected" && (
                  <button
                    className="btn"
                    type="button"
                    disabled={!canLogoff}
                    title={logoffStatus === "unsupported" ? t.logoffUnsupported : undefined}
                    onClick={() => setConfirm({ kind: "logoff", host: selectedHost })}
                  >
                    {logoffStatus === "pending" ? t.logoffPending : t.logoff}
                  </button>
                )}
                {isRunning ? (
                  <button
                    className="btn"
                    type="button"
                    onClick={() =>
                      void invoke("disconnect_host", { hostId: selectedHost.id })
                    }
                  >
                    {t.disconnect}
                  </button>
                ) : (
                  <button
                    className="btn btn-primary"
                    type="button"
                    onClick={() =>
                      void invoke("connect_host", { hostId: selectedHost.id }).catch((e) =>
                        setErrorMsg(String(e))
                      )
                    }
                  >
                    {t.connect}
                  </button>
                )}
              </div>
            </header>

            {selectedTel.state.state === "connected" &&
              (selectedTel.logoff.status === "failed" || selectedTel.logoff.status === "timed_out") && (
                <div className="banner banner-danger" role="alert">
                  <div>
                    <strong>{t.logoffFailedTitle}</strong>
                    <div className="text-secondary banner-sub">
                      {selectedTel.logoff.status === "failed" ? selectedTel.logoff.reason : t.logoffTimedOut}
                    </div>
                  </div>
                </div>
              )}

            {selectedTel.state.state === "yielded" && (
              <div className="banner banner-warning">
                <div>
                  <strong>{t.yieldedTitle}</strong>
                  <div className="text-secondary banner-sub">{selectedTel.state.reason}</div>
                </div>
                <button
                  className="btn btn-warning btn-sm"
                  type="button"
                  onClick={() =>
                    void invoke("connect_host", { hostId: selectedHost.id }).catch((e) =>
                      setErrorMsg(String(e))
                    )
                  }
                >
                  {t.reconnectNow}
                </button>
              </div>
            )}

            {selectedTel.state.state === "cert_untrusted" && (
              <div className="banner banner-danger">
                <div>
                  <strong>{t.untrustedCert}</strong>
                  <div className="mono text-secondary banner-sub">
                    SHA-256: {selectedTel.state.sha256}
                  </div>
                </div>
                <button
                  className="btn btn-primary btn-sm"
                  type="button"
                  onClick={async () => {
                    if (selectedTel.state.state !== "cert_untrusted") return;
                    try {
                      await invoke("trust_certificate", {
                        hostId: selectedHost.id,
                        sha256: selectedTel.state.sha256,
                      });
                      await invoke("connect_host", { hostId: selectedHost.id });
                    } catch (e) {
                      setErrorMsg(String(e));
                    }
                  }}
                >
                  {t.trustAndPin}
                </button>
              </div>
            )}

            <section className="metrics-grid">
              <div className="metric-card">
                <span className="metric-label">{t.activeStreams}</span>
                <span className="metric-value mono">{selectedTel.active_streams}</span>
              </div>
              <div className="metric-card">
                <span className="metric-label">{t.uplink}</span>
                <span className="metric-value mono">
                  {formatBytes(selectedTel.total_bytes_tx)}
                </span>
              </div>
              <div className="metric-card">
                <span className="metric-label">{t.downlink}</span>
                <span className="metric-value mono">
                  {formatBytes(selectedTel.total_bytes_rx)}
                </span>
              </div>
              <div className="metric-card">
                <span className="metric-label">{t.agentGen}</span>
                <span className="metric-value mono">
                  {selectedTel.remote_generation
                    ? selectedTel.remote_generation.toString(16).slice(0, 8)
                    : "—"}
                </span>
              </div>
            </section>

            <section className="rules-section">
              <div className="section-header">
                <h2>{t.forwardingRules}</h2>
                <button className="btn btn-sm" type="button" onClick={() => openRuleModal({ mode: "add" })}>
                  {t.addRuleButton}
                </button>
              </div>

              <div className={selectedHost.rules.length > 3 ? "card-surface rules-scroll" : "card-surface"}>
                {selectedHost.rules.length === 0 ? (
                  <div className="text-secondary rules-empty">{t.noRules}</div>
                ) : (
                  selectedHost.rules.map((rule) => {
                    const rt = selectedTel.rules[rule.id];
                    return (
                      <div key={rule.id} className="rule-row">
                        <div className="rule-left">
                          <button
                            type="button"
                            role="switch"
                            className="switch"
                            aria-checked={rule.enabled}
                            aria-label={rule.name}
                            title={rule.name}
                            onClick={() => void toggleRule(rule)}
                          />
                          <div>
                            <div className="rule-title">
                              <strong>{rule.name}</strong>
                              <span className="kind-pill mono">{rule.kind.toUpperCase()}</span>
                            </div>
                            <div className="mono text-secondary rule-addr">
                              {rule.kind === "socks5"
                                ? `${rule.bind_addr}:${rule.bind_port} → ${t.dynamicSocks}`
                                : `${rule.bind_addr}:${rule.bind_port} → ${rule.target_host}:${rule.target_port}`}
                            </div>
                          </div>
                        </div>

                        <div className="rule-right">
                          {rt && (
                            <div className="rule-stats mono">
                              <div className={rt.listening ? "rule-listening" : "text-tertiary"}>
                                {rt.listening ? t.listening(rt.active_connections) : t.stopped}
                              </div>
                              <div className="text-tertiary">
                                ↑ {formatBytes(rt.bytes_tx)} · ↓ {formatBytes(rt.bytes_rx)}
                              </div>
                            </div>
                          )}
                          <button
                            className="btn btn-sm"
                            type="button"
                            onClick={() => openRuleModal({ mode: "edit", rule })}
                          >
                            {t.edit}
                          </button>
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </section>

            <details className="log-panel">
              <summary>
                <h2>{t.diagnosticLogs}</h2>
                <span className="log-latest mono">
                  {latestLog ? (
                    <>
                      <span className="text-tertiary">{formatTime(latestLog.timestamp_ms)}</span>
                      <span className={`log-level level-${latestLog.level}`}>{LEVEL_TAG[latestLog.level]}</span>
                      <span className="log-latest-msg">{latestLog.message}</span>
                    </>
                  ) : (
                    <span className="text-tertiary">{t.noLogEntries}</span>
                  )}
                </span>
              </summary>
              <div className="log-body">
                <div className="actions-row">
                  <input
                    className="input"
                    aria-label={t.filterLogs}
                    placeholder={t.filterLogs}
                    value={logFilter}
                    onChange={(e) => setLogFilter(e.target.value)}
                  />
                  <button
                    className="btn btn-sm"
                    type="button"
                    onClick={async () => {
                      try {
                        const text = await invoke<string>("export_logs", { hostId: selectedHost.id });
                        await navigator.clipboard.writeText(text);
                      } catch (e) {
                        setErrorMsg(String(e));
                      }
                    }}
                  >
                    {t.copyRedacted}
                  </button>
                </div>
                <div className="log-drawer mono">
                  {filteredLogs.map((entry, i) => (
                    <div key={`${entry.timestamp_ms}-${i}`} className="log-line">
                      <span className="log-time text-tertiary">{formatTime(entry.timestamp_ms)}</span>
                      <span className={`log-level level-${entry.level}`}>{LEVEL_TAG[entry.level]}</span>
                      <span className="log-msg">{entry.message}</span>
                    </div>
                  ))}
                </div>
              </div>
            </details>
          </>
        )}
      </main>

      {hostModal && (
        <div className="modal-backdrop">
          <form
            className="modal-card"
            role="dialog"
            aria-modal="true"
            aria-labelledby="host-modal-title"
            onSubmit={handleSaveHost}
          >
            <h2 id="host-modal-title">{hostModal.mode === "edit" ? t.editHostTitle : t.addHostTitle}</h2>
            <div className="field-list">
            <div className="field">
              <label htmlFor="hf-name">{t.displayName}</label>
              <input
                id="hf-name"
                className="input"
                autoFocus
                value={hostForm.name}
                onChange={(e) => setHostForm({ ...hostForm, name: e.target.value })}
              />
            </div>
            <div className="field">
              <label htmlFor="hf-host">{t.hostOrIp}</label>
              <input
                id="hf-host"
                className="input"
                required
                value={hostForm.host}
                onChange={(e) => setHostForm({ ...hostForm, host: e.target.value })}
              />
            </div>
            <div className="field">
              <label htmlFor="hf-port">{t.rdpPort}</label>
              <input
                id="hf-port"
                className="input"
                value={hostForm.port}
                onChange={(e) => setHostForm({ ...hostForm, port: e.target.value })}
              />
            </div>
            <div className="field">
              <label htmlFor="hf-user">{t.username}</label>
              <input
                id="hf-user"
                className="input"
                required
                value={hostForm.username}
                onChange={(e) => setHostForm({ ...hostForm, username: e.target.value })}
              />
            </div>
            <div className="field">
              <label htmlFor="hf-pass">{t.passwordEncrypted}</label>
              <input
                id="hf-pass"
                className="input"
                type="password"
                placeholder={hostModal.mode === "edit" ? t.passwordKeep : undefined}
                value={hostForm.password}
                onChange={(e) => setHostForm({ ...hostForm, password: e.target.value })}
              />
            </div>
            </div>
            {hostModal.mode === "edit" && (
              <div className="danger-zone">
                <button
                  className="btn btn-danger-text"
                  type="button"
                  onClick={() => setConfirm({ kind: "host", host: hostModal.host })}
                >
                  {t.deleteHost}
                </button>
                <p className="text-secondary">{t.deleteHostNote}</p>
              </div>
            )}
            <div className="actions-row modal-actions">
              <button className="btn" type="button" onClick={() => setHostModal(null)}>
                {t.cancel}
              </button>
              <button className="btn btn-primary" type="submit">
                {t.save}
              </button>
            </div>
          </form>
        </div>
      )}

      {ruleModal && (
        <div className="modal-backdrop">
          <form
            className="modal-card"
            role="dialog"
            aria-modal="true"
            aria-labelledby="rule-modal-title"
            onSubmit={handleSaveRule}
          >
            <h2 id="rule-modal-title">{ruleModal.mode === "edit" ? t.editRuleTitle : t.addRuleTitle}</h2>
            <div className="field-list">
            <div className="field">
              <label htmlFor="rf-name">{t.ruleName}</label>
              <input
                id="rf-name"
                className="input"
                autoFocus
                value={ruleForm.name}
                onChange={(e) => setRuleForm({ ...ruleForm, name: e.target.value })}
              />
            </div>
            <div className="field">
              <label htmlFor="rf-kind">{t.kind}</label>
              <select
                id="rf-kind"
                className="input"
                value={ruleForm.kind}
                onChange={(e) =>
                  setRuleForm({ ...ruleForm, kind: e.target.value as RuleKind })
                }
              >
                <option value="tcp">{t.kindTcp}</option>
                <option value="socks5">{t.kindSocks}</option>
              </select>
            </div>
            <div className="field">
              <label htmlFor="rf-addr">{t.localBindAddress}</label>
              <input
                id="rf-addr"
                className="input"
                value={ruleForm.bind_addr}
                onChange={(e) => setRuleForm({ ...ruleForm, bind_addr: e.target.value })}
              />
            </div>
            <div className="field">
              <label htmlFor="rf-port">{t.localBindPort}</label>
              <input
                id="rf-port"
                className="input"
                value={ruleForm.bind_port}
                onChange={(e) => setRuleForm({ ...ruleForm, bind_port: e.target.value })}
              />
            </div>
            {ruleForm.kind === "tcp" && (
              <>
                <div className="field">
                  <label htmlFor="rf-thost">{t.remoteTargetHost}</label>
                  <input
                    id="rf-thost"
                    className="input"
                    value={ruleForm.target_host}
                    onChange={(e) =>
                      setRuleForm({ ...ruleForm, target_host: e.target.value })
                    }
                  />
                </div>
                <div className="field">
                  <label htmlFor="rf-tport">{t.remoteTargetPort}</label>
                  <input
                    id="rf-tport"
                    className="input"
                    value={ruleForm.target_port}
                    onChange={(e) =>
                      setRuleForm({ ...ruleForm, target_port: e.target.value })
                    }
                  />
                </div>
              </>
            )}
            </div>
            {ruleModal.mode === "edit" && (
              <div className="danger-zone">
                <button
                  className="btn btn-danger-text"
                  type="button"
                  onClick={() => setConfirm({ kind: "rule", rule: ruleModal.rule })}
                >
                  {t.deleteRule}
                </button>
                <p className="text-secondary">{t.deleteRuleNote}</p>
              </div>
            )}
            <div className="actions-row modal-actions">
              <button className="btn" type="button" onClick={() => setRuleModal(null)}>
                {t.cancel}
              </button>
              <button className="btn btn-primary" type="submit">
                {ruleModal.mode === "edit" ? t.save : t.addRule}
              </button>
            </div>
          </form>
        </div>
      )}

      {confirm && (
        <ConfirmDialog
          {...confirmText(confirm, t)}
          cancelLabel={t.cancel}
          onCancel={() => setConfirm(null)}
          onConfirm={() => void handleConfirm()}
        />
      )}

      <UpdateDialog
        u={updater}
        t={t}
        connectedHosts={Object.values(telemetryMap).filter((tel) => tel.state.state === "connected").length}
      />
    </div>
  );
}

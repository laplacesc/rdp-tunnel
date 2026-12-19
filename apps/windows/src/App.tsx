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
  TlsPolicy,
} from "./types";
import { useI18n, type LanguagePref, type Messages, type ThemePref } from "./i18n";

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

function badgeForState(s: HostState, t: Messages): { cls: string; label: string } {
  switch (s.state) {
    case "idle":
      return { cls: "badge badge-idle", label: t.status.idle };
    case "connecting":
      return { cls: "badge badge-connecting", label: t.status.connecting };
    case "connected":
      return { cls: "badge badge-connected", label: t.status.connected };
    case "reconnecting":
      return {
        cls: "badge badge-connecting",
        label: t.status.retry(s.attempt, s.next_retry_secs),
      };
    case "yielded":
      return {
        cls: "badge badge-yielded",
        label: s.auto_reclaim_secs ? t.status.yieldedFor(s.auto_reclaim_secs) : t.status.yielded,
      };
    case "auth_failed":
      return { cls: "badge badge-error", label: t.status.authFailed };
    case "cert_untrusted":
      return { cls: "badge badge-error", label: t.status.trustCert };
    case "error":
      return { cls: "badge badge-error", label: t.status.error };
  }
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
    rules: {},
  };
}

export function App() {
  const { t, prefs, setPrefs } = useI18n();
  const themeOptions = [
    ["system", t.followSystem, <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.75" /><path d="M8 2.25a5.75 5.75 0 0 1 0 11.5z" fill="currentColor" /></svg>],
    ["light", t.light, <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2.75" /><path d="M8 1.5v1.5M8 13v1.5M1.5 8H3M13 8h1.5M3.4 3.4l1.06 1.06M11.54 11.54l1.06 1.06M3.4 12.6l1.06-1.06M11.54 4.46l1.06-1.06" /></svg>],
    ["dark", t.dark, <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M13.25 9.6A5.5 5.5 0 0 1 6.4 2.75a5.5 5.5 0 1 0 6.85 6.85z" /></svg>],
  ] as const satisfies readonly (readonly [ThemePref, string, React.JSX.Element])[];
  const languageOptions = [
    ["system", t.followSystem],
    ["zh-Hans", "简体中文"],
    ["en", "English"],
  ] as const satisfies readonly (readonly [LanguagePref, string])[];
  const languageName =
    languageOptions.find(([value]) => value === prefs.language)?.[1] ?? t.followSystem;
  const [hosts, setHosts] = useState<HostProfile[]>([]);
  const [selectedHostId, setSelectedHostId] = useState<string | null>(null);
  const [telemetryMap, setTelemetryMap] = useState<Record<string, HostTelemetry>>({});
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [logFilter, setLogFilter] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [showHostModal, setShowHostModal] = useState(false);
  const [showRuleModal, setShowRuleModal] = useState(false);

  const [hostForm, setHostForm] = useState({
    name: "",
    host: "",
    port: "3389",
    username: "",
    domain: "",
    password: "",
    tls_policy: "tofu" as TlsPolicy,
  });

  const [ruleForm, setRuleForm] = useState({
    name: "",
    kind: "tcp" as RuleKind,
    bind_addr: "127.0.0.1",
    bind_port: "2222",
    target_host: "10.0.0.10",
    target_port: "22",
    allow_non_loopback: false,
  });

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
    const profile: HostProfile = {
      id: crypto.randomUUID(),
      name: hostForm.name.trim() || hostForm.host.trim(),
      host: hostForm.host.trim(),
      port: Number(hostForm.port) || 3389,
      username: hostForm.username.trim(),
      domain: hostForm.domain.trim() || null,
      tls_policy: hostForm.tls_policy,
      pinned_cert_sha256: null,
      yield_policy: { mode: "wait_manual" },
      auto_connect: false,
      rules: [],
    };
    try {
      await invoke("upsert_host", {
        profile,
        password: hostForm.password || null,
      });
      setShowHostModal(false);
      setHostForm({
        name: "",
        host: "",
        port: "3389",
        username: "",
        domain: "",
        password: "",
        tls_policy: "tofu",
      });
      setSelectedHostId(profile.id);
      await refresh();
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleAddRule = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedHost) return;
    const rule: ForwardRule = {
      id: crypto.randomUUID(),
      name:
        ruleForm.name.trim() ||
        (ruleForm.kind === "socks5" ? "SOCKS5" : `TCP ${ruleForm.bind_port}`),
      kind: ruleForm.kind,
      bind_addr: ruleForm.bind_addr.trim(),
      bind_port: Number(ruleForm.bind_port) || 2222,
      target_host: ruleForm.kind === "tcp" ? ruleForm.target_host.trim() : "",
      target_port: ruleForm.kind === "tcp" ? Number(ruleForm.target_port) || 22 : 0,
      enabled: true,
      allow_non_loopback: ruleForm.allow_non_loopback,
    };
    try {
      await invoke("set_host_rules", {
        hostId: selectedHost.id,
        rules: [...selectedHost.rules, rule],
      });
      setShowRuleModal(false);
      await refresh();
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

  const removeRule = async (ruleId: string) => {
    if (!selectedHost) return;
    const updated = selectedHost.rules.filter((r) => r.id !== ruleId);
    try {
      await invoke("set_host_rules", { hostId: selectedHost.id, rules: updated });
      await refresh();
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const filteredLogs = useMemo(() => {
    const q = logFilter.toLowerCase();
    return logs
      .filter((entry) => {
        const hostOk = !selectedHost || !entry.host_id || entry.host_id === selectedHost.id;
        const textOk = !q || entry.message.toLowerCase().includes(q);
        return hostOk && textOk;
      })
      .slice(-120);
  }, [logs, logFilter, selectedHost]);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="sidebar-header">
          <span className="serif-title" style={{ fontSize: 15 }}>
            {t.hosts}
          </span>
          <button
            className="btn btn-sm"
            type="button"
            onClick={() => setShowHostModal(true)}
          >
            {t.add}
          </button>
        </div>

        <div className="sidebar-list">
          {hosts.map((host) => {
            const tel = telemetryMap[host.id] ?? emptyTelemetry(host.id);
            const b = badgeForState(tel.state, t);
            return (
              <button
                key={host.id}
                type="button"
                className={`host-item ${selectedHost?.id === host.id ? "selected" : ""}`}
                onClick={() => setSelectedHostId(host.id)}
              >
                <div className="host-item-meta">
                  <span className="host-name">{host.name}</span>
                  <span className="mono text-secondary" style={{ fontSize: 11.5 }}>
                    {host.host}:{host.port}
                  </span>
                </div>
                <span className={b.cls}>
                  <span className="badge-dot" />
                  {b.label}
                </span>
              </button>
            );
          })}
        </div>

        <div className="sidebar-footer">
          <div className="pref-row">
            <div className="segmented" role="group" aria-label={t.appearance}>
              {themeOptions.map(([value, label, icon]) => (
                <button
                  key={value}
                  type="button"
                  aria-pressed={prefs.theme === value}
                  aria-label={`${t.appearance}: ${label}`}
                  title={`${t.appearance}: ${label}`}
                  className={prefs.theme === value ? "segment selected" : "segment"}
                  onClick={() =>
                    void setPrefs(prefs.language, value).catch((err) => setErrorMsg(String(err)))
                  }
                >
                  {icon}
                </button>
              ))}
            </div>
            {/* Native <select> stretched invisibly over the globe label: keeps the OS dropdown and keyboard access. */}
            <label className="lang-menu" title={`${t.language}: ${languageName}`}>
              <svg viewBox="0 0 16 16" aria-hidden="true">
                <circle cx="8" cy="8" r="6.25" />
                <path d="M1.75 8h12.5M8 1.75c-3.5 3.6-3.5 8.9 0 12.5M8 1.75c3.5 3.6 3.5 8.9 0 12.5" />
              </svg>
              <span aria-hidden="true">{languageName}</span>
              <select
                aria-label={t.language}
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
          </div>
          <div className="mono">rdptun v1 · IronRDP</div>
        </div>
      </aside>

      <main className="detail-pane">
        {errorMsg && (
          <div className="banner banner-red">
            <span>{errorMsg}</span>
            <button
              className="btn btn-sm"
              type="button"
              onClick={() => setErrorMsg(null)}
            >
              {t.dismiss}
            </button>
          </div>
        )}

        {!selectedHost || !selectedTel ? (
          <div className="empty-state">
            <h1 className="serif-title" style={{ fontSize: 22 }}>
              {t.emptyTitle}
            </h1>
            <p className="text-secondary" style={{ maxWidth: 420 }}>
              {t.emptyBody}
            </p>
            <button
              className="btn btn-primary"
              type="button"
              onClick={() => setShowHostModal(true)}
            >
              {t.addWindowsHost}
            </button>
          </div>
        ) : (
          <>
            <header className="header-bar">
              <div>
                <div className="header-title-row">
                  <h1>{selectedHost.name}</h1>
                  <span className={badgeForState(selectedTel.state, t).cls}>
                    <span className="badge-dot" />
                    {badgeForState(selectedTel.state, t).label}
                  </span>
                </div>
                <div className="mono text-secondary" style={{ marginTop: 4, fontSize: 12 }}>
                  {selectedHost.username}@{selectedHost.host}:{selectedHost.port} · TLS:{" "}
                  {selectedHost.tls_policy.toUpperCase()}
                </div>
              </div>

              <div className="actions-row">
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

            {selectedTel.state.state === "yielded" && (
              <div className="banner banner-orange">
                <div>
                  <strong style={{ color: "var(--status-orange)" }}>
                    {t.yieldedTitle}
                  </strong>
                  <div className="text-secondary" style={{ marginTop: 2, fontSize: 12 }}>
                    {selectedTel.state.reason}
                  </div>
                </div>
                <button
                  className="btn btn-orange btn-sm"
                  type="button"
                  onClick={() =>
                    void invoke("connect_host", { hostId: selectedHost.id })
                  }
                >
                  {t.reconnectNow}
                </button>
              </div>
            )}

            {selectedTel.state.state === "cert_untrusted" && (
              <div className="banner banner-red">
                <div>
                  <strong>{t.untrustedCert}</strong>
                  <div className="mono text-secondary" style={{ fontSize: 11.5, marginTop: 2 }}>
                    SHA-256: {selectedTel.state.sha256}
                  </div>
                </div>
                <button
                  className="btn btn-primary btn-sm"
                  type="button"
                  onClick={async () => {
                    if (selectedTel.state.state !== "cert_untrusted") return;
                    await invoke("trust_certificate", {
                      hostId: selectedHost.id,
                      sha256: selectedTel.state.sha256,
                    });
                    await invoke("connect_host", { hostId: selectedHost.id });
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

            <section>
              <div className="section-header">
                <h2>{t.forwardingRules}</h2>
                <button
                  className="btn btn-sm"
                  type="button"
                  onClick={() => setShowRuleModal(true)}
                >
                  {t.addRuleButton}
                </button>
              </div>

              <div className="card-surface">
                {selectedHost.rules.length === 0 ? (
                  <div className="text-secondary" style={{ padding: 18, textAlign: "center" }}>
                    {t.noRules}
                  </div>
                ) : (
                  selectedHost.rules.map((rule) => {
                    const rt = selectedTel.rules[rule.id];
                    return (
                      <div key={rule.id} className="rule-row">
                        <div className="rule-left">
                          <input
                            type="checkbox"
                            checked={rule.enabled}
                            onChange={() => void toggleRule(rule)}
                          />
                          <div>
                            <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                              <strong>{rule.name}</strong>
                              <span className="kind-pill mono">
                                {rule.kind.toUpperCase()}
                              </span>
                            </div>
                            <div className="mono text-secondary" style={{ fontSize: 11.5 }}>
                              {rule.kind === "socks5"
                                ? `${rule.bind_addr}:${rule.bind_port} → ${t.dynamicSocks}`
                                : `${rule.bind_addr}:${rule.bind_port} → ${rule.target_host}:${rule.target_port}`}
                            </div>
                          </div>
                        </div>

                        <div style={{ display: "flex", alignItems: "center", gap: 14 }}>
                          {rt && (
                            <div style={{ textAlign: "right" }} className="mono">
                              <div
                                style={{
                                  fontSize: 11.5,
                                  color: rt.listening
                                    ? "var(--status-green)"
                                    : "var(--text-tertiary)",
                                }}
                              >
                                {rt.listening
                                  ? t.listening(rt.active_connections)
                                  : t.stopped}
                              </div>
                              <div className="text-tertiary" style={{ fontSize: 11 }}>
                                ↑ {formatBytes(rt.bytes_tx)} · ↓ {formatBytes(rt.bytes_rx)}
                              </div>
                            </div>
                          )}
                          <button
                            className="btn btn-sm"
                            type="button"
                            onClick={() => void removeRule(rule.id)}
                          >
                            {t.remove}
                          </button>
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </section>

            <section>
              <div className="section-header">
                <h2>{t.diagnosticLogs}</h2>
                <div className="actions-row">
                  <input
                    className="input"
                    placeholder={t.filterLogs}
                    value={logFilter}
                    onChange={(e) => setLogFilter(e.target.value)}
                  />
                  <button
                    className="btn btn-sm"
                    type="button"
                    onClick={async () => {
                      const text = await invoke<string>("export_logs", {
                        hostId: selectedHost.id,
                      });
                      await navigator.clipboard.writeText(text);
                    }}
                  >
                    {t.copyRedacted}
                  </button>
                </div>
              </div>

              <div className="log-drawer mono">
                {filteredLogs.map((entry, i) => (
                  <div key={`${entry.timestamp_ms}-${i}`} className="log-line">
                    <span className="log-time text-tertiary">{formatTime(entry.timestamp_ms)}</span>
                    <span
                      className="log-level"
                      style={{
                        color:
                          entry.level === "error"
                            ? "var(--status-red)"
                            : entry.level === "warn"
                            ? "var(--status-orange)"
                            : "var(--accent-blue)",
                      }}
                    >
                      {LEVEL_TAG[entry.level]}
                    </span>
                    <span className="log-msg">{entry.message}</span>
                  </div>
                ))}
              </div>
            </section>
          </>
        )}
      </main>

      {showHostModal && (
        <div className="modal-backdrop">
          <form className="modal-card" onSubmit={handleSaveHost}>
            <h2 className="serif-title" style={{ fontSize: 16 }}>
              {t.addHostTitle}
            </h2>
            <div className="field">
              <label>{t.displayName}</label>
              <input
                className="input"
                value={hostForm.name}
                onChange={(e) => setHostForm({ ...hostForm, name: e.target.value })}
              />
            </div>
            <div className="field">
              <label>{t.hostOrIp}</label>
              <input
                className="input"
                required
                value={hostForm.host}
                onChange={(e) => setHostForm({ ...hostForm, host: e.target.value })}
              />
            </div>
            <div className="field">
              <label>{t.rdpPort}</label>
              <input
                className="input"
                value={hostForm.port}
                onChange={(e) => setHostForm({ ...hostForm, port: e.target.value })}
              />
            </div>
            <div className="field">
              <label>{t.username}</label>
              <input
                className="input"
                required
                value={hostForm.username}
                onChange={(e) => setHostForm({ ...hostForm, username: e.target.value })}
              />
            </div>
            <div className="field">
              <label>{t.passwordEncrypted}</label>
              <input
                className="input"
                type="password"
                value={hostForm.password}
                onChange={(e) => setHostForm({ ...hostForm, password: e.target.value })}
              />
            </div>
            <div className="actions-row" style={{ justifyContent: "flex-end" }}>
              <button
                className="btn"
                type="button"
                onClick={() => setShowHostModal(false)}
              >
                {t.cancel}
              </button>
              <button className="btn btn-primary" type="submit">
                {t.saveHost}
              </button>
            </div>
          </form>
        </div>
      )}

      {showRuleModal && (
        <div className="modal-backdrop">
          <form className="modal-card" onSubmit={handleAddRule}>
            <h2 className="serif-title" style={{ fontSize: 16 }}>
              {t.addRuleTitle}
            </h2>
            <div className="field">
              <label>{t.ruleName}</label>
              <input
                className="input"
                value={ruleForm.name}
                onChange={(e) => setRuleForm({ ...ruleForm, name: e.target.value })}
              />
            </div>
            <div className="field">
              <label>{t.kind}</label>
              <select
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
              <label>{t.localBindAddress}</label>
              <input
                className="input"
                value={ruleForm.bind_addr}
                onChange={(e) => setRuleForm({ ...ruleForm, bind_addr: e.target.value })}
              />
            </div>
            <div className="field">
              <label>{t.localBindPort}</label>
              <input
                className="input"
                value={ruleForm.bind_port}
                onChange={(e) => setRuleForm({ ...ruleForm, bind_port: e.target.value })}
              />
            </div>
            {ruleForm.kind === "tcp" && (
              <>
                <div className="field">
                  <label>{t.remoteTargetHost}</label>
                  <input
                    className="input"
                    value={ruleForm.target_host}
                    onChange={(e) =>
                      setRuleForm({ ...ruleForm, target_host: e.target.value })
                    }
                  />
                </div>
                <div className="field">
                  <label>{t.remoteTargetPort}</label>
                  <input
                    className="input"
                    value={ruleForm.target_port}
                    onChange={(e) =>
                      setRuleForm({ ...ruleForm, target_port: e.target.value })
                    }
                  />
                </div>
              </>
            )}
            <div className="actions-row" style={{ justifyContent: "flex-end" }}>
              <button
                className="btn"
                type="button"
                onClick={() => setShowRuleModal(false)}
              >
                {t.cancel}
              </button>
              <button className="btn btn-primary" type="submit">
                {t.addRule}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}

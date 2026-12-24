import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Messages } from "./i18n";

/** Mirrors client_core::update::ReleaseInfo. */
export interface ReleaseInfo {
  version: string;
  published_at: string;
  notes: string;
  html_url: string;
  asset_name: string;
  asset_url: string;
  asset_size: number;
  sums_url: string;
}

/** Mirrors client_core::update::UpdateError (serde tag "kind", content "detail"). */
type UpdateError =
  | { kind: "network"; detail: string }
  | { kind: "rate_limited" | "checksum" | "cancelled" | "not_writable" }
  | { kind: "asset_missing"; detail: string }
  | { kind: "io"; detail: string };

function errorText(e: unknown, t: Messages): string {
  const err = e as UpdateError;
  switch (err?.kind) {
    case "network":
      return t.update.network;
    case "rate_limited":
      return t.update.rateLimited;
    case "asset_missing":
      return t.update.assetMissing;
    case "checksum":
      return t.update.checksum;
    case "not_writable":
      return t.update.notWritable;
    case "io":
      return err.detail;
    default:
      return String(e);
  }
}

/** Tooltip for network failures: what to check, then the raw error for diagnosis. */
function errorDetail(e: unknown, t: Messages): string | undefined {
  const err = e as UpdateError;
  return err?.kind === "network" ? `${t.update.networkHint}\n${err.detail}` : undefined;
}

type ButtonState = "idle" | "checking" | "upToDate" | { failed: string; detail?: string };

type DialogState =
  | { phase: "prompt"; error?: string; detail?: string; manualLink?: boolean }
  | { phase: "downloading"; downloaded: number; total: number }
  | { phase: "installing" };

export interface Updater {
  version: string;
  available: ReleaseInfo | null;
  button: ButtonState;
  dialog: DialogState | null;
  check: () => Promise<void>;
  download: () => Promise<void>;
  cancel: () => void;
  close: () => void;
}

export function useUpdater(t: Messages): Updater {
  const [version, setVersion] = useState("");
  const [available, setAvailable] = useState<ReleaseInfo | null>(null);
  const [button, setButton] = useState<ButtonState>("idle");
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const resetTimer = useRef<number>();

  useEffect(() => {
    void invoke<string>("app_version").then(setVersion);
    const unlisten = listen<ReleaseInfo>("rdptun://update-available", (ev) => setAvailable(ev.payload));
    return () => {
      void unlisten.then((u) => u());
      window.clearTimeout(resetTimer.current);
    };
  }, []);

  const flash = (state: ButtonState, ms: number) => {
    setButton(state);
    window.clearTimeout(resetTimer.current);
    resetTimer.current = window.setTimeout(() => setButton("idle"), ms);
  };

  const check = async () => {
    if (button === "checking" || dialog) return;
    setButton("checking");
    try {
      const info = await invoke<ReleaseInfo | null>("check_for_update");
      setAvailable(info);
      if (info) {
        setButton("idle");
        setDialog({ phase: "prompt" });
      } else {
        flash("upToDate", 3000);
      }
    } catch (e) {
      flash({ failed: errorText(e, t), detail: errorDetail(e, t) }, 5000);
    }
  };

  const download = async () => {
    if (!available) return;
    setDialog({ phase: "downloading", downloaded: 0, total: available.asset_size });
    const unlisten = await listen<{ downloaded: number; total: number }>("rdptun://update-progress", (ev) =>
      setDialog({ phase: "downloading", ...ev.payload })
    );
    try {
      const path = await invoke<string>("download_update", { info: available });
      setDialog({ phase: "installing" });
      await invoke("install_update", { path });
    } catch (e) {
      const err = e as UpdateError;
      setDialog(
        err?.kind === "cancelled"
          ? { phase: "prompt" }
          : {
              phase: "prompt",
              error: errorText(e, t),
              detail: errorDetail(e, t),
              manualLink: err?.kind === "not_writable",
            }
      );
    } finally {
      unlisten();
    }
  };

  const cancel = () => void invoke("cancel_update_download");
  const close = () => setDialog((d) => (d?.phase === "prompt" ? null : d));

  return { version, available, button, dialog, check, download, cancel, close };
}

export function VersionButton(props: { u: Updater; t: Messages }) {
  const { u, t } = props;
  const { button, available } = u;
  let content: React.ReactNode;
  if (button === "checking") {
    content = (
      <>
        <span className="spinner" aria-hidden="true" />
        {t.update.checking}
      </>
    );
  } else if (button === "upToDate") {
    content = <span className="version-ok">✓ {t.update.upToDate}</span>;
  } else if (typeof button === "object") {
    content = <span className="version-failed">{t.update.checkFailed(button.failed)}</span>;
  } else if (available) {
    content = <span className="version-new">{t.update.newVersion(available.version)}</span>;
  } else {
    content = `v${u.version}`;
  }
  return (
    <button
      type="button"
      className="version-button mono"
      title={
        typeof button === "object"
          ? [t.update.checkFailed(button.failed), button.detail].filter(Boolean).join("\n")
          : t.update.check
      }
      aria-label={`${t.update.check} (v${u.version})${available ? ` · ${t.update.newVersion(available.version)}` : ""}`}
      aria-busy={button === "checking"}
      onClick={() => void u.check()}
    >
      {content}
      {available && button === "idle" && <span className="version-badge" aria-hidden="true" />}
    </button>
  );
}

function inlineMarkdown(text: string): ReactNode[] {
  // The single capture group puts every match at an odd index.
  return text.split(/(`[^`]+`|\*\*.+?\*\*|\[[^\]]+\]\(https:\/\/[^)\s]+\))/).map((part, i) => {
    if (i % 2 === 0) return part;
    if (part[0] === "`") return <code key={i}>{part.slice(1, -1)}</code>;
    if (part[0] === "*") return <strong key={i}>{inlineMarkdown(part.slice(2, -2))}</strong>;
    const split = part.indexOf("](");
    return (
      <a key={i} className="link" href={part.slice(split + 2, -1)} target="_blank" rel="noreferrer">
        {inlineMarkdown(part.slice(1, split))}
      </a>
    );
  });
}

/** shortcut: renders only what the Release template uses (headings, bullets, code, bold, links); use a library if notes need more. */
function ReleaseNotes({ notes }: { notes: string }) {
  const blocks: ReactNode[] = [];
  let items: ReactNode[] = [];
  const flush = () => {
    if (items.length > 0) blocks.push(<ul key={blocks.length}>{items}</ul>);
    items = [];
  };
  for (const line of notes.split("\n")) {
    const bullet = /^(\s*)[-*] +(.+)/.exec(line);
    if (bullet) {
      items.push(
        <li key={items.length} style={{ marginLeft: bullet[1].length * 8 }}>
          {inlineMarkdown(bullet[2])}
        </li>,
      );
      continue;
    }
    if (!line.trim()) continue;
    flush();
    const heading = /^#{1,6} +(.+)/.exec(line);
    blocks.push(
      heading ? (
        <h3 key={blocks.length}>{inlineMarkdown(heading[1])}</h3>
      ) : (
        <p key={blocks.length}>{inlineMarkdown(line)}</p>
      ),
    );
  }
  flush();
  return <div className="update-notes">{blocks}</div>;
}

export function UpdateDialog(props: {
  u: Updater;
  t: Messages;
  connectedHosts: number;
}) {
  const { u, t, connectedHosts } = props;
  const { dialog, available: info } = u;
  if (!dialog || !info) return null;
  const busy = dialog.phase !== "prompt";
  const pct =
    dialog.phase === "installing"
      ? 100
      : dialog.phase === "downloading" && dialog.total > 0
        ? (dialog.downloaded / dialog.total) * 100
        : 0;

  return (
    <div className="modal-backdrop modal-top">
      <div className="modal-card update-dialog" role="dialog" aria-modal="true" aria-labelledby="update-title">
        <div>
          <h2 id="update-title">{t.update.title(info.version)}</h2>
          <p className="text-secondary caption">{t.update.current(u.version, info.published_at.slice(0, 10))}</p>
        </div>
        {info.notes && <ReleaseNotes notes={info.notes} />}
        <a className="link caption" href={info.html_url} target="_blank" rel="noreferrer">
          {t.update.viewOnGitHub} ↗
        </a>
        {connectedHosts > 0 && <div className="update-caution caption">⚠ {t.update.disconnects(connectedHosts)}</div>}
        {dialog.phase === "prompt" && dialog.error && (
          <div className="update-error caption" role="alert" title={dialog.detail}>
            {dialog.error}
            {dialog.manualLink && (
              <>
                {" · "}
                <a className="link" href={info.html_url} target="_blank" rel="noreferrer">
                  {t.update.downloadManually}
                </a>
              </>
            )}
          </div>
        )}
        {busy && (
          <div className="update-progress">
            <div
              className="progress-track"
              role="progressbar"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(pct)}
            >
              <div className="progress-fill" style={{ width: `${pct}%` }} />
            </div>
            <span className="caption text-secondary">
              {dialog.phase === "downloading"
                ? t.update.downloading(
                    `${(dialog.downloaded / 1048576).toFixed(1)} MB`,
                    `${(dialog.total / 1048576).toFixed(1)} MB`
                  )
                : t.update.installing}
            </span>
          </div>
        )}
        <div className="actions-row modal-actions">
          {dialog.phase === "prompt" ? (
            <>
              <button className="btn" type="button" onClick={u.close}>
                {t.update.later}
              </button>
              <button className="btn btn-primary" type="button" autoFocus onClick={() => void u.download()}>
                {t.update.downloadAndUpdate}
              </button>
            </>
          ) : (
            <button className="btn" type="button" disabled={dialog.phase === "installing"} onClick={u.cancel}>
              {t.cancel}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

import { createContext, createElement, useContext, useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { TlsPolicy } from "./types";

export type Lang = "zh-Hans" | "en";
export type LanguagePref = "system" | Lang;
export type ThemePref = "system" | "light" | "dark";

export interface UiPrefs {
  language: LanguagePref;
  theme: ThemePref;
  resolvedLanguage: Lang;
}

export interface Messages {
  status: {
    idle: string;
    connecting: string;
    connected: string;
    retry: (attempt: number, secs: number) => string;
    yielded: string;
    yieldedFor: (secs: number) => string;
    authFailed: string;
    trustCert: string;
    error: string;
  };
  hosts: string;
  add: string;
  dismiss: string;
  emptyTitle: string;
  emptyBody: string;
  addWindowsHost: string;
  connect: string;
  disconnect: string;
  logoff: string;
  logoffPending: string;
  logoffUnsupported: string;
  logoffTitle: string;
  logoffMessage: (name: string) => string;
  logoffConfirm: string;
  logoffFailedTitle: string;
  logoffTimedOut: string;
  yieldedTitle: string;
  reconnectNow: string;
  untrustedCert: string;
  trustAndPin: string;
  activeStreams: string;
  uplink: string;
  downlink: string;
  agentGen: string;
  forwardingRules: string;
  addRuleButton: string;
  noRules: string;
  dynamicSocks: string;
  listening: (active: number) => string;
  stopped: string;
  edit: string;
  save: string;
  delete: string;
  deleteHost: string;
  deleteHostNote: string;
  deleteRule: string;
  deleteRuleNote: string;
  confirmHostTitle: string;
  confirmHostMessage: (name: string, host: string, port: number) => string;
  confirmRuleTitle: string;
  confirmRuleMessage: (name: string, addr: string, port: number) => string;
  editHostTitle: string;
  editRuleTitle: string;
  passwordKeep: string;
  noLogEntries: string;
  tls: Record<TlsPolicy, string>;
  diagnosticLogs: string;
  filterLogs: string;
  copyRedacted: string;
  addHostTitle: string;
  displayName: string;
  hostOrIp: string;
  rdpPort: string;
  username: string;
  passwordEncrypted: string;
  cancel: string;
  addRuleTitle: string;
  ruleName: string;
  kind: string;
  kindTcp: string;
  kindSocks: string;
  localBindAddress: string;
  localBindPort: string;
  remoteTargetHost: string;
  remoteTargetPort: string;
  addRule: string;
  settings: string;
  general: string;
  launchAtLogin: string;
  launchAtLoginFailed: (reason: string) => string;
  appearanceAndLanguage: string;
  language: string;
  appearance: string;
  followSystem: string;
  light: string;
  dark: string;
  update: {
    check: string;
    checking: string;
    upToDate: string;
    checkFailed: (reason: string) => string;
    newVersion: (v: string) => string;
    title: (v: string) => string;
    current: (cur: string, date: string) => string;
    viewOnGitHub: string;
    disconnects: (n: number) => string;
    later: string;
    downloadAndUpdate: string;
    downloading: (done: string, total: string) => string;
    installing: string;
    network: string;
    networkHint: string;
    rateLimited: string;
    assetMissing: string;
    checksum: string;
    notWritable: string;
    downloadManually: string;
  };
}

export const messages: Record<Lang, Messages> = {
  en: {
    status: {
      idle: "Idle",
      connecting: "Connecting",
      connected: "Connected",
      retry: (attempt, secs) => `Retry #${attempt} (${secs}s)`,
      yielded: "Yielded",
      yieldedFor: (secs) => `Yielded (${secs}s)`,
      authFailed: "Auth Failed",
      trustCert: "Trust Cert",
      error: "Error",
    },
    hosts: "Hosts",
    add: "Add Host",
    dismiss: "Dismiss",
    emptyTitle: "RDP Tunnel Desktop",
    emptyBody:
      "Add a Windows host running win-agent to start headless TCP and SOCKS5 forwarding over the rdptun virtual channel.",
    addWindowsHost: "Add Windows Host",
    connect: "Connect",
    disconnect: "Disconnect",
    logoff: "Sign Out",
    logoffPending: "Signing Out…",
    logoffUnsupported: "Update the Windows agent on this host to use sign-out.",
    logoffTitle: "Sign Out of Windows?",
    logoffMessage: (name) =>
      `This signs out the remote Windows session on "${name}". All programs in it are closed and unsaved work is lost. The tunnel then stays disconnected. After the next sign-in it works only if the agent is set to start with Windows.`,
    logoffConfirm: "Sign Out",
    logoffFailedTitle: "Sign-Out Failed",
    logoffTimedOut: "The remote session is still connected 30 seconds after the request. You can try again.",
    yieldedTitle: "Session Yielded to Interactive Desktop",
    reconnectNow: "Reconnect Now",
    untrustedCert: "Untrusted TLS Certificate",
    trustAndPin: "Trust & Pin SHA-256",
    activeStreams: "Active Streams",
    uplink: "Uplink (TX)",
    downlink: "Downlink (RX)",
    agentGen: "Agent Gen",
    forwardingRules: "Forwarding Rules",
    addRuleButton: "+ Add Rule",
    noRules: "No TCP or SOCKS5 forwarding rules yet.",
    dynamicSocks: "dynamic SOCKS5",
    listening: (active) => `Listening · ${active} active`,
    stopped: "Stopped",
    edit: "Edit",
    save: "Save",
    delete: "Delete",
    deleteHost: "Delete Host…",
    deleteHostNote: "Disconnects the tunnel and removes all of this host's forwarding rules.",
    deleteRule: "Delete Rule…",
    deleteRuleNote: "Stops listening on this port and removes the rule.",
    confirmHostTitle: "Delete Host?",
    confirmHostMessage: (name, host, port) =>
      `Delete "${name}" (${host}:${port}) and all its forwarding rules? Active connections for this host will be disconnected.`,
    confirmRuleTitle: "Delete Forwarding Rule?",
    confirmRuleMessage: (name, addr, port) => `Remove rule "${name}" on ${addr}:${port}?`,
    editHostTitle: "Edit Host",
    editRuleTitle: "Edit Forwarding Rule",
    passwordKeep: "Leave blank to keep",
    noLogEntries: "No log entries",
    tls: { strict: "Strict CA", tofu: "TOFU Pin", insecure: "Insecure" },
    diagnosticLogs: "Diagnostic Logs",
    filterLogs: "Filter logs...",
    copyRedacted: "Copy Redacted",
    addHostTitle: "Add Windows RDP Host",
    displayName: "Display Name",
    hostOrIp: "Host / IP",
    rdpPort: "RDP Port",
    username: "Username",
    passwordEncrypted: "Password (encrypted locally)",
    cancel: "Cancel",
    addRuleTitle: "Add Forwarding Rule",
    ruleName: "Rule Name",
    kind: "Type",
    kindTcp: "TCP Port Forward",
    kindSocks: "SOCKS5 Proxy",
    localBindAddress: "Local Bind Address",
    localBindPort: "Local Bind Port",
    remoteTargetHost: "Remote Target Host",
    remoteTargetPort: "Remote Target Port",
    addRule: "Add Rule",
    settings: "Settings",
    general: "General",
    launchAtLogin: "Launch at Login",
    launchAtLoginFailed: (reason) => `Launch at login update failed: ${reason}`,
    appearanceAndLanguage: "Appearance & Language",
    language: "Language",
    appearance: "Appearance",
    followSystem: "Follow System",
    light: "Light",
    dark: "Dark",
    update: {
      check: "Check for Updates",
      checking: "Checking…",
      upToDate: "Up to date",
      checkFailed: (reason) => `Check failed: ${reason}`,
      newVersion: (v) => `New version v${v}`,
      title: (v) => `Version ${v} is available`,
      current: (cur, date) => `Current version v${cur} · released ${date}`,
      viewOnGitHub: "View on GitHub",
      disconnects: (n) => `Updating disconnects ${n} connected ${n === 1 ? "host" : "hosts"}`,
      later: "Later",
      downloadAndUpdate: "Download and Update",
      downloading: (done, total) => `Downloading… ${done} / ${total}`,
      installing: "Installing…",
      network: "Can't reach GitHub",
      networkHint: "Check your network or proxy settings, then try again.",
      rateLimited: "Too many requests, try again later",
      assetMissing: "This release has no package for this platform",
      checksum: "Checksum mismatch, update not installed",
      notWritable: "Cannot replace the application files",
      downloadManually: "Download from GitHub",
    },
  },
  "zh-Hans": {
    status: {
      idle: "空闲",
      connecting: "连接中",
      connected: "已连接",
      retry: (attempt, secs) => `重试 #${attempt}（${secs} 秒）`,
      yielded: "已让出",
      yieldedFor: (secs) => `已让出（${secs} 秒）`,
      authFailed: "认证失败",
      trustCert: "信任证书",
      error: "错误",
    },
    hosts: "主机",
    add: "添加主机",
    dismiss: "关闭",
    emptyTitle: "RDP Tunnel Desktop",
    emptyBody:
      "添加一台运行 win-agent 的 Windows 主机，即可通过 rdptun 虚拟通道进行无界面的 TCP 与 SOCKS5 转发。",
    addWindowsHost: "添加 Windows 主机",
    connect: "连接",
    disconnect: "断开",
    logoff: "注销",
    logoffPending: "正在注销…",
    logoffUnsupported: "需要先更新这台主机上的 Windows Agent，才能使用注销。",
    logoffTitle: "注销 Windows？",
    logoffMessage: (name) =>
      `将注销“${name}”上的远程 Windows 会话。其中的程序会全部关闭，未保存的内容会丢失。注销后隧道保持断开。下次登录后，只有 Agent 已设为开机自启，隧道才能使用。`,
    logoffConfirm: "注销",
    logoffFailedTitle: "注销失败",
    logoffTimedOut: "发出请求 30 秒后，远程会话仍未断开。可以重试。",
    yieldedTitle: "会话已让给交互式桌面",
    reconnectNow: "立即重连",
    untrustedCert: "不受信任的 TLS 证书",
    trustAndPin: "信任并固定 SHA-256",
    activeStreams: "活动数据流",
    uplink: "上行 (TX)",
    downlink: "下行 (RX)",
    agentGen: "Agent 代次",
    forwardingRules: "转发规则",
    addRuleButton: "+ 添加规则",
    noRules: "尚无 TCP 或 SOCKS5 转发规则。",
    dynamicSocks: "动态 SOCKS5",
    listening: (active) => `监听中 · ${active} 个连接`,
    stopped: "已停止",
    edit: "编辑",
    save: "保存",
    delete: "删除",
    deleteHost: "删除此主机…",
    deleteHostNote: "将断开隧道，并删除该主机的全部转发规则。",
    deleteRule: "删除此规则…",
    deleteRuleNote: "将停止该端口的监听，并删除此规则。",
    confirmHostTitle: "删除主机？",
    confirmHostMessage: (name, host, port) =>
      `删除“${name}”（${host}:${port}）及其全部转发规则？该主机的活动连接将被断开。`,
    confirmRuleTitle: "删除转发规则？",
    confirmRuleMessage: (name, addr, port) => `删除位于 ${addr}:${port} 的规则“${name}”？`,
    editHostTitle: "编辑主机",
    editRuleTitle: "编辑转发规则",
    passwordKeep: "留空则保持不变",
    noLogEntries: "暂无日志",
    tls: { strict: "严格 CA", tofu: "TOFU 固定", insecure: "不安全" },
    diagnosticLogs: "诊断日志",
    filterLogs: "筛选日志…",
    copyRedacted: "复制（已脱敏）",
    addHostTitle: "添加 Windows RDP 主机",
    displayName: "显示名称",
    hostOrIp: "主机 / IP",
    rdpPort: "RDP 端口",
    username: "用户名",
    passwordEncrypted: "密码（本地加密）",
    cancel: "取消",
    addRuleTitle: "添加转发规则",
    ruleName: "规则名称",
    kind: "类型",
    kindTcp: "TCP 端口转发",
    kindSocks: "SOCKS5 代理",
    localBindAddress: "本地绑定地址",
    localBindPort: "本地绑定端口",
    remoteTargetHost: "远程目标主机",
    remoteTargetPort: "远程目标端口",
    addRule: "添加规则",
    settings: "设置",
    general: "通用",
    launchAtLogin: "登录时启动",
    launchAtLoginFailed: (reason) => `更新“登录时启动”失败：${reason}`,
    appearanceAndLanguage: "外观与语言",
    language: "语言",
    appearance: "外观",
    followSystem: "跟随系统",
    light: "浅色",
    dark: "深色",
    update: {
      check: "检查更新",
      checking: "正在检查…",
      upToDate: "已是最新版本",
      checkFailed: (reason) => `检查失败：${reason}`,
      newVersion: (v) => `新版本 v${v}`,
      title: (v) => `发现新版本 v${v}`,
      current: (cur, date) => `当前版本 v${cur} · ${date} 发布`,
      viewOnGitHub: "在 GitHub 查看",
      disconnects: (n) => `更新会断开 ${n} 个已连接的主机`,
      later: "稍后再说",
      downloadAndUpdate: "下载并更新",
      downloading: (done, total) => `正在下载… ${done} / ${total}`,
      installing: "正在安装…",
      network: "无法连接 GitHub",
      networkHint: "请检查网络或代理设置后重试。",
      rateLimited: "请求过于频繁，请稍后再试",
      assetMissing: "此版本没有适用于本平台的安装包",
      checksum: "校验失败，未安装更新",
      notWritable: "无法替换应用文件",
      downloadManually: "在 GitHub 下载",
    },
  },
};

const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

/** Sets data-theme on <html>; works whether or not WebView2 honors the native window theme. */
function applyTheme(theme: ThemePref) {
  const effective = theme === "system" ? (darkQuery.matches ? "dark" : "light") : theme;
  document.documentElement.dataset.theme = effective;
}

const defaultPrefs: UiPrefs = { language: "system", theme: "system", resolvedLanguage: "en" };

interface I18nValue {
  t: Messages;
  prefs: UiPrefs;
  setPrefs: (language: LanguagePref, theme: ThemePref) => Promise<void>;
}

const I18nContext = createContext<I18nValue | null>(null);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [prefs, setPrefsState] = useState<UiPrefs>(defaultPrefs);

  useEffect(() => {
    void invoke<UiPrefs>("get_ui_prefs").then(setPrefsState);
    const unlisten = listen<UiPrefs>("rdptun://ui-prefs", (ev) => setPrefsState(ev.payload));
    return () => {
      void unlisten.then((u) => u());
    };
  }, []);

  useEffect(() => {
    document.documentElement.lang = prefs.resolvedLanguage;
    applyTheme(prefs.theme);
    if (prefs.theme !== "system") return;
    const onChange = () => applyTheme("system");
    darkQuery.addEventListener("change", onChange);
    return () => darkQuery.removeEventListener("change", onChange);
  }, [prefs]);

  const value: I18nValue = {
    t: messages[prefs.resolvedLanguage],
    prefs,
    setPrefs: (language, theme) => invoke("set_ui_prefs", { language, theme }),
  };
  return createElement(I18nContext.Provider, { value }, children);
}

export function useI18n(): I18nValue {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useI18n outside I18nProvider");
  return ctx;
}

export const useT = (): Messages => useI18n().t;

import { createContext, createElement, useContext, useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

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
  remove: string;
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
  saveHost: string;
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
  language: string;
  appearance: string;
  followSystem: string;
  light: string;
  dark: string;
}

/** English singular/plural; Chinese has no plural forms. */
const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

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
    add: "+ Add",
    dismiss: "Dismiss",
    emptyTitle: "RDP Tunnel Desktop",
    emptyBody:
      "Add a Windows host running win-agent to start headless TCP port forwarding and SOCKS5 proxy tunnels over the rdptun virtual channel.",
    addWindowsHost: "Add Windows Host",
    connect: "Connect",
    disconnect: "Disconnect",
    yieldedTitle: "Session Yielded to Interactive Desktop",
    reconnectNow: "Reconnect Now",
    untrustedCert: "Untrusted TLS Certificate",
    trustAndPin: "Trust & Pin",
    activeStreams: "Active Streams",
    uplink: "Uplink (TX)",
    downlink: "Downlink (RX)",
    agentGen: "Agent Gen",
    forwardingRules: "Forwarding Rules",
    addRuleButton: "+ Add Rule",
    noRules: "No TCP or SOCKS5 rules configured for this host.",
    dynamicSocks: "dynamic SOCKS5",
    listening: (active) => `Listening · ${plural(active, "connection", "connections")}`,
    stopped: "Stopped",
    remove: "Remove",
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
    saveHost: "Save Host",
    addRuleTitle: "Add Forwarding Rule",
    ruleName: "Rule Name",
    kind: "Kind",
    kindTcp: "TCP Port Forward",
    kindSocks: "SOCKS5 Proxy",
    localBindAddress: "Local Bind Address",
    localBindPort: "Local Bind Port",
    remoteTargetHost: "Remote Target Host",
    remoteTargetPort: "Remote Target Port",
    addRule: "Add Rule",
    language: "Language",
    appearance: "Appearance",
    followSystem: "Follow System",
    light: "Light",
    dark: "Dark",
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
    add: "+ 添加",
    dismiss: "关闭",
    emptyTitle: "RDP Tunnel Desktop",
    emptyBody:
      "添加一台运行 win-agent 的 Windows 主机，即可通过 rdptun 虚拟通道建立无界面的 TCP 端口转发和 SOCKS5 代理隧道。",
    addWindowsHost: "添加 Windows 主机",
    connect: "连接",
    disconnect: "断开",
    yieldedTitle: "会话已让给交互式桌面",
    reconnectNow: "立即重连",
    untrustedCert: "不受信任的 TLS 证书",
    trustAndPin: "信任并固定",
    activeStreams: "活动数据流",
    uplink: "上行 (TX)",
    downlink: "下行 (RX)",
    agentGen: "Agent 代次",
    forwardingRules: "转发规则",
    addRuleButton: "+ 添加规则",
    noRules: "此主机尚未配置 TCP 或 SOCKS5 规则。",
    dynamicSocks: "动态 SOCKS5",
    listening: (active) => `监听中 · ${active} 个连接`,
    stopped: "已停止",
    remove: "移除",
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
    saveHost: "保存主机",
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
    language: "语言",
    appearance: "外观",
    followSystem: "跟随系统",
    light: "浅色",
    dark: "深色",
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

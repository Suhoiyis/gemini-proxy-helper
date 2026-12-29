// Google AI Proxy Helper v0.2.0 — Zero-dependency ES Module frontend (Tauri v2 withGlobalTauri)

const AUTO_REFRESH_OPTIONS = [0, 15, 30, 60];
const MAX_LOG_ENTRIES = 200;

const COPY = {
  zh: {
    appTitle: "Google AI 代理助手",
    appSubtitle: "免 TUN 代理助手 · 进程级注入、不污染全局环境",
    secStatus: "状态检查",
    updatedAt: "更新于 {time}",
    autoRefreshLabel: "自动刷新",
    autoRefreshOff: "关闭",
    autoRefresh15: "每 15 秒",
    autoRefresh30: "每 30 秒",
    autoRefresh60: "每 1 分钟",
    portLabel: "代理端口",
    portPlaceholder: "7897 或 host:port",
    detectBtn: "自动识别",
    copyDiagBtn: "复制诊断",
    copiedBtn: "已复制",
    agyOptionsLabel: "Antigravity 选项",
    forceHttp1Label: "强制 HTTP/1.1",
    disableQuicLabel: "禁用 QUIC",
    exePathLabel: "程序路径",
    exePathMissing: "未自动探测到 {target} 可执行文件，请手动指定",
    exePathMissingCustom: "自定义路径无效：{path}",
    exePathCustomSuffix: "（手动指定）",
    browseBtn: "浏览…",
    changeBtn: "更改…",
    resetAutoBtn: "恢复自动",
    applyBtn: "应用 / 修复",
    applyTooltipGemini: "启用 Gemini 原生 Argo 开关、清理全局残留并保存代理配置",
    applyTooltipAgy: "仅保存代理地址并清理 Windows 全局残留变量（启动 Antigravity 时也会自动执行）",
    launchTooltipAgy: "自动保存当前代理地址，并以进程级代理参数和环境变量启动 / 重启 Antigravity",
    launchTooltipGemini: "以进程级代理环境变量启动 / 重启 Gemini",
    rollbackBtn: "回滚 / 关闭",
    refreshBtn: "刷新状态",
    startTarget: "启动 {target}",
    restartTarget: "重启 {target}",
    logHeading: "操作记录",
    footerPrivacy: "无联网、无遥测",
    langLabel: "语言",
    langAuto: "自动",
    langZh: "中文",
    langEn: "English",
    srcSystem: "系统代理",
    srcClash: "Clash 配置",
    srcSaved: "上次使用",
    srcDefault: "默认值",
    srcManual: "手动输入",
    srcFormat: "来源：{source}（{endpoint}）",
    bannerLoading: "正在检查 {target} 状态…",
    bannerReady: "已就绪：{target} 全部经 {url} 出站",
    bannerReadyUdp:
      "TCP 已就绪（{url}），但检测到 {count} 个非回环 UDP 套接字（HTTP 代理无法接管 UDP/WebRTC，建议按需切 TUN）",
    bannerNotReady: "未就绪：有 {count} 项需要处理",
    bannerTun: "TUN 已开启：流量由 TUN 接管，本工具的设置当前未生效",
    bannerInvalidPort: "请输入有效端口（1-65535）或代理地址（如 192.168.1.10:7897）。",
    bannerNoTauri: "未检测到 Tauri 运行时（window.__TAURI__.core.invoke 不可用）。",
    checklistLoading: "正在读取状态…",
    checklistEmpty: "暂无状态检查项。",
    confirmBtn: "确认继续",
    cancelBtn: "取消",
    okBtn: "知道了",
    modalNotListeningTitle: "代理端口未监听",
    modalNotListeningMsg: "端口 {port} 当前没有监听。仍要继续应用设置吗？",
    modalRollbackTitle: "确认回滚设置",
    modalRollbackGemini:
      "将从 sys_preferences.json 移除 EnableProxyResolver 开关（保留其它键，写前备份），清除全局残留代理变量与 Gemini 启动记录。\n\n继续回滚吗？",
    modalRollbackAntigravity:
      "将清除全局残留代理变量（Windows）与 Antigravity 启动记录（不会改动 Gemini 的 sys_preferences.json）。\n\n继续回滚吗？",
    modalRestartGeminiTitle: "重启 Gemini",
    modalRestartGeminiMsg: "将结束所有 Gemini 进程并重新启动；未发送的输入可能丢失。\n\n继续吗？",
    modalRestartAgyTitle: "确认重启 Antigravity",
    modalRestartAgyWarnTitle: "高风险提醒：工作区与运行中的 Agent 任务将被中断",
    modalRestartAgyWarnDetail:
      "重启会立即终止当前所有 Antigravity 窗口、内置终端、语言服务以及正在运行的 Agent 会话。请先保存未提交修改并确认没有正在执行的任务。",
    modalRestartAgyMsg: "确认立即结束所有 Antigravity 进程并重新启动吗？",
    modalAskRestartApplyTitle: "已应用配置",
    modalAskRestartApplyMsg: "是否现在由本工具重启 {target}，并仅向其进程注入代理环境？",
    modalAskRestartRollbackTitle: "已回滚配置",
    modalAskRestartRollbackMsg: "是否现在以干净环境重启 {target}（不注入代理）？",
    modalErrorTitle: "操作失败",
    modalRestartConfirmBtn: "立即重启",
    modalRollbackConfirmBtn: "确认回滚",
    logBoot: "初始化完成（平台：{platform}，当前目标：{target}）",
    logTargetSwitch: "切换目标：{target}",
    logDetect: "自动识别端口：{port}（来源：{source}）",
    logAutoRefresh: "自动刷新已设为：{label}",
    logLanguage: "界面语言已设为：{label}",
    logOptionChanged: "已更新 {target} 启动选项（HTTP/1.1={http1}，禁用 QUIC={quic}）",
    logExePicked: "已选择 {target} 可执行文件：{path}",
    logExeReset: "已恢复 {target} 程序路径为自动探测",
    logCopyDiagOk: "已复制诊断报告到剪贴板",
    logCopyDiagFail: "复制诊断报告失败：{msg}",
    logReady: "状态：已就绪（{url}）",
    logReadyUdp: "状态：TCP 已就绪（{url}），检测到 {count} 个非回环 UDP 套接字",
    logNotReady: "状态：未就绪（{count} 项待处理）",
    logTunOn: "状态：TUN 已开启，本工具设置未生效",
    logApplyOk: "应用成功：{msg}",
    logApplyFail: "应用失败：{msg}",
    logRollbackOk: "回滚成功：{msg}",
    logRollbackFail: "回滚失败：{msg}",
    logLaunchProxy: "正在启动 {target}（进程级注入 {url}）…",
    logLaunchDirect: "正在启动 {target}（干净环境，不注入代理）…",
    logLaunchOk: "启动完成：{msg}",
    logLaunchFail: "启动失败：{msg}",
    logError: "错误：{msg}",
    targetGemini: "Gemini",
    targetAntigravity: "Antigravity",
  },
  en: {
    appTitle: "Google AI Proxy Helper",
    appSubtitle: "TUN-free proxy helper · Process-scoped injection, zero global env pollution",
    secStatus: "Status checks",
    updatedAt: "Updated {time}",
    autoRefreshLabel: "Auto-refresh",
    autoRefreshOff: "Off",
    autoRefresh15: "Every 15s",
    autoRefresh30: "Every 30s",
    autoRefresh60: "Every 1 min",
    portLabel: "Proxy port",
    portPlaceholder: "7897 or host:port",
    detectBtn: "Auto-detect",
    copyDiagBtn: "Copy diagnostics",
    copiedBtn: "Copied",
    agyOptionsLabel: "Antigravity options",
    forceHttp1Label: "Force HTTP/1.1",
    disableQuicLabel: "Disable QUIC",
    exePathLabel: "App path",
    exePathMissing: "{target} executable was not auto-detected. Choose it manually.",
    exePathMissingCustom: "Custom path not found: {path}",
    exePathCustomSuffix: " (custom)",
    browseBtn: "Browse…",
    changeBtn: "Change…",
    resetAutoBtn: "Auto",
    applyBtn: "Apply / Repair",
    applyTooltipGemini: "Enable Gemini native Argo switch, clear stale global env vars, and save proxy settings",
    applyTooltipAgy: "Save proxy address and clear stale Windows global env vars (also runs automatically on Launch)",
    launchTooltipAgy: "Save proxy settings and launch / restart Antigravity with process-scoped proxy flags and env vars",
    launchTooltipGemini: "Launch / restart Gemini with process-scoped proxy env vars",
    rollbackBtn: "Rollback / Off",
    refreshBtn: "Refresh",
    startTarget: "Start {target}",
    restartTarget: "Restart {target}",
    logHeading: "Activity log",
    footerPrivacy: "No network, no telemetry",
    langLabel: "Language",
    langAuto: "Auto",
    langZh: "中文",
    langEn: "English",
    srcSystem: "system proxy",
    srcClash: "Clash config",
    srcSaved: "last used",
    srcDefault: "default",
    srcManual: "manual",
    srcFormat: "Source: {source} ({endpoint})",
    bannerLoading: "Checking {target} status…",
    bannerReady: "Ready: all {target} traffic routes through {url}",
    bannerReadyUdp:
      "TCP ready ({url}), but detected {count} non-loopback UDP socket(s) (HTTP proxy cannot capture UDP/WebRTC; switch to TUN if needed)",
    bannerNotReady: "Not ready: {count} item(s) need attention",
    bannerTun: "TUN is on: traffic is handled by TUN; this tool's settings are not in effect",
    bannerInvalidPort: "Enter a valid port (1-65535) or host:port (e.g. 192.168.1.10:7897).",
    bannerNoTauri: "Tauri runtime not detected (window.__TAURI__.core.invoke unavailable).",
    checklistLoading: "Loading status checks…",
    checklistEmpty: "No status check items available.",
    confirmBtn: "Continue",
    cancelBtn: "Cancel",
    okBtn: "OK",
    modalNotListeningTitle: "Proxy port is not listening",
    modalNotListeningMsg: "Port {port} is not listening right now. Continue applying anyway?",
    modalRollbackTitle: "Confirm rollback",
    modalRollbackGemini:
      "This removes EnableProxyResolver from sys_preferences.json (other keys preserved, backup created), clears stale global proxy env vars, and removes Gemini launch state.\n\nRoll back now?",
    modalRollbackAntigravity:
      "This clears stale global proxy env vars (Windows) and Antigravity launch state (Gemini sys_preferences.json is left untouched).\n\nRoll back now?",
    modalRestartGeminiTitle: "Restart Gemini",
    modalRestartGeminiMsg: "This will end all Gemini processes and start Gemini again; unsent input may be lost.\n\nContinue?",
    modalRestartAgyTitle: "Confirm Antigravity restart",
    modalRestartAgyWarnTitle: "Workspace & active Agent interruption warning",
    modalRestartAgyWarnDetail:
      "Restarting will immediately terminate all open Antigravity windows, terminals, language servers, and running Agent tasks. Save your work and make sure no active Agent run will be disrupted.",
    modalRestartAgyMsg: "Terminate all Antigravity processes and restart now?",
    modalAskRestartApplyTitle: "Settings applied",
    modalAskRestartApplyMsg: "Restart {target} now with process-scoped proxy injection?",
    modalAskRestartRollbackTitle: "Settings rolled back",
    modalAskRestartRollbackMsg: "Restart {target} now in a clean environment without proxy injection?",
    modalErrorTitle: "Operation failed",
    modalRestartConfirmBtn: "Restart now",
    modalRollbackConfirmBtn: "Roll back",
    logBoot: "Initialized (platform: {platform}, target: {target})",
    logTargetSwitch: "Switched target: {target}",
    logDetect: "Detected port: {port} (source: {source})",
    logAutoRefresh: "Auto-refresh: {label}",
    logLanguage: "Language: {label}",
    logOptionChanged: "Updated {target} launch options (HTTP/1.1={http1}, Disable QUIC={quic})",
    logExePicked: "Selected {target} executable: {path}",
    logExeReset: "Reset {target} app path to auto-detect",
    logCopyDiagOk: "Copied diagnostics report to clipboard",
    logCopyDiagFail: "Failed to copy diagnostics: {msg}",
    logReady: "Status: ready ({url})",
    logReadyUdp: "Status: TCP ready ({url}), detected {count} non-loopback UDP socket(s)",
    logNotReady: "Status: not ready ({count} item(s))",
    logTunOn: "Status: TUN is on; this tool's settings are not in effect",
    logApplyOk: "Applied: {msg}",
    logApplyFail: "Apply failed: {msg}",
    logRollbackOk: "Rolled back: {msg}",
    logRollbackFail: "Rollback failed: {msg}",
    logLaunchProxy: "Launching {target} (process-scoped proxy {url})…",
    logLaunchDirect: "Launching {target} (clean environment, no proxy injected)…",
    logLaunchOk: "Launch finished: {msg}",
    logLaunchFail: "Launch failed: {msg}",
    logError: "Error: {msg}",
    targetGemini: "Gemini",
    targetAntigravity: "Antigravity",
  },
};

const state = {
  version: "0.2.0",
  platform: "windows",
  availableTargets: ["gemini", "antigravity"],
  dataDir: "",
  targetPaths: { gemini: "", antigravity: "" },
  settings: {
    host: "127.0.0.1",
    port: 7897,
    language: "auto",
    auto_refresh_seconds: 30,
    selected_target: "gemini",
    antigravity_force_http1: true,
    antigravity_disable_quic: false,
    custom_app_paths: {
      gemini: "",
      antigravity: "",
    },
  },
  host: "127.0.0.1",
  detectedHost: "127.0.0.1",
  portText: "7897",
  source: "default",
  target: "gemini",
  targetRunning: false,
  resolvedExePath: "",
  lastReport: null,
  lastUpdatedAt: null,
  copyFeedbackTimerId: null,
  busy: false,
  refreshInFlight: false,
  modalOpen: false,
  dialogOpen: false,
  refreshGeneration: 0,
  autoRefreshTimerId: null,
};

const el = {
  appTitle: document.getElementById("app-title"),
  appSubtitle: document.getElementById("app-subtitle"),
  targetSwitcher: document.getElementById("target-switcher"),
  targetBtnGemini: document.getElementById("target-btn-gemini"),
  targetBtnAntigravity: document.getElementById("target-btn-antigravity"),
  statusBanner: document.getElementById("status-banner"),
  statusBannerText: document.getElementById("status-banner-text"),
  checklistHeading: document.getElementById("checklist-heading"),
  updatedAt: document.getElementById("updated-at"),
  btnCopyDiag: document.getElementById("btn-copy-diag"),
  autoRefreshLabel: document.getElementById("auto-refresh-label"),
  autoRefreshSelect: document.getElementById("auto-refresh-select"),
  checklistBody: document.getElementById("checklist-body"),
  portLabel: document.getElementById("port-label"),
  portInput: document.getElementById("port-input"),
  portSource: document.getElementById("port-source"),
  btnDetect: document.getElementById("btn-detect"),
  antigravityOptionsRow: document.getElementById("antigravity-options-row"),
  agyOptionsLabel: document.getElementById("agy-options-label"),
  optForceHttp1: document.getElementById("opt-force-http1"),
  optForceHttp1Label: document.getElementById("opt-force-http1-label"),
  optDisableQuic: document.getElementById("opt-disable-quic"),
  optDisableQuicLabel: document.getElementById("opt-disable-quic-label"),
  exePathRow: document.getElementById("exe-path-row"),
  exePathLabel: document.getElementById("exe-path-label"),
  exePathValue: document.getElementById("exe-path-value"),
  btnResetExe: document.getElementById("btn-reset-exe"),
  btnBrowseExe: document.getElementById("btn-browse-exe"),
  btnApply: document.getElementById("btn-apply"),
  btnRollback: document.getElementById("btn-rollback"),
  btnRefresh: document.getElementById("btn-refresh"),
  btnLaunch: document.getElementById("btn-launch"),
  logHeading: document.getElementById("log-heading"),
  activityLog: document.getElementById("activity-log"),
  footerVersion: document.getElementById("footer-version"),
  footerDataDir: document.getElementById("footer-data-dir"),
  footerPrivacy: document.getElementById("footer-privacy"),
  langLabel: document.getElementById("lang-label"),
  langSelect: document.getElementById("lang-select"),
  modalBackdrop: document.getElementById("modal-backdrop"),
  modalDialog: document.getElementById("modal-dialog"),
  modalBadge: document.getElementById("modal-badge"),
  modalTitle: document.getElementById("modal-title"),
  modalWarningBox: document.getElementById("modal-warning-box"),
  modalWarningTitle: document.getElementById("modal-warning-title"),
  modalWarningDetail: document.getElementById("modal-warning-detail"),
  modalMessage: document.getElementById("modal-message"),
  modalCancel: document.getElementById("modal-cancel"),
  modalConfirm: document.getElementById("modal-confirm"),
};

// ---------------------------------------------------------------------------
// Tauri v2 IPC wrapper
// ---------------------------------------------------------------------------

function getTauriInvoke() {
  const fn = window.__TAURI__?.core?.invoke;
  return typeof fn === "function" ? fn : null;
}

async function invokeCmd(cmd, args = {}) {
  const invoke = getTauriInvoke();
  if (!invoke) {
    throw new Error(t("bannerNoTauri"));
  }
  return invoke(cmd, args);
}

// ---------------------------------------------------------------------------
// Localization & formatting helpers
// ---------------------------------------------------------------------------

function resolveLangCode(settingLang) {
  const raw = String(settingLang || "auto").toLowerCase();
  if (raw === "zh") return "zh";
  if (raw === "en") return "en";
  const navLang = (navigator.language || "en").toLowerCase();
  return navLang.startsWith("zh") ? "zh" : "en";
}

function currentLang() {
  return resolveLangCode(state.settings.language);
}

function t(key, vars = {}) {
  const lang = currentLang();
  const dict = COPY[lang] || COPY.en;
  let text = dict[key] ?? COPY.en[key] ?? key;
  for (const [k, v] of Object.entries(vars)) {
    text = text.replaceAll(`{${k}}`, String(v ?? ""));
  }
  return text;
}

function targetDisplayName(target = state.target) {
  return target === "antigravity" ? t("targetAntigravity") : t("targetGemini");
}

function sourceLabel(source) {
  switch (String(source || "default").toLowerCase()) {
    case "system":
      return t("srcSystem");
    case "clash":
      return t("srcClash");
    case "saved":
      return t("srcSaved");
    case "manual":
      return t("srcManual");
    default:
      return t("srcDefault");
  }
}

function autoRefreshOptionLabel(seconds) {
  switch (Number(seconds)) {
    case 0:
      return t("autoRefreshOff");
    case 15:
      return t("autoRefresh15");
    case 60:
      return t("autoRefresh60");
    default:
      return t("autoRefresh30");
  }
}

function normalizeAutoRefreshSeconds(value) {
  const n = Number(value);
  return AUTO_REFRESH_OPTIONS.includes(n) ? n : 30;
}

function normalizePlatform(value) {
  const s = String(value || "").toLowerCase();
  if (s === "linux") return "linux";
  if (s === "macos" || s === "darwin") return "macos";
  return "windows";
}

function normalizeTarget(value) {
  return String(value || "").toLowerCase() === "antigravity" ? "antigravity" : "gemini";
}

function normalizeLevel(value) {
  const s = String(value || "info").toLowerCase();
  if (s === "ok" || s === "warn" || s === "fail" || s === "info") return s;
  return "info";
}

function formatHostForEndpoint(host) {
  let h = String(host || "127.0.0.1").trim();
  if (!h) h = "127.0.0.1";
  if (h.startsWith("[") && h.endsWith("]") && h.length >= 2) {
    h = h.slice(1, -1);
  }
  return h.includes(":") ? `[${h}]` : h;
}

function formatEndpoint(host, port) {
  return `${formatHostForEndpoint(host)}:${port}`;
}

function formatProxyUrl(host, port) {
  return `http://${formatEndpoint(host, port)}`;
}

function formatTimeHMS(date) {
  const d = date instanceof Date ? date : new Date();
  const pad = (n) => String(n).padStart(2, "0");
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

function isValidHostText(host) {
  if (!host) return false;
  let h = String(host).trim();
  if (h.startsWith("[") && h.endsWith("]") && h.length >= 2) {
    h = h.slice(1, -1);
  }
  if (!h) return false;
  for (let i = 0; i < h.length; i++) {
    const ch = h[i];
    const code = h.charCodeAt(i);
    if (code <= 32 || code === 127) return false;
    if (ch === "/" || ch === "\\" || ch === "@" || ch === "?" || ch === "#" || ch === ";") {
      return false;
    }
  }
  if (h.includes(":")) {
    return /^[0-9a-fA-F:]+$/.test(h);
  }
  return true;
}

function formatInputEndpoint(host, port) {
  const cleanHost = String(host || "127.0.0.1").trim();
  const unwrapped =
    cleanHost.startsWith("[") && cleanHost.endsWith("]") && cleanHost.length >= 2
      ? cleanHost.slice(1, -1)
      : cleanHost;
  if (!unwrapped || unwrapped === "127.0.0.1") {
    return String(port);
  }
  return formatEndpoint(unwrapped, port);
}

function parseEndpointInput() {
  let raw = el.portInput.value.trim();
  if (!raw) return null;

  if (/^\d{1,5}$/.test(raw)) {
    const port = Number.parseInt(raw, 10);
    if (!Number.isInteger(port) || port < 1 || port > 65535) return null;
    return { host: state.detectedHost || "127.0.0.1", port };
  }

  const lower = raw.toLowerCase();
  if (lower.startsWith("http://")) {
    raw = raw.slice(7);
  } else if (lower.startsWith("https://")) {
    raw = raw.slice(8);
  } else if (raw.includes("://")) {
    return null;
  }

  const slashIdx = raw.indexOf("/");
  if (slashIdx >= 0) {
    raw = raw.slice(0, slashIdx);
  }
  if (!raw) return null;

  let hostPart = "";
  let portPart = "";
  if (raw.startsWith("[")) {
    const closeIdx = raw.indexOf("]");
    if (closeIdx < 0) return null;
    hostPart = raw.slice(1, closeIdx).trim();
    const rest = raw.slice(closeIdx + 1);
    if (!rest.startsWith(":")) return null;
    portPart = rest.slice(1).trim();
  } else {
    const colonIdx = raw.lastIndexOf(":");
    if (colonIdx <= 0) return null;
    hostPart = raw.slice(0, colonIdx).trim();
    portPart = raw.slice(colonIdx + 1).trim();
  }

  if (!isValidHostText(hostPart)) return null;
  if (!/^\d{1,5}$/.test(portPart)) return null;
  const port = Number.parseInt(portPart, 10);
  if (!Number.isInteger(port) || port < 1 || port > 65535) return null;
  return { host: hostPart, port };
}

function parsePortInput() {
  const parsed = parseEndpointInput();
  return parsed ? parsed.port : null;
}

function formatError(err) {
  if (!err) return "unknown error";
  if (typeof err === "string") return err;
  if (typeof err.message === "string" && err.message) return err.message;
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}

function extractUdpCount(report) {
  if (!report) return 0;
  if (typeof report.probe?.non_loopback_udp_count === "number") {
    return report.probe.non_loopback_udp_count;
  }
  if (typeof report.app_probe?.non_loopback_udp_count === "number") {
    return report.app_probe.non_loopback_udp_count;
  }
  if (typeof report.non_loopback_udp_count === "number") {
    return report.non_loopback_udp_count;
  }
  return 0;
}

// ---------------------------------------------------------------------------
// Activity log
// ---------------------------------------------------------------------------

function appendLog(message, kind = "normal") {
  const entry = document.createElement("div");
  entry.className = "log-entry";
  if (kind === "error") entry.classList.add("log-entry--error");
  if (kind === "warn") entry.classList.add("log-entry--warn");

  const timeSpan = document.createElement("span");
  timeSpan.className = "log-time";
  timeSpan.textContent = formatTimeHMS(new Date());

  const msgSpan = document.createElement("span");
  msgSpan.className = "log-msg";
  msgSpan.textContent = String(message ?? "");

  entry.append(timeSpan, msgSpan);
  el.activityLog.appendChild(entry);

  while (el.activityLog.childElementCount > MAX_LOG_ENTRIES) {
    el.activityLog.removeChild(el.activityLog.firstElementChild);
  }
  el.activityLog.scrollTop = el.activityLog.scrollHeight;
}

// ---------------------------------------------------------------------------
// In-app confirmation / alert modal
// ---------------------------------------------------------------------------

let activeModalResolver = null;
let previousFocusedEl = null;

function openModal({
  title,
  message = "",
  tone = "warn", // "warn" | "danger" | "info"
  warningTitle = "",
  warningDetail = "",
  confirmText = t("confirmBtn"),
  cancelText = t("cancelBtn"),
  showCancel = true,
  dangerConfirm = false,
}) {
  return new Promise((resolve) => {
    if (activeModalResolver) {
      activeModalResolver(false);
      activeModalResolver = null;
    }

    previousFocusedEl = document.activeElement;
    activeModalResolver = resolve;
    state.modalOpen = true;

    el.modalDialog.classList.remove("modal-dialog--danger", "modal-dialog--info");
    if (tone === "danger") {
      el.modalDialog.classList.add("modal-dialog--danger");
      el.modalBadge.textContent = "!";
    } else if (tone === "info") {
      el.modalDialog.classList.add("modal-dialog--info");
      el.modalBadge.textContent = "i";
    } else {
      el.modalBadge.textContent = "!";
    }

    el.modalTitle.textContent = title;
    el.modalMessage.textContent = message;
    el.modalMessage.hidden = !message;

    if (warningTitle || warningDetail) {
      el.modalWarningTitle.textContent = warningTitle;
      el.modalWarningDetail.textContent = warningDetail;
      el.modalWarningBox.hidden = false;
    } else {
      el.modalWarningBox.hidden = true;
    }

    el.modalConfirm.textContent = confirmText;
    el.modalConfirm.className = dangerConfirm ? "btn btn-danger" : "btn btn-primary";

    el.modalCancel.textContent = cancelText;
    el.modalCancel.hidden = !showCancel;

    el.modalBackdrop.hidden = false;
    (showCancel ? el.modalCancel : el.modalConfirm).focus();
  });
}

function closeModal(result) {
  if (!state.modalOpen) return;
  state.modalOpen = false;
  el.modalBackdrop.hidden = true;
  const resolver = activeModalResolver;
  activeModalResolver = null;
  if (previousFocusedEl && typeof previousFocusedEl.focus === "function") {
    previousFocusedEl.focus();
  }
  previousFocusedEl = null;
  if (resolver) resolver(Boolean(result));
}

function confirmRestartDialog(target, customIntroMessage = "") {
  const name = targetDisplayName(target);
  if (target === "antigravity") {
    return openModal({
      title: t("modalRestartAgyTitle"),
      tone: "danger",
      warningTitle: t("modalRestartAgyWarnTitle"),
      warningDetail: t("modalRestartAgyWarnDetail"),
      message: customIntroMessage || t("modalRestartAgyMsg"),
      confirmText: t("modalRestartConfirmBtn"),
      cancelText: t("cancelBtn"),
      dangerConfirm: true,
    });
  }
  return openModal({
    title: t("modalRestartGeminiTitle"),
    tone: "warn",
    message: customIntroMessage || t("modalRestartGeminiMsg", { target: name }),
    confirmText: t("modalRestartConfirmBtn"),
    cancelText: t("cancelBtn"),
  });
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

function applyLanguageChrome() {
  const lang = currentLang();
  document.documentElement.lang = lang === "zh" ? "zh-CN" : "en";
  document.title = t("appTitle");

  el.appTitle.textContent = t("appTitle");
  el.appSubtitle.textContent = t("appSubtitle");
  el.checklistHeading.textContent = t("secStatus");
  el.autoRefreshLabel.textContent = t("autoRefreshLabel");

  const arOptions = el.autoRefreshSelect.options;
  arOptions[0].textContent = t("autoRefreshOff");
  arOptions[1].textContent = t("autoRefresh15");
  arOptions[2].textContent = t("autoRefresh30");
  arOptions[3].textContent = t("autoRefresh60");
  el.autoRefreshSelect.value = String(normalizeAutoRefreshSeconds(state.settings.auto_refresh_seconds));

  el.portLabel.textContent = t("portLabel");
  el.portInput.placeholder = t("portPlaceholder");
  el.btnDetect.textContent = t("detectBtn");
  if (!state.copyFeedbackTimerId) {
    el.btnCopyDiag.textContent = t("copyDiagBtn");
  }
  el.agyOptionsLabel.textContent = t("agyOptionsLabel");
  el.optForceHttp1Label.textContent = t("forceHttp1Label");
  el.optDisableQuicLabel.textContent = t("disableQuicLabel");
  el.exePathLabel.textContent = t("exePathLabel");
  el.btnResetExe.textContent = t("resetAutoBtn");

  el.btnApply.textContent = t("applyBtn");
  el.btnRollback.textContent = t("rollbackBtn");
  el.btnRefresh.textContent = t("refreshBtn");

  el.logHeading.textContent = t("logHeading");
  el.footerPrivacy.textContent = t("footerPrivacy");
  el.langLabel.textContent = t("langLabel");

  const langOptions = el.langSelect.options;
  langOptions[0].textContent = t("langAuto");
  langOptions[1].textContent = t("langZh");
  langOptions[2].textContent = t("langEn");
  const normalizedLang = ["auto", "zh", "en"].includes(String(state.settings.language).toLowerCase())
    ? String(state.settings.language).toLowerCase()
    : "auto";
  el.langSelect.value = normalizedLang;

  renderTargetSwitcher();
  renderUpdatedAt();
  renderPortSource();
  renderAntigravityOptions();
  renderExePathRow();
  renderLaunchButton();
  renderFooter();
  if (state.lastReport) {
    renderBannerFromReport(state.lastReport);
  } else if (parsePortInput() === null) {
    renderInvalidPortBanner();
  }
}

function renderTargetSwitcher() {
  const showGemini =
    state.platform !== "linux" && state.availableTargets.includes("gemini");
  const showAntigravity = state.availableTargets.includes("antigravity");

  el.targetBtnGemini.hidden = !showGemini;
  el.targetBtnAntigravity.hidden = !showAntigravity;

  el.targetBtnGemini.setAttribute("aria-selected", String(state.target === "gemini"));
  el.targetBtnAntigravity.setAttribute("aria-selected", String(state.target === "antigravity"));
}

function renderUpdatedAt() {
  if (!state.lastUpdatedAt) {
    el.updatedAt.textContent = "";
    return;
  }
  el.updatedAt.textContent = t("updatedAt", { time: formatTimeHMS(state.lastUpdatedAt) });
}

function renderPortSource() {
  const parsed = parseEndpointInput();
  const endpoint = parsed
    ? formatEndpoint(parsed.host, parsed.port)
    : formatEndpoint(state.host, "?");
  el.portSource.textContent = t("srcFormat", {
    source: sourceLabel(state.source),
    endpoint,
  });
}

function renderAntigravityOptions() {
  const isAgy = state.target === "antigravity";
  el.antigravityOptionsRow.hidden = !isAgy;
  el.optForceHttp1.checked = Boolean(state.settings.antigravity_force_http1);
  el.optDisableQuic.checked = Boolean(state.settings.antigravity_disable_quic);
}

function renderExePathRow() {
  const resolved = String(state.resolvedExePath || "").trim();
  const customPath = String(state.settings.custom_app_paths?.[state.target] || "").trim();
  const hasCustom = customPath.length > 0;

  el.exePathRow.hidden = false;
  el.btnResetExe.hidden = !hasCustom;

  if (resolved) {
    el.exePathRow.classList.remove("exe-path-row--warn");
    el.exePathLabel.className = "field-label field-label--muted";
    el.exePathValue.textContent = hasCustom
      ? `${resolved}${t("exePathCustomSuffix")}`
      : resolved;
    el.exePathValue.title = resolved;
    el.btnBrowseExe.textContent = t("changeBtn");
    return;
  }

  el.exePathRow.classList.add("exe-path-row--warn");
  el.exePathLabel.className = "field-label field-label--warn";
  el.btnBrowseExe.textContent = t("browseBtn");
  if (hasCustom) {
    el.exePathValue.textContent = t("exePathMissingCustom", { path: customPath });
    el.exePathValue.title = customPath;
  } else {
    el.exePathValue.textContent = t("exePathMissing", { target: targetDisplayName() });
    el.exePathValue.title = "";
  }
}

function renderLaunchButton() {
  const name = targetDisplayName();
  const isAgy = state.target === "antigravity";
  el.btnLaunch.textContent = state.targetRunning
    ? t("restartTarget", { target: name })
    : t("startTarget", { target: name });

  if (isAgy) {
    el.btnLaunch.className = "btn btn-primary";
    el.btnApply.className = "btn btn-secondary";
    el.btnLaunch.title = t("launchTooltipAgy");
    el.btnApply.title = t("applyTooltipAgy");
  } else {
    el.btnApply.className = "btn btn-primary";
    el.btnLaunch.className = "btn btn-launch";
    el.btnLaunch.title = t("launchTooltipGemini");
    el.btnApply.title = t("applyTooltipGemini");
  }
}

function renderFooter() {
  const ver = String(state.version || "0.2.0").replace(/^v/i, "");
  el.footerVersion.textContent = `v${ver}`;
  el.footerDataDir.textContent = state.dataDir || "";
  el.footerDataDir.title = state.dataDir || "";
}

function setBannerState(variant, text) {
  el.statusBanner.className = `status-banner status-banner--${variant}`;
  el.statusBannerText.textContent = text;
}

function renderInvalidPortBanner() {
  el.portInput.classList.add("is-invalid");
  setBannerState("fail", t("bannerInvalidPort"));
}

function renderBannerFromReport(report) {
  el.portInput.classList.remove("is-invalid");
  const targetName = targetDisplayName();
  const url = report.target_url || formatProxyUrl(state.host, parsePortInput() || state.settings.port || 7897);

  if (report.tun_on) {
    setBannerState("warn", t("bannerTun"));
  } else if (report.ready && report.udp_warning) {
    setBannerState("warn", t("bannerReadyUdp", { url, count: extractUdpCount(report) }));
  } else if (report.ready) {
    setBannerState("ready", t("bannerReady", { target: targetName, url }));
  } else {
    const count = typeof report.not_ready_count === "number" ? report.not_ready_count : 1;
    setBannerState("fail", t("bannerNotReady", { count }));
  }
}

function renderChecklist(items) {
  el.checklistBody.textContent = "";
  if (!Array.isArray(items) || items.length === 0) {
    const empty = document.createElement("div");
    empty.className = "checklist-empty";
    empty.textContent = t("checklistEmpty");
    el.checklistBody.appendChild(empty);
    return;
  }

  const frag = document.createDocumentFragment();
  for (const item of items) {
    const level = normalizeLevel(item.level);
    const row = document.createElement("div");
    row.className = `check-row check-row--${level}`;
    row.setAttribute("role", "listitem");

    const dot = document.createElement("span");
    dot.className = `check-dot check-dot--${level}`;
    dot.setAttribute("aria-hidden", "true");

    const name = document.createElement("span");
    name.className = "check-name";
    name.textContent = String(item.name ?? "");

    const detail = document.createElement("span");
    detail.className = "check-detail";
    detail.textContent = String(item.detail ?? "");

    row.append(dot, name, detail);
    frag.appendChild(row);
  }
  el.checklistBody.appendChild(frag);
}

function applyStatusBundle(bundle, { logResult = false, updateTimestamp = true } = {}) {
  if (!bundle) return;
  const report = bundle.report || null;
  state.lastReport = report;
  state.targetRunning = Boolean(bundle.target_running ?? report?.probe?.running ?? false);
  state.resolvedExePath = String(bundle.resolved_exe_path ?? "").trim();

  if (state.resolvedExePath) {
    state.targetPaths[state.target] = state.resolvedExePath;
  }

  if (updateTimestamp) {
    state.lastUpdatedAt = new Date();
  }

  renderUpdatedAt();
  renderLaunchButton();
  renderExePathRow();
  el.btnCopyDiag.disabled = state.busy || !state.lastReport;

  if (report) {
    renderBannerFromReport(report);
    renderChecklist(report.items);

    if (logResult) {
      const url = report.target_url || formatProxyUrl(state.host, parsePortInput() || state.settings.port || 7897);
      if (report.tun_on) {
        appendLog(t("logTunOn"), "warn");
      } else if (report.ready && report.udp_warning) {
        appendLog(t("logReadyUdp", { url, count: extractUdpCount(report) }), "warn");
      } else if (report.ready) {
        appendLog(t("logReady", { url }));
      } else {
        appendLog(t("logNotReady", { count: report.not_ready_count ?? 1 }), "warn");
      }
    }
  }
}

function setBusy(busy) {
  state.busy = Boolean(busy);
  const disabled = state.busy;
  el.targetBtnGemini.disabled = disabled;
  el.targetBtnAntigravity.disabled = disabled;
  el.btnCopyDiag.disabled = disabled || !state.lastReport;
  el.autoRefreshSelect.disabled = disabled;
  el.portInput.disabled = disabled;
  el.btnDetect.disabled = disabled;
  el.optForceHttp1.disabled = disabled;
  el.optDisableQuic.disabled = disabled;
  el.btnResetExe.disabled = disabled;
  el.btnBrowseExe.disabled = disabled;
  el.btnApply.disabled = disabled;
  el.btnRollback.disabled = disabled;
  el.btnRefresh.disabled = disabled;
  el.btnLaunch.disabled = disabled;
  el.langSelect.disabled = disabled;
}

// ---------------------------------------------------------------------------
// Auto-refresh scheduling (paused during ops or open modal/dialog)
// ---------------------------------------------------------------------------

function configureAutoRefreshTimer() {
  if (state.autoRefreshTimerId !== null) {
    window.clearInterval(state.autoRefreshTimerId);
    state.autoRefreshTimerId = null;
  }
  const seconds = normalizeAutoRefreshSeconds(state.settings.auto_refresh_seconds);
  if (seconds <= 0) return;

  state.autoRefreshTimerId = window.setInterval(() => {
    if (state.busy || state.refreshInFlight || state.modalOpen || state.dialogOpen) {
      return;
    }
    void refreshStatusSilent();
  }, seconds * 1000);
}

async function refreshStatusSilent() {
  const ep = parseEndpointInput();
  if (!ep) return;
  const gen = ++state.refreshGeneration;
  const target = state.target;
  state.host = ep.host;
  state.refreshInFlight = true;
  try {
    const bundle = await invokeCmd("collect_status", {
      target,
      host: ep.host,
      port: ep.port,
    });
    if (gen !== state.refreshGeneration || state.busy || target !== state.target) {
      return;
    }
    applyStatusBundle(bundle, { logResult: false, updateTimestamp: true });
  } catch {
    // Silent auto-refresh should not spam modal errors.
  } finally {
    state.refreshInFlight = false;
  }
}

// ---------------------------------------------------------------------------
// Core workflows
// ---------------------------------------------------------------------------

function buildSettingsPayload() {
  const ep = parseEndpointInput();
  return {
    host: ep ? ep.host : state.host || "127.0.0.1",
    port: ep ? ep.port : state.settings.port || 7897,
    language: state.settings.language || "auto",
    auto_refresh_seconds: normalizeAutoRefreshSeconds(state.settings.auto_refresh_seconds),
    selected_target: state.target,
    antigravity_force_http1: Boolean(state.settings.antigravity_force_http1),
    antigravity_disable_quic: Boolean(state.settings.antigravity_disable_quic),
    custom_app_paths: {
      gemini: String(state.settings.custom_app_paths?.gemini || ""),
      antigravity: String(state.settings.custom_app_paths?.antigravity || ""),
    },
  };
}

function mergeSettings(incoming) {
  if (!incoming || typeof incoming !== "object") return;
  state.settings = {
    host: String(incoming.host || state.settings.host || "127.0.0.1").trim() || "127.0.0.1",
    port: Number.isInteger(incoming.port) && incoming.port >= 1 && incoming.port <= 65535
      ? incoming.port
      : state.settings.port || 7897,
    language: ["auto", "zh", "en"].includes(String(incoming.language || "").toLowerCase())
      ? String(incoming.language).toLowerCase()
      : "auto",
    auto_refresh_seconds: normalizeAutoRefreshSeconds(incoming.auto_refresh_seconds),
    selected_target: normalizeTarget(incoming.selected_target || state.target),
    antigravity_force_http1:
      typeof incoming.antigravity_force_http1 === "boolean"
        ? incoming.antigravity_force_http1
        : state.settings.antigravity_force_http1,
    antigravity_disable_quic:
      typeof incoming.antigravity_disable_quic === "boolean"
        ? incoming.antigravity_disable_quic
        : state.settings.antigravity_disable_quic,
    custom_app_paths: {
      gemini: String(incoming.custom_app_paths?.gemini || ""),
      antigravity: String(incoming.custom_app_paths?.antigravity || ""),
    },
  };
}

async function persistSettings() {
  const payload = buildSettingsPayload();
  const updated = await invokeCmd("save_settings", { settings: payload });
  mergeSettings(updated || payload);
}

async function runExclusive(work) {
  if (state.busy) return;
  state.refreshGeneration++;
  setBusy(true);
  try {
    await work();
  } catch (err) {
    const msg = formatError(err);
    appendLog(t("logError", { msg }), "error");
    await openModal({
      title: t("modalErrorTitle"),
      tone: "danger",
      message: msg,
      confirmText: t("okBtn"),
      showCancel: false,
    });
  } finally {
    setBusy(false);
  }
}

async function detectAndCollect({ logDetect = true, logStatus = true } = {}) {
  const det = await invokeCmd("detect_port", { target: state.target });
  if (det) {
    state.host = String(det.host || "127.0.0.1").trim() || "127.0.0.1";
    state.detectedHost = state.host;
    const port = Number(det.port) || 7897;
    state.source = String(det.source || "default").toLowerCase();
    state.portText = formatInputEndpoint(state.host, port);
    el.portInput.value = state.portText;
    el.portInput.classList.remove("is-invalid");
    renderPortSource();
    if (logDetect) {
      appendLog(t("logDetect", { port: formatInputEndpoint(state.host, port), source: sourceLabel(state.source) }));
    }
  }

  const ep = parseEndpointInput();
  if (!ep) {
    renderInvalidPortBanner();
    return;
  }

  const bundle = await invokeCmd("collect_status", {
    target: state.target,
    host: ep.host,
    port: ep.port,
  });
  applyStatusBundle(bundle, { logResult: logStatus, updateTimestamp: true });
}

async function refreshCurrentStatus({ logResult = true } = {}) {
  const ep = parseEndpointInput();
  if (!ep) {
    renderInvalidPortBanner();
    return null;
  }
  state.host = ep.host;
  const bundle = await invokeCmd("collect_status", {
    target: state.target,
    host: ep.host,
    port: ep.port,
  });
  applyStatusBundle(bundle, { logResult, updateTimestamp: true });
  return bundle;
}

async function performLaunch(injectProxyOverride = null) {
  const ep = parseEndpointInput();
  if (!ep) {
    renderInvalidPortBanner();
    await openModal({
      title: t("modalErrorTitle"),
      tone: "warn",
      message: t("bannerInvalidPort"),
      confirmText: t("okBtn"),
      showCancel: false,
    });
    return;
  }

  const target = state.target;
  const host = ep.host;
  const port = ep.port;
  state.host = host;
  const name = targetDisplayName(target);

  let injectProxy;
  if (typeof injectProxyOverride === "boolean") {
    injectProxy = injectProxyOverride;
  } else {
    const latest = await invokeCmd("collect_status", { target, host, port });
    applyStatusBundle(latest, { logResult: false, updateTimestamp: true });
    injectProxy = Boolean(latest?.report?.listening && !latest?.report?.tun_on);
  }

  const url = formatProxyUrl(host, port);
  appendLog(
    injectProxy
      ? t("logLaunchProxy", { target: name, url })
      : t("logLaunchDirect", { target: name })
  );

  const res = await invokeCmd("launch_target", {
    target,
    host,
    port,
    injectProxy,
    forceHttp1: Boolean(state.settings.antigravity_force_http1),
    disableQuic: Boolean(state.settings.antigravity_disable_quic),
  });

  if (!res || !res.ok) {
    const msg = res?.message || "unknown error";
    appendLog(t("logLaunchFail", { msg }), "error");
    await openModal({
      title: t("modalErrorTitle"),
      tone: "danger",
      message: msg,
      confirmText: t("okBtn"),
      showCancel: false,
    });
    return;
  }

  appendLog(t("logLaunchOk", { msg: res.message || name }));
  if (injectProxy) {
    state.settings.host = host;
    state.settings.port = port;
  }

  // Give the newly launched app a brief moment to spawn before re-probing.
  await new Promise((r) => window.setTimeout(r, 900));
  const after = await invokeCmd("collect_status", { target, host, port });
  applyStatusBundle(after, { logResult: true, updateTimestamp: true });
}

// ---------------------------------------------------------------------------
// Event handlers
// ---------------------------------------------------------------------------

async function handleTargetSwitch(nextTarget) {
  const target = normalizeTarget(nextTarget);
  if (target === state.target) return;
  if (!state.availableTargets.includes(target)) return;
  if (state.platform === "linux" && target === "gemini") return;

  await runExclusive(async () => {
    state.target = target;
    state.settings.selected_target = target;
    state.resolvedExePath = String(state.targetPaths[target] || "");
    renderTargetSwitcher();
    renderAntigravityOptions();
    renderExePathRow();
    renderLaunchButton();
    setBannerState("loading", t("bannerLoading", { target: targetDisplayName(target) }));

    await persistSettings();
    appendLog(t("logTargetSwitch", { target: targetDisplayName(target) }));
    if (state.source === "manual" && parsePortInput() !== null) {
      await refreshCurrentStatus({ logResult: true });
    } else {
      await detectAndCollect({ logDetect: false, logStatus: true });
    }
  });
}

async function handleDetectClick() {
  await runExclusive(async () => {
    await detectAndCollect({ logDetect: true, logStatus: true });
  });
}

async function handleRefreshClick() {
  await runExclusive(async () => {
    await refreshCurrentStatus({ logResult: true });
  });
}

async function handleApplyClick() {
  const ep = parseEndpointInput();
  if (!ep) {
    renderInvalidPortBanner();
    await openModal({
      title: t("modalErrorTitle"),
      tone: "warn",
      message: t("bannerInvalidPort"),
      confirmText: t("okBtn"),
      showCancel: false,
    });
    return;
  }

  await runExclusive(async () => {
    const target = state.target;
    const host = ep.host;
    const port = ep.port;
    state.host = host;
    const pre = await invokeCmd("collect_status", { target, host, port });
    applyStatusBundle(pre, { logResult: false, updateTimestamp: true });

    if (!pre?.report?.listening) {
      const proceed = await openModal({
        title: t("modalNotListeningTitle"),
        tone: "warn",
        message: t("modalNotListeningMsg", { port }),
        confirmText: t("confirmBtn"),
        cancelText: t("cancelBtn"),
      });
      if (!proceed) return;
    }

    const res = await invokeCmd("apply_config", { target, host, port });
    if (!res || !res.ok) {
      const msg = res?.message || "unknown error";
      appendLog(t("logApplyFail", { msg }), "error");
      await openModal({
        title: t("modalErrorTitle"),
        tone: "danger",
        message: msg,
        confirmText: t("okBtn"),
        showCancel: false,
      });
      await refreshCurrentStatus({ logResult: false });
      return;
    }

    state.settings.host = host;
    state.settings.port = port;
    appendLog(t("logApplyOk", { msg: res.message || formatProxyUrl(host, port) }));

    const post = await invokeCmd("collect_status", { target, host, port });
    const running = Boolean(post?.target_running ?? post?.report?.probe?.running);
    const canInject = Boolean(post?.report?.listening && !post?.report?.tun_on);
    applyStatusBundle(post, { logResult: !(running && canInject), updateTimestamp: true });

    if (running && canInject) {
      const restartConfirmed = await confirmRestartDialog(
        target,
        t("modalAskRestartApplyMsg", { target: targetDisplayName(target) })
      );
      if (restartConfirmed) {
        await performLaunch(true);
      }
    }
  });
}

async function handleRollbackClick() {
  const target = state.target;
  const confirmed = await openModal({
    title: t("modalRollbackTitle"),
    tone: "warn",
    message: target === "gemini" ? t("modalRollbackGemini") : t("modalRollbackAntigravity"),
    confirmText: t("modalRollbackConfirmBtn"),
    cancelText: t("cancelBtn"),
  });
  if (!confirmed) return;

  await runExclusive(async () => {
    const res = await invokeCmd("rollback_config", { target });
    if (!res || !res.ok) {
      const msg = res?.message || "unknown error";
      appendLog(t("logRollbackFail", { msg }), "error");
      await openModal({
        title: t("modalErrorTitle"),
        tone: "danger",
        message: msg,
        confirmText: t("okBtn"),
        showCancel: false,
      });
      await refreshCurrentStatus({ logResult: false });
      return;
    }

    appendLog(t("logRollbackOk", { msg: res.message || targetDisplayName(target) }));

    const post = await refreshCurrentStatus({ logResult: false });
    const running = Boolean(post?.target_running ?? post?.report?.probe?.running);
    if (!running && post) {
      applyStatusBundle(post, { logResult: true, updateTimestamp: false });
    }

    if (running) {
      const restartConfirmed = await confirmRestartDialog(
        target,
        t("modalAskRestartRollbackMsg", { target: targetDisplayName(target) })
      );
      if (restartConfirmed) {
        await performLaunch(false);
      }
    }
  });
}

async function handleLaunchClick() {
  const ep = parseEndpointInput();
  if (!ep) {
    renderInvalidPortBanner();
    await openModal({
      title: t("modalErrorTitle"),
      tone: "warn",
      message: t("bannerInvalidPort"),
      confirmText: t("okBtn"),
      showCancel: false,
    });
    return;
  }

  await runExclusive(async () => {
    const target = state.target;
    const host = ep.host;
    const port = ep.port;
    state.host = host;
    const latest = await invokeCmd("collect_status", { target, host, port });
    applyStatusBundle(latest, { logResult: false, updateTimestamp: true });

    const running = Boolean(latest?.target_running ?? latest?.report?.probe?.running);
    if (running) {
      const confirmed = await confirmRestartDialog(target);
      if (!confirmed) return;
    }

    const injectProxy = Boolean(latest?.report?.listening && !latest?.report?.tun_on);
    await performLaunch(injectProxy);
  });
}

async function handleAutoRefreshChange() {
  const seconds = normalizeAutoRefreshSeconds(el.autoRefreshSelect.value);
  state.settings.auto_refresh_seconds = seconds;
  configureAutoRefreshTimer();
  appendLog(t("logAutoRefresh", { label: autoRefreshOptionLabel(seconds) }));

  try {
    await persistSettings();
  } catch (err) {
    appendLog(t("logError", { msg: formatError(err) }), "error");
  }
}

async function handleLanguageChange() {
  const nextLang = el.langSelect.value;
  state.settings.language = ["auto", "zh", "en"].includes(nextLang) ? nextLang : "auto";
  applyLanguageChrome();

  const label =
    state.settings.language === "zh"
      ? t("langZh")
      : state.settings.language === "en"
        ? t("langEn")
        : t("langAuto");
  appendLog(t("logLanguage", { label }));

  await runExclusive(async () => {
    await persistSettings();
    await refreshCurrentStatus({ logResult: false });
  });
}

async function handleAntigravityOptionChange() {
  state.settings.antigravity_force_http1 = Boolean(el.optForceHttp1.checked);
  state.settings.antigravity_disable_quic = Boolean(el.optDisableQuic.checked);

  try {
    await persistSettings();
    appendLog(
      t("logOptionChanged", {
        target: targetDisplayName("antigravity"),
        http1: state.settings.antigravity_force_http1 ? "ON" : "OFF",
        quic: state.settings.antigravity_disable_quic ? "ON" : "OFF",
      })
    );
  } catch (err) {
    appendLog(t("logError", { msg: formatError(err) }), "error");
  }
}

async function handleBrowseExeClick() {
  await runExclusive(async () => {
    state.dialogOpen = true;
    let picked = null;
    try {
      picked = await invokeCmd("pick_executable_path", { target: state.target });
    } finally {
      state.dialogOpen = false;
    }

    const cleaned = typeof picked === "string" ? picked.trim() : "";
    if (!cleaned) return;

    if (!state.settings.custom_app_paths) {
      state.settings.custom_app_paths = { gemini: "", antigravity: "" };
    }
    state.settings.custom_app_paths[state.target] = cleaned;
    await persistSettings();
    appendLog(t("logExePicked", { target: targetDisplayName(), path: cleaned }));
    await refreshCurrentStatus({ logResult: false });
  });
}

async function handleResetExeClick() {
  await runExclusive(async () => {
    if (!state.settings.custom_app_paths) {
      state.settings.custom_app_paths = { gemini: "", antigravity: "" };
    }
    if (!state.settings.custom_app_paths[state.target]) return;
    state.settings.custom_app_paths[state.target] = "";
    await persistSettings();
    appendLog(t("logExeReset", { target: targetDisplayName() }));
    await refreshCurrentStatus({ logResult: false });
  });
}

function levelTag(level) {
  switch (normalizeLevel(level)) {
    case "ok":
      return "[ OK ]";
    case "warn":
      return "[WARN]";
    case "fail":
      return "[FAIL]";
    default:
      return "[INFO]";
  }
}

function buildDiagnosticsText() {
  const report = state.lastReport;
  if (!report) return "";
  const ver = String(state.version || "0.2.0").replace(/^v/i, "");
  const ep = parseEndpointInput();
  const endpoint = ep
    ? formatEndpoint(ep.host, ep.port)
    : formatEndpoint(state.host, state.settings.port || 7897);
  const lines = [
    `Google AI Proxy Helper v${ver} (${state.platform})`,
    `Target: ${state.target}`,
    `Proxy: ${endpoint} (source: ${state.source})`,
    `App path: ${state.resolvedExePath || "(not found)"}`,
  ];
  for (const item of report.items || []) {
    lines.push(`${levelTag(item.level)} ${item.name}: ${item.detail}`);
  }
  const overall = report.tun_on
    ? "TUN ON"
    : report.ready && report.udp_warning
      ? "READY (UDP WARNING)"
      : report.ready
        ? "READY"
        : "NOT READY";
  lines.push(`Overall: ${overall}`);
  return lines.join("\n");
}

async function writeClipboardText(text) {
  if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
    try {
      await navigator.clipboard.writeText(text);
      return;
    } catch {
      // Fall back to execCommand below for restricted WebView contexts.
    }
  }
  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.style.position = "fixed";
  area.style.opacity = "0";
  area.style.pointerEvents = "none";
  document.body.appendChild(area);
  area.select();
  try {
    const ok = document.execCommand("copy");
    if (!ok) throw new Error("execCommand('copy') returned false");
  } finally {
    document.body.removeChild(area);
  }
}

async function handleCopyDiagnosticsClick() {
  const text = buildDiagnosticsText();
  if (!text) return;
  try {
    await writeClipboardText(text);
    appendLog(t("logCopyDiagOk"));
    if (state.copyFeedbackTimerId !== null) {
      window.clearTimeout(state.copyFeedbackTimerId);
    }
    el.btnCopyDiag.textContent = t("copiedBtn");
    state.copyFeedbackTimerId = window.setTimeout(() => {
      state.copyFeedbackTimerId = null;
      el.btnCopyDiag.textContent = t("copyDiagBtn");
    }, 1800);
  } catch (err) {
    appendLog(t("logCopyDiagFail", { msg: formatError(err) }), "error");
  }
}

function handlePortInput() {
  state.portText = el.portInput.value;
  state.source = "manual";
  const ep = parseEndpointInput();
  if (ep) {
    state.host = ep.host;
    el.portInput.classList.remove("is-invalid");
  } else {
    el.portInput.classList.add("is-invalid");
  }
  renderPortSource();
}

// ---------------------------------------------------------------------------
// Wire DOM listeners & bootstrap
// ---------------------------------------------------------------------------

function bindEvents() {
  el.targetBtnGemini.addEventListener("click", () => void handleTargetSwitch("gemini"));
  el.targetBtnAntigravity.addEventListener("click", () => void handleTargetSwitch("antigravity"));
  el.autoRefreshSelect.addEventListener("change", () => void handleAutoRefreshChange());
  el.btnCopyDiag.addEventListener("click", () => void handleCopyDiagnosticsClick());
  el.portInput.addEventListener("input", handlePortInput);
  el.portInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !state.busy) {
      e.preventDefault();
      void handleRefreshClick();
    }
  });
  el.btnDetect.addEventListener("click", () => void handleDetectClick());
  el.optForceHttp1.addEventListener("change", () => void handleAntigravityOptionChange());
  el.optDisableQuic.addEventListener("change", () => void handleAntigravityOptionChange());
  el.btnResetExe.addEventListener("click", () => void handleResetExeClick());
  el.btnBrowseExe.addEventListener("click", () => void handleBrowseExeClick());
  el.btnApply.addEventListener("click", () => void handleApplyClick());
  el.btnRollback.addEventListener("click", () => void handleRollbackClick());
  el.btnRefresh.addEventListener("click", () => void handleRefreshClick());
  el.btnLaunch.addEventListener("click", () => void handleLaunchClick());
  el.langSelect.addEventListener("change", () => void handleLanguageChange());

  el.modalCancel.addEventListener("click", () => closeModal(false));
  el.modalConfirm.addEventListener("click", () => closeModal(true));
  el.modalBackdrop.addEventListener("click", (e) => {
    if (e.target === el.modalBackdrop && !el.modalCancel.hidden) {
      closeModal(false);
    }
  });

  document.addEventListener("keydown", (e) => {
    if (!state.modalOpen) return;
    if (e.key === "Escape") {
      e.preventDefault();
      closeModal(false);
      return;
    }
    if (e.key === "Tab") {
      const focusables = [el.modalCancel, el.modalConfirm].filter((btn) => !btn.hidden);
      if (focusables.length === 0) return;
      const idx = focusables.indexOf(document.activeElement);
      e.preventDefault();
      const nextIdx = e.shiftKey
        ? (idx <= 0 ? focusables.length - 1 : idx - 1)
        : (idx + 1) % focusables.length;
      focusables[nextIdx].focus();
    }
  });
}

async function bootstrap() {
  bindEvents();
  applyLanguageChrome();

  if (!getTauriInvoke()) {
    setBannerState("fail", t("bannerNoTauri"));
    renderChecklist([]);
    appendLog(t("bannerNoTauri"), "error");
    return;
  }

  await runExclusive(async () => {
    const boot = await invokeCmd("get_bootstrap_state");
    if (boot && typeof boot === "object") {
      state.version = String(boot.version || "0.2.0");
      state.platform = normalizePlatform(boot.platform);
      state.dataDir = String(boot.data_dir || "");

      const rawTargets = Array.isArray(boot.available_targets)
        ? boot.available_targets.map(normalizeTarget)
        : state.platform === "linux"
          ? ["antigravity"]
          : ["gemini", "antigravity"];
      state.availableTargets =
        state.platform === "linux"
          ? rawTargets.filter((x) => x !== "gemini")
          : rawTargets;
      if (state.availableTargets.length === 0) {
        state.availableTargets = ["antigravity"];
      }

      mergeSettings(boot.settings);

      if (boot.target_paths && typeof boot.target_paths === "object") {
        state.targetPaths = {
          gemini: String(boot.target_paths.gemini || ""),
          antigravity: String(boot.target_paths.antigravity || ""),
        };
      }

      const preferred = normalizeTarget(state.settings.selected_target);
      state.target = state.availableTargets.includes(preferred)
        ? preferred
        : state.availableTargets[0];
      state.settings.selected_target = state.target;

      state.host = state.settings.host || "127.0.0.1";
      state.detectedHost = state.host;
      state.portText = formatInputEndpoint(state.host, state.settings.port || 7897);
      el.portInput.value = state.portText;
      state.resolvedExePath = String(state.targetPaths[state.target] || "");
    }

    applyLanguageChrome();
    configureAutoRefreshTimer();
    appendLog(
      t("logBoot", {
        platform: state.platform,
        target: targetDisplayName(state.target),
      })
    );

    await detectAndCollect({ logDetect: true, logStatus: true });
  });
}

document.addEventListener("DOMContentLoaded", () => {
  void bootstrap();
});

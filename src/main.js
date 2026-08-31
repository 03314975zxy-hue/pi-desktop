const root = document.documentElement;
const statusText = document.querySelector("#status-text");
const checkEyebrow = document.querySelector("#check-eyebrow");
const checkTitle = document.querySelector("#check-title");
const checkMessage = document.querySelector("#check-message");
const componentList = document.querySelector("#component-list");
const updateCheckMessage = document.querySelector("#update-check-message");
const commandPanel = document.querySelector("#command-panel");
const commandList = document.querySelector("#command-list");
const copyCommandsButton = document.querySelector("#copy-commands");
const maintenanceStatus = document.querySelector("#maintenance-status");
const installButton = document.querySelector("#install-button");
const continueButton = document.querySelector("#continue-button");
const errorTitle = document.querySelector("#error-title");
const errorDetails = document.querySelector("#error-details");

const componentStates = Object.freeze({
  ready: { label: "已就绪", className: "ready" },
  updateAvailable: { label: "可更新", className: "update" },
  missing: { label: "未安装", className: "missing" },
  blocked: { label: "需处理", className: "blocked" },
});

let commandsToCopy = "";
let actionPending = false;

function setStatus(message) {
  if (typeof message !== "string" || message.length === 0) return;
  statusText.textContent = message;
  if (root.dataset.state === "check" && actionPending) {
    maintenanceStatus.textContent = message;
    maintenanceStatus.hidden = false;
  }
}

function createComponentRow(component) {
  const state = componentStates[component?.state] || componentStates.blocked;
  const row = document.createElement("article");
  row.className = `component component--${state.className}`;

  const identity = document.createElement("div");
  identity.className = "component__identity";

  const mark = document.createElement("span");
  mark.className = "component__mark";
  mark.textContent = component?.label?.slice(0, 1) || "?";

  const copy = document.createElement("div");
  const name = document.createElement("h2");
  name.textContent = component?.label || "未知组件";
  const detail = document.createElement("p");
  detail.textContent = component?.detail || "没有状态信息";
  copy.append(name, detail);
  identity.append(mark, copy);

  const badge = document.createElement("span");
  badge.className = "component__badge";
  badge.textContent = state.label;

  row.append(identity, badge);
  return row;
}

function createCommandRow(item) {
  const row = document.createElement("div");
  row.className = "command";

  const label = document.createElement("span");
  label.textContent = item?.label || "命令";
  const code = document.createElement("code");
  code.textContent = item?.command || "";

  row.append(label, code);
  return row;
}

function showEnvironment(report) {
  if (!report || typeof report !== "object") return;

  root.dataset.state = "check";
  checkEyebrow.textContent = report.firstRun
    ? "FIRST RUN / SYSTEM CHECK"
    : "VERSION / SYSTEM CHECK";
  checkTitle.textContent = report.title || "环境检查完成";
  checkMessage.textContent = report.message || "";
  updateCheckMessage.textContent = report.updateCheckMessage || "";

  componentList.replaceChildren(
    ...(Array.isArray(report.components)
      ? report.components.map(createComponentRow)
      : []),
  );

  const commands = Array.isArray(report.commands) ? report.commands : [];
  commandList.replaceChildren(...commands.map(createCommandRow));
  commandsToCopy = commands
    .map((item) => item?.command)
    .filter((command) => typeof command === "string" && command.length > 0)
    .join("\r\n");
  commandPanel.hidden = commandsToCopy.length === 0;

  actionPending = false;
  maintenanceStatus.hidden = true;
  maintenanceStatus.textContent = "";

  installButton.disabled = false;
  installButton.hidden = !report.maintenanceAvailable;
  installButton.textContent = report.maintenanceLabel || "安装或更新组件";

  continueButton.disabled = false;
  continueButton.hidden = !report.canContinue;
  continueButton.textContent = report.continueLabel || "进入工作台";

  const focusTarget = installButton.hidden ? continueButton : installButton;
  if (!focusTarget.hidden) {
    window.setTimeout(() => focusTarget.focus(), 80);
  }
}

async function copyCommands() {
  if (!commandsToCopy) return;
  try {
    await navigator.clipboard.writeText(commandsToCopy);
  } catch {
    const textarea = document.createElement("textarea");
    textarea.value = commandsToCopy;
    textarea.setAttribute("readonly", "");
    textarea.className = "clipboard-fallback";
    document.body.append(textarea);
    textarea.select();
    document.execCommand("copy");
    textarea.remove();
  }

  copyCommandsButton.textContent = "已复制";
  window.setTimeout(() => {
    copyCommandsButton.textContent = "复制全部";
  }, 1600);
}

function showError(message, details) {
  actionPending = false;
  root.dataset.state = "error";
  errorTitle.textContent = message || "Pi Desktop 没有成功启动";
  errorDetails.textContent = details || "请退出后重新打开 Pi Desktop。";
}

function normalizeInvokeError(error) {
  const message = error instanceof Error ? error.message : String(error);
  return message.slice(0, 400);
}

async function invokeUserAction(command, pendingMessage) {
  if (actionPending) return;

  actionPending = true;
  installButton.disabled = true;
  continueButton.disabled = true;
  maintenanceStatus.textContent = pendingMessage;
  maintenanceStatus.hidden = false;

  try {
    const invoke = window.__TAURI__?.core?.invoke;
    if (typeof invoke !== "function") {
      throw new Error("桌面接口尚未就绪，请重新打开 Pi Desktop。");
    }
    await invoke(command);
  } catch (error) {
    actionPending = false;
    installButton.disabled = false;
    continueButton.disabled = false;
    maintenanceStatus.textContent = normalizeInvokeError(error);
  }
}

copyCommandsButton.addEventListener("click", () => {
  void copyCommands();
});

installButton.addEventListener("click", () => {
  void invokeUserAction("install_components", "正在准备安装或更新组件…");
});

continueButton.addEventListener("click", () => {
  void invokeUserAction("continue_to_workspace", "正在启动本地工作台…");
});

window.piDesktop = Object.freeze({ setStatus, showEnvironment, showError });

if (typeof window.__piDesktopPendingStatus === "string") {
  setStatus(window.__piDesktopPendingStatus);
  delete window.__piDesktopPendingStatus;
}

if (window.__piDesktopPendingEnvironment) {
  showEnvironment(window.__piDesktopPendingEnvironment);
  delete window.__piDesktopPendingEnvironment;
}

if (Array.isArray(window.__piDesktopPendingError)) {
  showError(...window.__piDesktopPendingError);
  delete window.__piDesktopPendingError;
}

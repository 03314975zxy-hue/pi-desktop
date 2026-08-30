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
const continueButton = document.querySelector("#continue-button");
const errorTitle = document.querySelector("#error-title");
const errorDetails = document.querySelector("#error-details");

const componentStates = Object.freeze({
  ready: { label: "已就绪", className: "ready" },
  updateAvailable: { label: "可更新", className: "update" },
  missing: { label: "未安装", className: "missing" },
  blocked: { label: "需处理", className: "blocked" },
});

let workspaceUrl = null;
let commandsToCopy = "";

function setStatus(message) {
  if (typeof message !== "string" || message.length === 0) return;
  statusText.textContent = message;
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

  workspaceUrl = validateWorkspaceUrl(report.serverUrl);
  continueButton.hidden = !report.canContinue || !workspaceUrl;
  continueButton.textContent = report.continueLabel || "进入工作台";
  if (!continueButton.hidden) {
    window.setTimeout(() => continueButton.focus(), 80);
  }
}

function validateWorkspaceUrl(value) {
  if (typeof value !== "string") return null;
  try {
    const url = new URL(value);
    const port = Number(url.port);
    const safe =
      url.protocol === "http:" &&
      url.hostname === "127.0.0.1" &&
      Number.isInteger(port) &&
      port > 0 &&
      port <= 65535 &&
      url.username === "" &&
      url.password === "" &&
      url.pathname === "/" &&
      url.search === "" &&
      url.hash === "";
    return safe ? url.href : null;
  } catch {
    return null;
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
  root.dataset.state = "error";
  errorTitle.textContent = message || "Pi Desktop 没有成功启动";
  errorDetails.textContent = details || "请退出后重新打开 Pi Desktop。";
}

copyCommandsButton.addEventListener("click", () => {
  void copyCommands();
});

continueButton.addEventListener("click", () => {
  if (workspaceUrl) window.location.replace(workspaceUrl);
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

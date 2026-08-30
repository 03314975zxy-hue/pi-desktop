(() => {
  "use strict";

  const PATCH_VERSION = 1;
  const previous = window.__piDesktopChinesePatch;
  if (previous?.version === PATCH_VERSION) {
    previous.refresh();
    return;
  }

  const textTranslations = new Map([
    ["Model error", "模型错误"],
    ["Model scope warning", "模型范围警告"],
    ["Model scope warnings", "模型范围警告"],
    ["Input history", "输入历史"],
    ["Interrupt the current run and inject this message now", "立即中断当前运行并注入此消息"],
    ["Queue this message after the agent finishes", "在 Agent 完成后将此消息加入队列"],
    ["Locate assistant message", "定位助手消息"],
    ["Loading files...", "正在加载文件..."],
    ["Loading files…", "正在加载文件…"],
    ["No plugins configured", "未配置插件"],
    ["No skills found", "未找到技能"],
    ["Examples", "示例"],
    ["OpenAI / Anthropic compatible", "兼容 OpenAI / Anthropic"],
    ["Custom agent", "自定义 Agent"],
    ["Select model", "选择模型"],
    ["No models", "没有模型"],
    ["Switching model", "正在切换模型"],
    ["Change model", "更改模型"],
    ["No available models", "没有可用模型"],
    ["Connection lost", "连接已断开"],
    ["Verifying…", "正在验证…"],
    ["Verifying...", "正在验证..."],
    ["Network error", "网络错误"],
    ["Continuing…", "正在继续…"],
    ["Continuing...", "正在继续..."],
    ["Already connected. You can re-login or disconnect.", "已连接。你可以重新登录或断开连接。"],
    ["Complete sign-in in the browser, then copy the redirect URL from the address bar and paste it below.", "在浏览器中完成登录，然后复制地址栏中的重定向 URL 并粘贴到下方。"],
    ["If the browser window did not open,", "如果浏览器窗口没有打开，"],
    ["click here to open the login page", "点击这里打开登录页面"],
    ["Open the verification page and enter this code:", "打开验证页面并输入以下代码："],
    ["API key is stored. Enter a new key below to replace it, or disconnect to remove it.", "API Key 已保存。在下方输入新密钥可进行替换，或点击“断开连接”将其移除。"],
    ["Prefix with ! to run a shell command, or use an env var name", "以 ! 开头可运行 Shell 命令，也可以填写环境变量名"],
    ["Added to every request from this provider (e.g. User-Agent). Useful for gateways with bot detection.", "添加到此 Provider 的每个请求中（例如 User-Agent），适用于带机器人检测的网关。"],
    ["Show extension message", "显示扩展消息"],
    ["bash (local)", "bash（本地）"],
    ["view full output", "查看完整输出"],
    ["loading…", "加载中…"],
    ["loading...", "加载中..."],
    ["Failed to read image", "读取图片失败"],
    ["Failed to load image", "图片加载失败"],
    ["Failed to load audio", "音频加载失败"],
    ["DOCX too large for preview (>10MB)", "DOCX 文件过大，无法预览（>10 MB）"],
    ["Invalid Mermaid diagram", "Mermaid 图表无效"],
    ["Search failed", "搜索失败"],
    ["Network error while uploading files", "上传文件时发生网络错误"],
    ["Upload cancelled", "上传已取消"],
    ["Invalid thinking response", "思考响应无效"],
  ]);

  const attributeTranslations = new Map([
    ["Change model", "更改模型"],
    ["Switching model", "正在切换模型"],
    ["No available models", "没有可用模型"],
    ["Select model", "选择模型"],
    ["Input history", "输入历史"],
    ["Interrupt the current run and inject this message now", "立即中断当前运行并注入此消息"],
    ["Queue this message after the agent finishes", "在 Agent 完成后将此消息加入队列"],
    ["Locate assistant message", "定位助手消息"],
    ["Display name", "显示名称"],
    ["Enter value…", "输入内容…"],
    ["Enter value...", "输入内容..."],
    ["Enter new key to replace…", "输入新密钥以替换…"],
    ["Enter new key to replace...", "输入新密钥以替换..."],
    ["ENV_VAR_NAME, !shell-command, or literal key", "环境变量名、!Shell 命令或直接填写密钥"],
    ["value", "值"],
  ]);

  const configFieldTranslations = new Map([
    ["Source", "来源"],
    ["Version", "版本"],
    ["Name", "名称"],
    ["Description", "描述"],
  ]);

  const configScopeTranslations = new Map([
    ["global", "全局"],
    ["project", "项目"],
    ["path", "路径"],
    ["workspace", "工作区"],
    ["built-in", "内置"],
    ["unknown", "未知"],
  ]);

  const reasoningLevelTranslations = new Map([
    ["auto", "自动"],
    ["off", "关闭"],
    ["minimal", "最低"],
    ["low", "低"],
    ["medium", "中"],
    ["high", "高"],
    ["xhigh", "超高"],
    ["max", "最高"],
  ]);

  const toolPresetTranslations = new Map([
    ["none", "无工具"],
    ["read-only", "只读"],
    ["default", "默认"],
    ["full", "全部"],
  ]);

  const protectedSelector = [
    "pre",
    "code",
    "textarea",
    "input",
    "select",
    "option",
    ".markdown-body",
    ".file-source-view",
    ".skill-name-value",
    ".skill-description",
    ".skill-source-link",
    ".config-sidebar-text",
    ".config-detail-path",
    ".config-panel-subtitle",
  ].join(",");

  const uiSelector = [
    "button",
    "label",
    "[role='button']",
    "[role='option']",
    "[role='listbox']",
    "[role='dialog']",
    "[role='alert']",
    ".config-panel-root",
    ".model-selector",
    ".config-field-label",
    ".config-scope-tag",
  ].join(",");

  const textRecords = new Map();
  const attributeRecords = new Map();
  let mutationCount = 0;

  function simplifiedChineseIsActive() {
    return document.documentElement.lang.toLowerCase() === "zh-cn";
  }

  function preserveWhitespace(value, translatedCore) {
    const match = value.match(/^(\s*)(.*?)(\s*)$/s);
    return match ? `${match[1]}${translatedCore}${match[3]}` : translatedCore;
  }

  function translateConfigDynamic(core) {
    let translated = core
      .replace(/(\d+)\s+ext\b/g, "$1 个扩展")
      .replace(/(\d+)\s+skills\b/g, "$1 个技能")
      .replace(/(\d+)\s+prompts\b/g, "$1 个提示词")
      .replace(/(\d+)\s+themes\b/g, "$1 个主题");

    let match = translated.match(/^(\d+) models$/);
    if (match) return `${match[1]} 个模型`;
    match = translated.match(/^Connect your (.+) account\.$/);
    if (match) return `连接你的 ${match[1]} 账户。`;
    match = translated.match(/^Enter your (.+) API key to enable (\d+) models?\.$/);
    if (match) return `输入 ${match[1]} API Key 以启用 ${match[2]} 个模型。`;
    match = translated.match(/^Expires in (\d+) minutes\.$/);
    if (match) return `将在 ${match[1]} 分钟后过期。`;
    match = translated.match(/^Server error (\d+)$/);
    if (match) return `服务器错误 ${match[1]}`;
    return translated;
  }

  function contextualTranslation(core, parent) {
    const direct = textTranslations.get(core);
    if (direct !== undefined && parent.closest(uiSelector) && !parent.closest(protectedSelector)) {
      return direct;
    }

    if (parent.matches(".config-field-label")) {
      return configFieldTranslations.get(core) ?? core;
    }

    const inConfig = parent.closest(".config-panel-root");
    if (inConfig && !parent.closest(protectedSelector)) {
      if (core === "Examples") return "示例";
      if (core === "No plugins configured") return "未配置插件";
      if (core === "OpenAI / Anthropic compatible") return "兼容 OpenAI / Anthropic";

      const scopeTarget = parent.matches(".config-scope-tag")
        || parent.closest("button:not(.config-sidebar-item)");
      if (scopeTarget) {
        const scope = configScopeTranslations.get(core);
        if (scope !== undefined) return scope;
      }

      const dynamic = translateConfigDynamic(core);
      if (dynamic !== core) return dynamic;
    }

    if (parent.closest(".model-selector")) {
      if (core === "Default") return "默认";
      if (core === "No available models") return "没有可用模型";
      if (core === "Select model") return "选择模型";
      if (core === "No models") return "没有模型";
    }

    const button = parent.closest("button");
    const ariaLabel = button?.getAttribute("aria-label");
    if (ariaLabel === "更改推理级别" || ariaLabel === "Change reasoning level") {
      return reasoningLevelTranslations.get(core) ?? core;
    }
    if (ariaLabel === "更改工具预设" || ariaLabel === "Change tool preset") {
      return toolPresetTranslations.get(core) ?? core;
    }

    return core;
  }

  function translateTextNode(node) {
    if (!(node instanceof Text)) return;
    const parent = node.parentElement;
    if (!parent || !node.nodeValue) return;

    const existing = textRecords.get(node);
    if (existing) {
      if (node.nodeValue === existing.translated) return;
      textRecords.delete(node);
    }

    const original = node.nodeValue;
    const core = original.trim();
    if (!core) return;
    const translatedCore = contextualTranslation(core, parent);
    if (translatedCore === core) return;

    const translated = preserveWhitespace(original, translatedCore);
    textRecords.set(node, { original, translated });
    node.nodeValue = translated;
  }

  function translateAttribute(element, name) {
    const value = element.getAttribute(name);
    if (!value) return;

    let records = attributeRecords.get(element);
    const existing = records?.get(name);
    if (existing) {
      if (value === existing.translated) return;
      records.delete(name);
    }

    let translated = attributeTranslations.get(value) ?? value;
    const reasoningMatch = value.match(/^(?:更改推理级别：?|Change reasoning level:)\s*(\S+)$/);
    if (reasoningMatch) {
      const level = reasoningLevelTranslations.get(reasoningMatch[1]);
      if (level) translated = `更改推理级别：${level}`;
    }
    const presetMatch = value.match(/^(?:更改工具预设：?|更改工具预设:|Change tool preset:)\s*(\S+)$/);
    if (presetMatch) {
      const preset = toolPresetTranslations.get(presetMatch[1]);
      if (preset) translated = `更改工具预设：${preset}`;
    }
    if (translated === value) return;

    if (!records) {
      records = new Map();
      attributeRecords.set(element, records);
    }
    records.set(name, { original: value, translated });
    element.setAttribute(name, translated);
  }

  function translateElement(element) {
    if (!(element instanceof Element)) return;
    for (const name of ["title", "aria-label", "placeholder"]) {
      translateAttribute(element, name);
    }
    for (const child of element.querySelectorAll("[title], [aria-label], [placeholder]")) {
      for (const name of ["title", "aria-label", "placeholder"]) {
        translateAttribute(child, name);
      }
    }

    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    let textNode;
    while ((textNode = walker.nextNode())) translateTextNode(textNode);
  }

  function restore() {
    for (const [node, record] of textRecords) {
      if (node.isConnected && node.nodeValue === record.translated) node.nodeValue = record.original;
    }
    textRecords.clear();

    for (const [element, records] of attributeRecords) {
      if (!element.isConnected) continue;
      for (const [name, record] of records) {
        if (element.getAttribute(name) === record.translated) {
          element.setAttribute(name, record.original);
        }
      }
    }
    attributeRecords.clear();
  }

  function refresh() {
    if (!simplifiedChineseIsActive()) {
      restore();
      return;
    }
    translateElement(document.documentElement);

    for (const node of textRecords.keys()) {
      if (!node.isConnected) textRecords.delete(node);
    }
    for (const element of attributeRecords.keys()) {
      if (!element.isConnected) attributeRecords.delete(element);
    }
  }

  const observer = new MutationObserver((mutations) => {
    const localeChanged = mutations.some((mutation) =>
      mutation.type === "attributes"
      && mutation.target === document.documentElement
      && mutation.attributeName === "lang"
    );
    if (localeChanged) {
      refresh();
      return;
    }
    if (!simplifiedChineseIsActive()) return;

    for (const mutation of mutations) {
      if (mutation.type === "characterData") {
        translateTextNode(mutation.target);
      } else if (mutation.type === "attributes" && mutation.target instanceof Element) {
        translateAttribute(mutation.target, mutation.attributeName);
      } else if (mutation.type === "childList") {
        for (const node of mutation.addedNodes) {
          if (node instanceof Text) translateTextNode(node);
          else if (node instanceof Element) translateElement(node);
        }
      }
    }

    mutationCount += mutations.length;
    if (mutationCount >= 500) {
      mutationCount = 0;
      for (const node of textRecords.keys()) {
        if (!node.isConnected) textRecords.delete(node);
      }
      for (const element of attributeRecords.keys()) {
        if (!element.isConnected) attributeRecords.delete(element);
      }
    }
  });
  observer.observe(document.documentElement, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: ["lang", "title", "aria-label", "placeholder"],
  });

  window.__piDesktopChinesePatch = Object.freeze({
    version: PATCH_VERSION,
    refresh,
  });
  refresh();
})();

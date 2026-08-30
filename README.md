# Pi Desktop

把本机已安装的 [Pi Web](https://github.com/agegr/pi-web) 放进独立的 Windows 桌面窗口。双击 `Pi Desktop.exe` 后，启动器会：

- 首次启动检查 Node.js、终端版 Pi 与 Pi Web 是否已部署
- 通过 npm 官方 HTTPS 注册表检查 Pi 与 Pi Web 最新版本
- 每 24 小时复用或刷新一次更新检查结果
- 全部组件均已就绪且没有可用更新时自动进入工作台
- 发现缺失组件或更新时显示版本、建议命令和“复制全部”按钮
- 仅在桌面窗口中补齐 Pi Web 简体中文界面的遗漏文本
- 仅在 `127.0.0.1` 上启动 Pi Web
- 与终端版 Pi 共用 `~/.pi/agent` 中的模型、凭据和会话
- 关闭窗口时结束 Pi Web 的完整进程树

更新检查只提供状态和官方命令，不会在用户不知情时修改全局 npm 包。选择“稍后更新，进入工作台”可以继续使用当前版本。

## 桌面端中文补丁

桌面壳会在 Pi Web 选择“简体中文”时补齐仍为英文的界面文本，包括模型选择器、技能与插件详情、登录提示、聊天控制提示和常见加载/错误状态。技术名词、模型名、Provider 名、技能内容、文件名、命令、路径以及用户和模型消息不会被翻译。

该补丁只注入由 Pi Desktop 启动的本机 Pi Web 端口，不会修改全局安装目录，也不会影响浏览器中单独运行的 Pi Web。切换到英文或繁体中文时会恢复 Pi Web 原始文本。

## 直接使用

当前机器需要：

- Windows 10/11 与 Microsoft Edge WebView2 Runtime
- Node.js 22.19.0 或更高版本
- 全局安装 Pi Web：`npm install -g @agegr/pi-web@latest`

终端版 Pi 会在首次启动时单独检查；如果缺失，界面会给出：

```powershell
npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest
```

然后双击项目根目录中的 `Pi Desktop.exe`。检查全部通过且没有可用更新时会直接进入工作台，无需再次点击；检查状态保存在 Windows 应用配置目录的 `local.pi.desktop/state.json`。

如果启动失败，界面会显示原因。日志位于 Windows 应用日志目录中，错误界面会给出完整路径。

## 更新方式

发现更新时，桌面版会显示以下对应命令：

```powershell
pi update
npm install -g @agegr/pi-web@latest
```

执行完成后关闭并重新打开 Pi Desktop，无需重新制作 EXE。只有桌面壳本身发生变化时才需要重新构建。

## 重新构建 EXE

```powershell
npm run build:exe
```

脚本会安装构建依赖、生成 release 版本，并把最终文件复制为项目根目录的 `Pi Desktop.exe`。

开发运行：

```powershell
npm install --include=dev
npm run dev
```

生成 NSIS 安装包：

```powershell
npm run build
```

## 可选路径覆盖

在非标准安装环境中可设置：

- `PI_DESKTOP_NODE`：`node.exe` 的完整路径
- `PI_DESKTOP_PI_DIR`：`@earendil-works/pi-coding-agent` 包根目录
- `PI_DESKTOP_PI_WEB_DIR`：`@agegr/pi-web` 包根目录

路径会作为独立进程参数使用，不经过命令行 Shell。

## 安全边界

Pi Web 能读取项目文件并执行智能体工具，因此启动器强制绑定到本机回环地址，不开放局域网访问。远程版本只从硬编码的 `https://registry.npmjs.org/` 查询，包名和命令参数不接受网页输入。启动页不暴露自定义 Tauri 命令；所有安装或更新命令只会复制为文本。Pi Web 子进程由 Windows Job Object 管理，桌面窗口退出或异常结束时会一并清理。

## 许可

启动器采用 MIT License。Pi Web 及图标的许可信息见 `THIRD_PARTY_NOTICES.md`。

# Pi Desktop

[English](README.md) | **简体中文**

一个基于 [Pi Web](https://github.com/agegr/pi-web) 的非官方轻量 Windows 桌面程序。

Pi Desktop 不将 Pi Web 打包进安装程序，而是检测并启动本机全局安装的 Pi Web；缺失或有更新时会提供相应的安装或更新命令。

## 下载

从 [GitHub Releases](https://github.com/zxy-labs/pi-desktop/releases/latest) 下载最新的 Windows x64 安装包。

安装包目前尚未签名，Windows SmartScreen 可能显示“未知发布者”提示。

## 功能

- 启动时检查 Node.js、Pi、Pi Web 及可用更新
- 本机环境正常时自动进入工作台
- 共用 Pi 的模型、凭据、配置和会话
- Pi Web 仅绑定到 `127.0.0.1`
- 关闭窗口时清理 Pi Web 进程树

## 环境要求

- Windows 10 或 11（x64）
- Microsoft Edge WebView2 Runtime
- Node.js 22.19.0 或更高版本
- Pi Web：

```powershell
npm install -g @agegr/pi-web@latest
```

Pi CLI 为可选组件：

```powershell
npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest
```

## 构建

```powershell
npm install
npm run build       # NSIS 安装包
npm run build:exe   # 便携 EXE
```

## 许可

采用 MIT License。Pi Web 仍遵循其自身许可，详情见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

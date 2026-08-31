# Pi Desktop

**English** | [简体中文](README.zh-CN.md)

An unofficial, lightweight Windows desktop wrapper for [Pi Web](https://github.com/agegr/pi-web).

Pi Desktop does not bundle Pi Web. It detects and launches the globally installed package, checks for updates, and provides install or update commands when action is needed.

## Download

Download the latest Windows x64 installer from [GitHub Releases](https://github.com/zxy-labs/pi-desktop/releases/latest).

The installer is currently unsigned, so Windows SmartScreen may show an unknown publisher warning.

## Features

- Checks Node.js, Pi, Pi Web, and available updates at startup
- Opens automatically when the local environment is ready
- Shares Pi models, credentials, configuration, and sessions
- Binds Pi Web to `127.0.0.1` only
- Stops the Pi Web process tree when the window closes

## Requirements

- Windows 10 or 11 (x64)
- Microsoft Edge WebView2 Runtime
- Node.js 22.19.0 or newer
- Pi Web:

```powershell
npm install -g @agegr/pi-web@latest
```

The Pi CLI is optional:

```powershell
npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest
```

## Build

```powershell
npm install
npm run build       # NSIS installer
npm run build:exe   # Portable EXE
```

## License

MIT. Pi Web remains subject to its own license; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

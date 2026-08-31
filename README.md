# Pi Desktop

**English** | [简体中文](README.zh-CN.md)

An unofficial, lightweight Windows desktop wrapper for [Pi Web](https://github.com/agegr/pi-web).

Pi Desktop does not bundle Pi Web. It detects missing or outdated local components and asks for confirmation before installing or updating them.

## Download

Download the latest Windows x64 installer from [GitHub Releases](https://github.com/zxy-labs/pi-desktop/releases/latest).

The installer is currently unsigned, so Windows SmartScreen may show an unknown publisher warning.

## Features

- Checks Node.js, Pi, Pi Web, and available updates at startup
- Offers one-click installation and updates after user confirmation
- Opens automatically when the local environment is ready
- Shares Pi models, credentials, configuration, and sessions
- Binds Pi Web to `127.0.0.1` only
- Stops the Pi Web process tree when the window closes

## Requirements

- Windows 10 or 11 (x64)
- Microsoft Edge WebView2 Runtime
- Internet access
- Windows Package Manager (`winget`) when Node.js is missing

## Build

```powershell
npm install
npm run build       # NSIS installer
npm run build:exe   # Portable EXE
```

## License

MIT. Pi Web remains subject to its own license; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

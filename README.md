# Swidex

在 Codex 的 ChatGPT 官方账号和 API 中转站之间切换。支持免登录启用中转、管理多个站点、同步模型列表，以及诊断和备份本地配置。

[下载安装包](https://github.com/Muggle-akko/swidex/releases) · [更新日志](CHANGELOG.md)

## 安装

| 平台 | 安装包 | 系统要求 |
| --- | --- | --- |
| macOS | Apple Silicon `.dmg` | 系统钥匙串。安装包使用临时签名，未经过 Apple 公证。 |
| Windows | x64 `-setup.exe` | Windows 10／11 和 WebView2。安装包附带凭据读取助手。 |
| Linux | x64 `.AppImage` 或 `.deb` | 构建和测试基线为 Ubuntu 24.04。桌面会话需启用并解锁 Secret Service（例如 GNOME Keyring）。系统需提供 `curl` 和 `secret-tool`。 |

Linux 的 `secret-tool` 在 Debian／Ubuntu 由 `libsecret-tools` 提供，在 Arch 由 `libsecret` 提供。AppImage 如无法挂载，可使用 `--appimage-extract-and-run` 启动。

## 使用

1. 安装支持供应商 `auth.command` 的新版 Codex。使用官方模式时需要登录 ChatGPT，使用中转站可以跳过登录。
2. 在 Swidex 添加站点，填写 Base URL 和 API Key，保存后点击「启用」。站点需要提供 `/v1/models` 和 `/v1/responses`，以及至少一个能匹配公开或本地元数据的对话模型。
3. 打开或重启 Codex。如果系统提示读取凭据，请授权。API Key 保存在系统凭据库。
4. 模型库可在 Swidex 自动或手动检查更新。重新启用站点后，重启 Codex 以加载更新后的列表。

切换时会备份 Codex 配置。切回官方模式会恢复原有模型目录，保留现有登录凭据。会话历史可以单独备份，或在确认后迁移。macOS 和 Linux 提供旧版 Codex 的环境变量兼容选项，开启后会额外将 API Key 明文保存到 Shell 启动文件。Linux 切回官方时只清除本版写入的 Shell 区块，旧脚本或系统级设置可通过诊断面板检查。

## 从源码构建

安装 Node.js 和 Rust，并按 [Tauri 环境要求](https://v2.tauri.app/start/prerequisites/) 准备所在平台的依赖。Windows 在打包或运行后端测试前，先从仓库根目录执行 `pwsh -File scripts/prepare-windows.ps1`。

```sh
npm ci
npm run build
npm run test:rust
npm run tauri -- build
```

三端原生构建和隔离测试由 [GitHub Actions](https://github.com/Muggle-akko/swidex/actions/workflows/desktop.yml) 执行。公开模型数据来源见[模型库说明](src-tauri/model-data/README.md)。

# Aries

[![CI](https://github.com/ltoddy/aries/actions/workflows/ci.yml/badge.svg)](https://github.com/ltoddy/aries/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/rust-stable-blue)
![License](https://img.shields.io/badge/license-MIT-green)
![Rust](https://img.shields.io/badge/rust-2024-orange)

## 项目名称来源

本项目命名为 **Aries**（白羊座），因为项目创建时正值白羊座时期（3月21日 - 4月19日）。象征着全新的开始与充满活力的探索。

## Apps

### Aries CLI (`aries`)

终端 AI 助手，通过 Agent Client Protocol 与各类 IDE 集成，支持模型管理、网络访问等功能。

![terminal](docs/assets/aries-cli-terminal.png)

### Aries Desktop (`aries-desktop`)

<img src="docs/assets/aries-desktop-1.png" alt="desktop-1" width="49%"> <img src="docs/assets/aries-desktop-2.png" alt="desktop-2" width="49%">

## Rust toolchain

本项目使用 **stable** 工具链（Rust 2024 edition）。

## 安装

预编译产物见 [GitHub Releases](https://github.com/ltoddy/aries/releases)。

### Aries CLI

> just install-cli

或:

> cargo install --path apps/aries-cli --force --locked

### Aries Desktop

仅支持 macOS。从 [GitHub Releases](https://github.com/ltoddy/aries/releases) 下载 `aries-desktop-darwin-aarch64.dmg`
（Apple Silicon）或 `aries-desktop-darwin-x86_64.dmg`（Intel），打开后把 Aries Desktop 拖到 `Applications`。应用内置 ACP
后端，无需另装 `aries`。当前 DMG 未经 Apple 公证，下载后可能被 Gatekeeper 拦截。

从源码安装：运行 `just install-desktop`，构建发布版并安装到 `~/Applications/Aries Desktop.app`。无需先安装 CLI，也不会生成
DMG。

本地打包：运行 `just desktop-dmg`，生成 `target/bundle/Aries-Desktop-*.dmg`，不会自动安装。

本地开发：运行 `just dev`，构建 CLI 和 Desktop 的调试版，并组装、启动 `target/dev/Aries Desktop Dev.app`（不生成 DMG）。调试
Desktop 时，将 IDE 的可执行文件指向该 `.app` 内的 `Contents/MacOS/aries-desktop`；调试 ACP 时，可附加到 Desktop 拉起的
`aries acp` 子进程。

## 使用

### 首次使用:

在终端直接运行 `aries`。如果尚未配置模型，会自动进入配置向导。

后续增加或者删除模型, 使用 `aries model add`, `aries model rm` 命令。

切换模型使用: `aries model default`。

查看当前所有模型: `aries model list`.

## 在支持 Agent Client Protocol 的 IDE 中使用

> 详见 [docs/acp.md](docs/acp.md)

## 支持访问网络

> 详见 [docs/web-tool.md](docs/web-tool.md)

## 评测

在 SWE-bench Lite 测试集上，Aries CLI 使用 `gpt-6.2-astra` 单次作答，解决了 **214 / 300 题（71.33%）**。使用官方 Docker
评分器在本地评测：274 题生成了补丁，其中 214 题通过、60 题未通过；另有 26 题未生成补丁，仍计入总题数。

[榜单提交 PR #534](https://github.com/SWE-bench/experiments/pull/534) · [技术报告](https://github.com/ltoddy/20261212_Aries-gpt-6.2-astra/blob/main/TECHNICAL_REPORT.md) · [补丁、评分日志与操作轨迹](https://github.com/ltoddy/20261212_Aries-gpt-6.2-astra) · [评测脚本说明](scripts/README.md)

# Aries

[![CI](https://github.com/ltoddy/aries/actions/workflows/ci.yml/badge.svg)](https://github.com/ltoddy/aries/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2024_edition-orange)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

Aries 是一个 AI 编程助手：桌面端把对话、Git 差异和终端放在同一个窗口里，CLI 则让你在终端或 IDE 中使用同一个助手。

[快速开始](#快速开始) · [观看 36 秒中文宣传片](docs/assets/aries-desktop-promo-zh.mp4) · [文档索引](docs/README.md)

## 快速开始

项目使用 Rust nightly。安装 [rustup](https://rustup.rs/) 后，从仓库根目录运行以下命令；rustup 会按 `rust-toolchain.toml` 自动选择工具链，无需更改全局默认版本。本地开发可另装 `just` 运行常用任务。

```sh
cargo xtask install desktop
```

打开 `~/Applications/Aries Desktop.app`（Windows 则打开桌面快捷方式），无需另装 CLI；若尚未配置模型，按向导选择服务商，填写模型名称、服务地址和 API Key。
点击侧栏的「新建会话…」，选择项目目录，即可开始对话。

## 工作区预览

![Aries Desktop：左侧按项目列出会话，中间显示助手的工具调用，右侧展示 Git 差异，下方运行终端](docs/assets/aries-desktop-1.png)

在会话中跟进助手的操作，在「变更」中按文件、变更块或选中行暂存改动，再用内置终端运行构建或测试。

## CLI 与 IDE

如果更习惯终端，可以在仓库根目录单独安装 CLI：

```sh
cargo xtask install cli
```

也可以执行 `cargo xtask install` 同时安装 CLI 和桌面端。

在要处理的项目目录中启动交互式会话。CLI 与 Desktop 共用模型配置；若尚未配置，CLI 会引导你完成设置。

```sh
aries
```

只想问一个问题时，不必进入交互模式：

```sh
aries prompt "这个项目的测试入口在哪里？"
```

在 Zed 或 JetBrains IDE 中，将 ACP（Agent Client Protocol）服务的命令设为 `aries`，参数设为 `acp`。IDE 会按需启动它。

[模型管理](docs/cli.md) · [会话恢复](docs/session.md) · [IDE 配置示例](docs/acp.md#在支持-agent-client-protocol-的-ide-中使用)

## 本地开发

从仓库根目录选择相应的 [just 命令](justfile)：

| 目的       | 命令               | 产物                                                      |
|------------------|--------------------|-----------------------------------------------------------|
| 调试桌面端 | `just dev`         | 构建并启动 `target/dev/Aries Desktop Dev.app`             |
| 制作安装包（macOS） | `cargo xtask bundle desktop` | 生成 `target/bundle/Aries-Desktop-<版本>.dmg`，不安装应用 |

## 评测

Aries CLI 使用 `gpt-6.2-astra` 在 SWE-bench Lite 上单次作答，经官方 Docker 评分器本地评测，解决了 **214/300 题（71.33%）**。

[技术报告](https://github.com/ltoddy/20261212_Aries-gpt-6.2-astra/blob/main/TECHNICAL_REPORT.md) · [补丁与评分日志](https://github.com/ltoddy/20261212_Aries-gpt-6.2-astra) · [复现评测](scripts/README.md) · [榜单提交 PR](https://github.com/SWE-bench/experiments/pull/534)

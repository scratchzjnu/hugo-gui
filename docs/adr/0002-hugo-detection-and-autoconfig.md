# ADR-0002: Hugo 环境探测与自动安装

- 状态：Accepted
- 日期：2026-12-30

## 上下文
用户可能未安装 Hugo，或安装了 standard 版导致 SCSS 主题构建失败；也可能通过 Homebrew、MacPorts、手动二进制或源码安装。

## 决策
探测顺序严格对齐 HugoKit：`/opt/homebrew/bin/hugo`、`/usr/local/bin/hugo`、`/usr/bin/hugo`、`/home/linuxbrew/.linuxbrew/bin/hugo`、`~/.local/bin/hugo`，回退 `which hugo`，再以 `hugo version` 解析版本与 edition。
未找到时：有 Homebrew 则 `brew install hugo`；无 Homebrew 则从 GitHub Releases 下载最新 extended 版（macOS 优先 `.pkg`，兼容 `.tar.gz`），校验校验和与 `hugo version`，安装到 `~/.local/bin/hugo`。失败保留现状。
Dart Sass 缺失且站点需要时，从 GitHub 下载验证副本并放在 Hugo 同目录，以便 Hugo 自动发现。

## 理由
可复现、可测试、与上游行为一致；下载校验避免供应链风险；安装到用户目录不需要 sudo。

## 后果
自动安装依赖网络与 GitHub 可达性，必须提供手动命令、官方链接与 Retry Detection 回退路径。

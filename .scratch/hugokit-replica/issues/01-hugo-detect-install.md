# 01: Hugo 探测与自动配置

Status: done
Owner: RUNTIME
Feature: F01

## Goal
按 HugoKit 顺序探测 5 个固定路径 + which hugo，解析 `hugo version`（版本、extended/deploy、darwin arch）；未找到时按 Homebrew 是否存在选择 `brew install hugo` 或 GitHub 下载 extended（.pkg/.tar.gz、校验和、hugo version 校验）安装到 ~/.local/bin/hugo；支持 Dart Sass 探测与下载；提供 Retry Detection、手动命令与错误状态；Tauri 命令暴露 detect/install/status。

## Acceptance / DoD
单测覆盖路径优先级、version 解析、安装命令选择、下载校验失败不覆盖既有二进制；本机 `hugo_probe` 命令输出真实探测结果。

## Comments

## Result
- 已实现：`hugo/detect.rs`（5 固定路径 + which、`parse_version`、Homebrew/Dart Sass 探测）、`hugo/install.rs`（Homebrew 优先 → GitHub extended `.tar.gz` + `hugo_checksums.txt` 校验 → 暂存→`hugo version` 验证→`~/.local/bin/hugo`，Dart Sass 下载）、`hugo_detect/hugo_install/hugo_ensure_sass` 命令；Settings 提供 Retry Detection / Install Hugo 与错误提示。
- 测试：`cargo test --lib` 中 `hugo::detect`(3)、`hugo::install`(3)；`cargo test --test integration detects_real_hugo_binary`（本机真实 hugo v0.160.1 extended+deploy）。
- 证据：`ui-heartbeat.txt` boot-ok 表明应用启动时完成 Hugo 探测。

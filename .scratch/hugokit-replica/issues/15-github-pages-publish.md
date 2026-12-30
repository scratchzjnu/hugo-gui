# 15: GitHub Pages 发布

Status: done
Owner: RELEASE
Feature: F15

## Goal
GitHub OAuth device flow（repo+workflow，token 存 Keychain、仅发 github.com）；目标设置（仓库、策略、baseURL、git init/remote、.gitignore、开启 Pages、写入 workflow）；GitHub Actions 策略（提交推送源码、跟随 workflow≤5min）与 Built site branch 策略（构建替换 gh-pages）；发布 4 步 Check/Changes/Upload/Live；token 仅附于规范 github.com HTTPS URL；非 HugoKit 管理 workflow 拒绝覆盖；错误提示完整。

## Acceptance / DoD
使用本地裸 git 仓库模拟远端，验证 workflow 写入、提交、状态跟踪与策略分支；token 注入范围单测。

## Comments

## Result
- 已实现：`publish/github.rs`（device flow `start_device_flow`/`poll_device_token`（client id 由 `HUGOKIT_GITHUB_CLIENT_ID` 注入）、Keychain 存取 `security`、`token_allowed_url` 仅 `https://github.com/` 与 `https://api.github.com/`、`redact_token`、`workflow_yaml`（含版本、构建标志、"Managed by HugoKit RS"）、`prepare_github_target`、`assert_push_target`、`git_with_token`（GIT_TOKEN env credential helper）、两种策略：GitHubActions（add/commit/push + 轮询 runs 60×5s）与 BuiltSiteBranch（本机构建 + 临时仓 force push gh-pages）、`check_live`）。UI 目标配置与 Publish 四步。
- 测试：`publish::github`(4：pages URL、workflow 内容与 `--gc --minify` 顺序、token 脱敏、URL 白名单)。

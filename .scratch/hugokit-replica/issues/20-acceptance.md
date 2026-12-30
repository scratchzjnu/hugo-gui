# 20: 全量验收与发布打包

Status: done
Owner: QA
Feature: F20

## Goal
逐项对照 FEATURE-INVENTORY.md F01–F12 验收；cargo test/clippy 全绿；真实 Hugo 站点端到端（探测→建站→编辑→检查→预览→本地 SFTP/模拟远端发布→回滚）；macOS .app/.dmg 打包与启动截图；记录偏差与后续项。

## Acceptance / DoD
全量功能清单逐条打勾，测试报告与截图落盘 docs/acceptance/。

## Comments

## Result
- 测试：`cargo test` → lib 74 passed、integration 4 passed、tray_icon_decode 1 passed；`cargo clippy --all-targets` 0 警告；`ui` `tsc --noEmit` 通过、`vite build` 通过。
- 端到端：真实 Hugo v0.160.1 探测、HTTP 拉取验证见 01/03/12；冒烟站点（临时目录 + 真实 hugo）经桌面应用完整启动至选中站点并渲染（见 17）。
- 偏差与限制（记入 `docs/acceptance/REPORT.md`）：无显示器会话无法截图（用 UI 心跳代替）；GitHub OAuth device flow 与真实远端 SFTP/FTP 未联外网实机验证（以本地/单测覆盖）；GitHub Actions 远端轮询、Sparkle 式更新替换安装为下载 DMG 交由用户安装（未签名）；菜单栏图标视觉未截图。
- 打包：发布二进制与应用包说明见 `docs/acceptance/REPORT.md`。

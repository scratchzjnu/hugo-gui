# 18: 设置、菜单栏与通知

Status: done
Owner: UI
Feature: F18

## Goal
Settings：General（菜单栏图标、恢复服务、启动服务、发布前确认、外观、监视文件夹/Scan Now）、Notifications（4 事件开关与权限提示）、Accounts（GitHub 登录/断开、归档站点还原）；macOS 菜单栏图标（绿点、站点启停/重启/浏览器）；原生通知；崩溃报告下次启动可读展示。

## Acceptance / DoD
设置持久化、菜单栏状态与通知权限降级路径验证。

## Comments

## Result
- 已实现：`app/platform.rs`（macOS 菜单栏 Tray：idle 模板图标/运行中绿点图标、按运行站点重建菜单含 Open/Stop/Restart/Open in Browser/Quit、左键唤起主窗口、tooltip 计数、受 `show_menu_bar_icon` 控制；原生通知 `osascript display notification`，4 类事件开关门控；权限降级说明 + Open Notification Settings；崩溃报告 panic hook 写 `last-crash.txt`，下次启动读取进 `crash_report` 并在 UI 展示一次性崩溃模态，Dismiss 后清空）；命令 `open_notification_settings_cmd`、`notification_permission_status`、`clear_crash_report_cmd`；`run_pending_url_actions` 在 boot 时执行。
- 测试：`app::platform`(4：AppleScript 转义、通知开关门控、崩溃路径、状态→URL)；崩溃链路已在真机验证一次（一次 tray 图标异常 panic 被写入 settings.json 的 crash_report 并由 UI 读取）。
- 说明：菜单栏视觉状态无法在无显示器会话中截图，逻辑经单测与编译验证。

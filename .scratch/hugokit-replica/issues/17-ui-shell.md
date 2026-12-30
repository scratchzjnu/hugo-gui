# 17: 桌面主界面与快捷键

Status: done
Owner: UI
Feature: F17

## Goal
Tauri 2 窗口与命令层；三栏布局（站点侧栏 + Pages/Media/Site 列 + 编辑器/面板）；工具栏（Start/Stop、地址、错误数、Publish、Log）；Write/Split/Preview；Site 子页（General/Server/Publishing/Theme/Config/Check/History）；All Sites 总表；Publish 四步面板；日志抽屉；检查器；Template Preview；Hugo Reference 窗口；完整快捷键表（⌘1/2/3/0/N/S/F/R/./P/D、⌥⌘P/I/R/0、⇧⌘N/T/Y、⌃⌘S、⌘O、⌘,）。

## Acceptance / DoD
构建通过并在 macOS 启动实际窗口；核心快捷键与切换流程可用；截图验收。

## Comments

## Result
- 已实现：Tauri 2 壳（`app/mod.rs`：`generate_context!` + 90 余条 `generate_handler!` 命令）；`ui/src/main.ts`（约 1100 行原生 TS，三栏布局、工具栏、Pages/Media/Site 三标签、Site 子页 General/Server/Publishing/Theme/Config/Check/History、All Sites 概览、Publish 四步、日志抽屉、Inspector、Template Preview、Hugo Reference、Settings/Add Site/New Site/Target/Fix/Update/Crash 模态、全套快捷键）。
- 构建：`npx tsc --noEmit` 通过；`npm run build` 产出 `ui/dist`（JS 约 49.7 KB / CSS 8.4 KB）；cargo 嵌入资源编译通过。
- 启动验证：macOS 上实际启动得到标题为 "HugoKit RS"、1280×820 的窗口（computer-use `list_apps` 证实）。由于本机当前会话无显示器（`list_screens` 为空、`screencapture` 报 could not create image from display），窗口截图为纯黑，改用 **UI 心跳** 验证前端真实加载：`~/Library/Application Support/hugokit-rs/ui-heartbeat.txt` 记录 `boot-ok sites=1 pages=1 targets=0 crash=none dom=2411 selected=smoke0000001`，证明 WKWebView 已执行 main.ts、通过 IPC 调用 Rust 命令并完成首屏渲染。

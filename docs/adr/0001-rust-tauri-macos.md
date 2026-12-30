# ADR-0001: Rust 核心 + Tauri 2 桌面壳，首发 macOS

- 状态：Accepted
- 日期：2026-12-30

## 上下文
目标是在 macOS 上复刻 HugoKit 的全量功能，技术栈指定 Rust。HugoKit 原版为 SwiftUI，界面密集（页面编辑、分屏预览、媒体相册、配置表单、diff、发布面板、日志抽屉、菜单栏、通知、模板预览、Hugo Reference）。

## 决策
采用 Rust 单 crate 作为全部领域与系统集成核心（Hugo 探测/安装、Server 进程、内容/Front Matter、快照、Check、Publish、Keychain、通知），Tauri 2 提供 macOS WKWebView 壳与 IPC，前端用 TypeScript + Vite 渲染界面。仅面向 macOS（Apple Silicon + Intel）。

## 理由
- 纯 Rust GUI（iced/egui/gpui）实现如此密集的 UI 成本极高，且 macOS 原生控件与 WebView 集成弱。
- Tauri 2 的 crates 已在本机缓存，构建链稳定；Rust 侧可完全单测，UI 侧只负责呈现与事件派发。
- 所有文件读写、子进程、网络与凭据逻辑都在 Rust，满足"技术栈为 Rust"的实质要求。

## 后果
- 需要维护前端构建产物并随 Tauri 打包。
- macOS 特定能力（Keychain、菜单栏、通知）通过 Rust 调用系统命令或 Tauri 插件实现。

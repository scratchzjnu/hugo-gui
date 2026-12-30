# 04: 构建日志与错误跳转

Status: done
Owner: RUNTIME
Feature: F04

## Goal
结构化日志采集（stdout/stderr、精确命令、时间戳、级别）；All/Errors 过滤、复制、导出、清空；构建失败自动打开仅错误视图并计数；解析 `file:line:col` 错误位置供 UI 点击跳转；构建成功自动关闭错误视图；deprecation 归并。

## Acceptance / DoD
用真实 Hugo 错误输出解析文件/行号/列号；日志过滤与导出单测。

## Comments

## Result
- 已实现：`hugo/log.rs`（LogStore：stdout/stderr 采集、Command 级命令行、`LogEntry{time,level,text,file,line,column}`、`parse_error_location` 解析 `file:line:col`、`errors_only` 过滤、`export_text`、`clear`、最多 20000 条广播）；UI 日志抽屉（⌘Y、Errors only 切换、复制/导出/清空、`file:line:col` 可点击跳转解析结果）。
- 测试：`hugo::log`(2，含真实 Hugo 错误行解析)。

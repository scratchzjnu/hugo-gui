# 07: 页面编辑、预览与检查器

Status: done
Owner: CONTENT
Feature: F07

## Goal
Write / Split（真实 Hugo server 主题预览，自动启动并含 drafts）/ Preview（独立渲染）；标题同步 front matter；⌘S 保存（无自动保存）；未保存内容跨页面/站点保留、退出提醒；字数/字符数/阅读时间；Markdown 快捷键与 `[[` relref 补全、`{{` 短代码补全；查找替换（大小写/全词、Replace All 单步撤销）；文档大纲（跳过代码块与 #hashtag）；Inspector：元数据、Versions、Resources、Backlinks（ref/relref + 相对 md 链接，2000 页上限）；Open in Default Editor 与外部改动冲突（Reload/Compare/Save Copy）。

## Acceptance / DoD
字节忠实保存、撤销、大纲解析、反向链接扫描、字数统计单测。

## Comments

## Result
- 已实现：Write/Split（iframe 指向运行中 server）/Preview 三模式；标题与 front matter 同步、⌘S 保存（无自动保存）、dirty 状态与未保存提示；字数/字符/阅读分钟；`outline`（跳过代码围栏与 `#hashtag`）；`find_backlinks`（ref/relref + 相对 md 链接，2000 页上限）；Inspector、Versions（快照源）、Resources、Backlinks、Open in Default Editor、外部改动冲突提示。
- 测试：`content::pages`(4) 中 outline/backlinks/字数相关断言；`ui` 端 `tsc --noEmit` 通过。

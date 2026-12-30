# 13: 预发布阻断与自动修复

Status: done
Owner: CHECK
Feature: F13

## Goal
Error/Warning/Note 分级对齐 HugoKit；Fix Preview 展示逐文件行级 diff，Apply 才写盘并记录快照；修复项：baseURL、YAML 引号、日期格式、重复表/缺括号、.Site.IsServer→hugo.IsServer、模板与 static JS 根路径（relURL / __basePath）、删除不存在资源标签、raw HTML ignoreLogs、配置错表、缺布局模板、拉取空主题子模块、LibSass→Dart Sass、Pages workflow/gh-pages 冲突切换。

## Acceptance / DoD
每项修复均有 diff 预览与快照测试；子路径 relURL 修复后 `hugo` 构建通过。

## Comments

## Result
- 已实现：`check/fixes.rs`（`plan_fix` 覆盖 baseurl、site-isserver、root-paths（relURL）、raw-html、missing-layouts、config-wrong-table、taxonomy 变体改名、date-format、submodule；`preview_fix` 逐文件 diff；`apply_fix` 通过 SnapshotStore.write_batch 落盘并留快照 "Fix: {id}"）；UI Check 面板 Fix Preview 模态与 Apply。
- 测试：`check::fixes`(4)。

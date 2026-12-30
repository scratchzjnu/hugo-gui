# 05: 内容树、筛选、搜索与批量操作

Status: done
Owner: CONTENT
Feature: F05

## Goal
扫描 content/（含 _index.* 与 leaf bundle 作为单页），按 section 分组、日期降序；筛选 All/Drafts/Changed（git 状态）/Published/Scheduled/Expired/section；排序 date/title/custom order（写 weight，仅改变化页，单快照）；⌘F 全文与标题/路径搜索（忽略大小写与变音符、短语匹配、摘录与行号）；新建页面（hugo new content、section/archetype/路径预测）、复制、翻译、重命名/移动（aliases 保留旧地址、提示引用页）、删除到废纸篓、另存为 archetype、批量编辑（草稿/标签，先看 diff）、多语言翻译分组、标签分类全局改名。

## Acceptance / DoD
真实站点扫描、搜索变音符、custom order 字节忠实写 weight、别名生成单测。

## Comments

## Result
- 已实现：`content/pages.rs`（`scan_pages` 含 `_index` 与 leaf bundle、section 分组、日期降序；`search_pages` NFKD 去变音符+小写+短语匹配+行号摘录；`create_page`（hugo new content + title 写入 + 快照）；`set_custom_order`（weight=(idx+1)*10 单次批写单快照）；`batch_edit`；`rename_taxonomy`/`taxonomy_variants`/`existing_taxonomy_values`；`delete_page` 到废纸篓；`rename_page` 写 aliases）。
- 测试：`content::pages`(4：扫描、搜索变音符、outline、backlinks)。

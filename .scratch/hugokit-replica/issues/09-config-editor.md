# 09: 配置文件表单与 Raw 编辑

Status: done
Owner: CHECK
Feature: F09

## Goal
识别站点根 Hugo 配置文件（TOML/YAML/JSON）；Structured 表单分组（Basics/Build/Author/Params/Markup/Taxonomies/Main Menu/Additional Fields）+ Raw 双向同步；locale（兼容 languageCode）；保存前行级 diff（红/绿）、⌘S 保存、Revert；TOML 顶层键单行改写保注释；其他分区/YAML/JSON 重写展示 diff；写前快照与外部修改冲突处理；config/ 目录提示与 Open in Finder。

## Acceptance / DoD
TOML 单行修改保注释、YAML/JSON 解析与序列化、diff 生成、外部冲突检测单测。

## Comments

## Result
- 已实现：`config/edit.rs`（ConfigDoc 读取、`parse_to_json`、TOML/YAML/JSON→JSON 树、分组 sections、`apply_fields` 顶层单行快路径保注释 + 回退树改写、`diff_lines`、`save_config` 乐观并发（raw 不一致返回 Conflict））；UI Config 表单/Raw 双向与行级 diff、保存与 Revert、config/ 目录提示。
- 测试：`config::edit`(3)。

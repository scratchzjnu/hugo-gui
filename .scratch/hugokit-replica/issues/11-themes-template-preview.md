# 11: 主题管理与模板预览

Status: done
Owner: CHECK
Feature: F11

## Goal
列出配置主题与激活项；New Blank Theme（hugo new theme、名称校验、可去示例内容、可设为激活）；Template Preview 合并项目 layouts/ 与各主题 layouts/（项目优先），按目录分组；选择真实页面渲染（partials/shortcodes/baseof 回退首页）；依赖运行中的 server，保存后实时重载；预览链接安全策略（localhost 保留、外链系统浏览器、其他本地端口/自定义协议拦截）。

## Acceptance / DoD
模板树合并优先级、预览页选择、链接策略单测。

## Comments

## Result
- 已实现：`config/theme.rs`（`configured_themes`/`list_themes`、`validate_theme_name`、`new_blank_theme`（hugo new theme，可去示例内容、可设激活）、`template_tree`（项目 layouts 优先合并主题 layouts、BTreeMap 去重、按目录分组）、`preview_falls_back_to_home`、`classify_preview_link`（KeepInPanel/OpenExternal/Block）、`theme_path`）；UI Theme 面板 + New Blank Theme + Template Preview（依赖运行中 server 的 iframe）。
- 测试：`config::theme`(3，含链接策略与合并优先级)。

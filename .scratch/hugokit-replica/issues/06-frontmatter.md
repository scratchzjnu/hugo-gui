# 06: Front Matter 字节忠实编辑

Status: done
Owner: CONTENT
Feature: F06

## Goal
解析与定向改写 TOML/YAML/JSON front matter；只替换目标字段字节区间，保留注释、引号、列表与日期格式；字段：title/date/draft/description/tags/categories/publishDate/expiryDate/weight/lastmod（仅当已存在时更新）；标签分类建议来自站点已有值；Edit as Text / Hide from Text；未知字段原样保留；JSON front matter 按文本编辑。

## Acceptance / DoD
覆盖 TOML 注释与单行 diff、YAML 类似布尔值加引号、日期格式保留、无变化不写盘、外部修改冲突检测。

## Comments

## Result
- 已实现：`content/frontmatter.rs`（TOML/YAML/JSON 三种格式，含花括号配平的多行 JSON；`set_fields` 定向替换保留注释/未知字段/引号/日期/尾随换行；TOML 新键插在表前；YAML 保留注释；值类型 String/Bool/Number/List/Date 序列化含引号规则）。
- 测试：`content::frontmatter`(4)；缺陷回归记入 `docs/QUALITY-GATES.md` L07。

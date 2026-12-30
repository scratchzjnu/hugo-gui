# 02: 站点注册、识别与创建

Status: done
Owner: ARCH
Feature: F02

## Goal
站点配置文件识别（hugo.toml/yaml/yml/json、config.toml/yaml/yml/json、config/ 目录）与结构完整性警告；添加已有站点、Git URL 克隆（含子模块、token 仅 github.com）、监视文件夹（3 层、跳过 8 个目录、启动重扫、Scan Now）；创建 Starter / Blank 站点（可选配置格式、git init、打开、启动服务）；站点列表持久化（置顶、分组、emoji、归档、搜索、移除不删文件）；All Sites 汇总；.hugokit/ 与 .gitignore；路径符号链接越界防护。

## Acceptance / DoD
单测覆盖配置识别、3 层扫描与排除目录、符号链接越界拒绝、Starter/Blank 生成可被真实 `hugo` 构建。

## Comments

## Result
- 已实现：`domain/site.rs`（CONFIG_FILES 识别、`validate_site`、`SiteRegistry` 持久化/置顶/分组/归档、`watch_folder` 3 层扫描跳过隐藏与 SKIP 目录、`rescan`、`create_site` Starter/Blank + 可选 git init + `.gitignore` 追加 `.hugokit/` `public/`、`import_from_git`）、`domain/paths.rs`（`safe_join`、`assert_within_site`、符号链接逃逸拒绝）。
- 测试：`domain::site`(3)、`domain::paths`(2，含 symlink 逃逸)、`cargo test --test integration creates_starter_site_that_hugo_builds`。

# 14: 构建标志与环境

Status: done
Owner: RUNTIME
Feature: F14

## Goal
每站点构建标志：--minify(开)、--gc(开)、--buildDrafts、--buildFuture、--buildExpired、--cleanDestinationDir、--enableGitInfo、--environment（Default/config 环境/Custom 校验）；Show command；Check 与 Publish 共用同一配置。

## Acceptance / DoD
命令拼装单测，恶意环境名过滤；真实构建验证 flags 生效。

## Comments

## Result
- 已实现：`hugo/command.rs`（`BuildOptions` 默认 minify+gc 开；`build_args` 依次 --gc --minify --buildDrafts/--buildFuture/--buildExpired/--cleanDestinationDir/--enableGitInfo、`validate_environment` 白名单防注入、`--environment/--baseURL/--destination`；`format_command` 展示命令）；Check 与发布共用 `site_settings.build`。
- 测试：`hugo::command`(3)。

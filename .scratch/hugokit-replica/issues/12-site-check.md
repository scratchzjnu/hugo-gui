# 12: 站点检查与评分

Status: done
Owner: CHECK
Feature: F12

## Goal
隔离构建到 .hugokit/（发布标志与环境，不动 public/），60s 缓存与 Check Again；构建/baseURL/templates/git/资源/子模块检查；断链（前 50 构建页）、图片缺 alt、>500KB 大图、无 favicon、废弃配置键、构建耗时回归、缺 title/date/draft、草稿比例>50%、Pagefind 过期、标签大小写变体、deprecations；评分 100−error×10−warning×5−note×2；构建统计与 14 次趋势。

## Acceptance / DoD
用真实 Hugo 站点跑出 finding 与评分；各类检查器单测；不触碰 public/ 验证。

## Comments

## Result
- 已实现：`check/build.rs`（`build_isolated` 输出到 `.hugokit/check`，清旧目录并确保 .gitignore，不触碰 public/）、`check/health.rs`（`run_check`：构建失败→仅 Error 无分；baseURL 缺失/localhost/无尾斜杠、空主题子模块、Hugo warnings/deprecations、前 50 构建页 href/src 缺失资源与断链、缺 alt/title/date/draft、草稿>50%、>500KB 图、无 favicon、废弃配置键、taxonomy 变体、`.Site.IsServer`、params 错位键、Pagefind 过期、git 未提交/未推送、构建耗时回归；评分 100−10/5/2 下限 0；14 次趋势 `.hugokit/build-trend.json`）；60s 缓存 + Check Again。
- 测试：`check::health`(2)、`cargo test --test integration check_builds_isolated_and_scores_site`。

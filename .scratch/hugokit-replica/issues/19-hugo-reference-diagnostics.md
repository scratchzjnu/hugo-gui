# 19: Hugo Reference 与诊断工具

Status: done
Owner: UI
Feature: F19

## Goal
内置 195 条 Hugo 参考（12 类）可搜索独立窗口；Copy Diagnostics 脱敏报告（应用/Hugo/macOS 版本、相关设置、最新日志，排除凭据与私人路径）；Sparkle 式更新检查（禁用系统画像、release notes、确认安装）；应用间本机 URL scheme 启停站点。

## Acceptance / DoD
参考条目检索、诊断脱敏单测、URL scheme 解析单测。

## Comments

## Result
- 已实现：`app/reference.rs`（195 条 12 类，单元测试断言恰为 195 条与可搜索）、`app/diagnostics.rs`（sanitize 家目录与 token/password 脱敏 + 报告拼装，Copy Diagnostics）、`app/update.rs`（`check_update` 读 `HUGOKIT_RS_UPDATE_FEED` 默认 GitHub releases latest、`parse_release`、版本比较、仅 https .dmg 下载并打开；不发送任何标识，仅 User-Agent）、`app/urlscheme.rs`（`hugokit-rs://start|stop|restart|check|open/<id>` 解析 + 命令 `handle_url_scheme`/`run_pending_url_actions` + Info.plist CFBundleURLTypes 注册）。
- 测试：`app::reference`(2)、`app::diagnostics`(1)、`app::urlscheme`(5)、`app::update`(5)。
- 冒烟：`hugokit-rs://start/smoke0000001` 启动参数成功触发服务器启动。

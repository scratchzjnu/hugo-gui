# 22: 对齐 F03/F04/F05/F09/F10 的语义细节并实跑 GitHub 协议层

Status: done
Owner: Dev + QA
Feature: F03 / F04 / F05 / F09 / F10

## Goal
逐条消除 `docs/acceptance/PARITY.md`「统计」中的 5 项简化/未测：`[[`/`{{` 的 HugoKit 语义（页面链接 / 站点短代码动态扫描）、setext 大纲、拖入文件夹递归导入、端口冲突询问模态、workflow 冲突双向修复；并用本地回环 HTTP 服务让 GitHub device flow 与 Actions runs 轮询跑真实 curl 请求。

## Acceptance / DoD
每项均有自动化测试或实跑证据；`scripts/verify.sh` 输出 `ALL GREEN`；PARITY.md 与 REPORT.md §2.4 同步；真实外网仍未联的诚实标注保留。

## Result
- F04 补全：`ui/src/complete.ts` 重写为 `[[` → 站点页面（`S.pages` 过滤，插入 `[Title]({{< relref "posts/hello" >}})`，`relrefTarget` 归一化路径）；`{{` → 站点短代码优先 + 10 个内置兜底，`{{ .` → 模板片段。Rust `pages::site_shortcodes` + `site_completions_cmd`；`ui/tests/complete.test.mjs` 8 项通过。
- F04 大纲：`outline` 支持 setext（`===`/`---`），`outline_recognises_setext_headings_only_when_underlined`。
- F05 文件夹：`import_dropped` 递归收集非隐藏文件并排序导入；测试断言嵌套文件入库、`.DS_Store` 不入库。
- F03 端口冲突：`port-conflict` 模态，`Keep port N as default`（`set_server_options`）或 `Stop the server`。
- F09：`workflow-conflict-actions`（保留自管 workflow，`git branch -m gh-pages gh-pages-archive`；拒绝非自管、无本地分支、已有归档分支）；`FixPreview.note` + UI Apply 支持；2 个新测试。
- F10：`poll_device_token_raw`、`poll_workflow_run` 抽出；`api_base`/`oauth_base` 测试期回环覆盖；3 个回环 HTTP 测试（设备码→authorization_pending→slow_down→token；runs 空→in_progress→success；failed 与超时），`ENV_LOCK` 串行环境变量用例。
- 复验：clippy 0；cargo test lib 108 + integration 4 + tray_icon_decode 1；前端 tsc + vite + 8 项单测；verify.sh `ALL GREEN`（心跳 `drop=true dom=3224`）。
- 剩余诚实标注：真实 GitHub OAuth App / 真实 Actions runs / 真实 SFTP-FTP 主机未联外网；简化 4 处（Starter 纯 CSS、拖图落点取光标、仅 `.tar.gz`、短代码补全不带参数提示）。

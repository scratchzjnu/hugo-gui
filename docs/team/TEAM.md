# 产品团队与分工

单人 Agent 承担多角色，按 issue 切换角色并遵循各自验收口径。所有 issue 为本地 md（见 `docs/agents/issue-tracker.md`）。

| 角色 | 代号 | 职责 | 负责 issue |
|---|---|---|---|
| 产品经理 | PM | 功能对齐 HugoKit v0.6.0、功能清单与验收口径、取舍记录 | spec、20 |
| 架构师 | ARCH | Cargo 结构、ADR、GLOSSARY、跨模块契约、lint/测试纪律 | 01、10 |
| Hugo 运行时工程师 | RUNTIME | Hugo 探测/安装/Dart Sass、server 进程、端口、日志、外部 server | 01、03、04、14 |
| 内容工程师 | CONTENT | 内容树、字节忠实 front matter、页面编辑、媒体、搜索、反向链接 | 05、06、07、08 |
| 配置与检查工程师 | CHECK | 配置表单/Raw、站点检查、预发布修复、评分、模板预览与主题 | 09、11、12、13 |
| 发布工程师 | RELEASE | GitHub Pages OAuth/Git/Actions、SFTP/FTP 增量同步、多目标并行 | 15、16 |
| 设计 | DESIGN | 信息架构、高保真原型、界面规格与文案、设计系统 | 原型（docs/design/）、界面改动评审 |
| 桌面端工程师 | UI | Tauri 命令层、界面、快捷键、设置、菜单栏、通知、Hugo Reference、诊断 | 17、18、19 |
| QA | QA | 自动化验收、截图/日志核对、回归 lint | 每个 issue 的 DoD + 20 |

## 协作协议
1. 每个 issue 顶部有 `Status:`（`ready-for-agent` / `in-progress` / `done`）与 `Owner:`（角色代号）。
2. 开工先把 `Status` 改为 `in-progress`；完成需通过 `cargo test` 与对应验收命令才改 `done` 并追加 `## Result`。
3. 每出现一个可复现 bug：新增一条回归测试或 clippy/lint 规则，记入 `docs/QUALITY-GATES.md`，再复验。
4. 任何界面改动先在 `docs/design/` 更新原型页与规格（或由 DESIGN 出新页），再开实现 issue；实现用真实窗口截图逐页对照原型验收（QUALITY-GATES L19）。

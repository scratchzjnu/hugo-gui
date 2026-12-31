# 独立评审的运行记录（可复现）

- 时间：2026-12-31 14:34–14:46（GMT+8），耗时 11m59s，退出码 0
- 方式：主会话通过 Bash 调 `claude` CLI 起一个无头子智能体（claude -p，非交互），在仓库根目录运行
- 模型：`tencent/hy4`（本地 magpie 网关 `http://127.0.0.1:3425`，Anthropic 兼容 `/v1/messages`；`claude` CLI 只认内置模型表，故告警后按 1M 上下文处理，功能无影响）
- 权限：`--permission-mode acceptEdits --allowedTools "Read,Grep,Glob,Write,Bash"`；提示词明确只准写一个文件、不许改其他文件、不许 git commit/push、不许构建
- 复用命令（提示词见 `/tmp/hk-subagent-prompt.md` 的结构，核心是「以代码为准自行归类 A–K → 与 IA 对照 → 重复入口/文案审计 → 逐页评审 → P0/P1/P2」）：

```sh
cd /Users/ilester/Dev/hugokit-rs
ANTHROPIC_BASE_URL=http://127.0.0.1:3425 ANTHROPIC_API_KEY=magpie \
  claude -p "$(cat /tmp/hk-subagent-prompt.md)" --model "tencent/hy4" \
  --output-format text --permission-mode acceptEdits --allowedTools "Read,Grep,Glob,Write,Bash"
```

- 产出：`docs/design/SUBAGENT-FEATURE-AUDIT.md`（226 行 / 五节 / 每条带 file:line 证据）
- 子智能体的收尾原话：「评审报告已写入 docs/design/SUBAGENT-FEATURE-AUDIT.md（226 行，中文，五节齐全，仅新增该文件，未改其他文件、未构建、未提交）。」
- 主会话对评审主要断言的复核（全部核实）：注册命令 113 个、前端零调用 19 个（脚本逐名比对 `app/mod.rs` 与 `ui/src/main.ts`）；`selected_targets` 不过滤 paused；`run_publish_inner` 只返回 `commit_message` 无 hash；`#inspector-extra` 前端存在（3 处）而原型无承载；UI-SPEC:97「失焦即改」与 `save_front_matter` 显式调用矛盾；UI-SPEC:134「记在 site.json 的 ui 状态」与 `SiteSettings` 无 ui 字段矛盾。

## 评审要点的处置（本轮已落地的部分）

| 评审项 | 处置 |
| --- | --- |
| P0-1 非 GUI 入口（快捷键/菜单栏/URL scheme）未登记 | IA 新增 §2.3「非 GUI 入口（受控的第二类入口）」；原则 1 与 ADR-0008 改为「一个功能只有一个家（**GUI 内**）」 |
| P0-2 New site 删掉 Config format / starter 选项 | UI-SPEC §14、IA §5 第 14 行、issue 35 第 6 步改为保留 `Config format ▾` + `Starter ▾` + 5 个 starter 选项 + `Initialise Git`；From Git 保留父目录语义 |
| P0-3 / P0-4 两条自相矛盾规格 | UI-SPEC:97 改为只显式 Save；:134 改为前端会话内存状态、不写 site.json |
| P0-5 Paused 目的地 | UI-SPEC §12 改为列出并带 `Paused` 徽标（`All destinations` 的 N 不含 paused，后端不过滤） |
| P0-6 QR 入口消失 | 原型 08 新增 `LAN QR`（`server_qr_cmd`）；UI-SPEC §08 与 issue 35 第 4 步补验收 |
| P0-7 19 个零调用命令 | issue 35 新增第 8 步裁决表（逐条默认建议：`set_snapshot_settings`/`add_media_cmd`/`move_media`/`credential_status` 接入口；`copy_diagnostics_cmd` 进 Settings；`search_pages_cmd` 要接或写明不做；taxonomy 三命令本轮不做但保留；旧兼容发布命令保留、前端只走新管线）；新增质量门槛 L21 |
| P0-8 原型 13 的 commit hash / Actions run 号 | 原型 13 与 UI-SPEC §13 改为 `Committed 3 files`、`workflow completed`（后端不返回这些字段） |
| P0-9 原型 11 的 `Show full diff` | 原型 11、IA §5、UI-SPEC §11 全部移除（`Operation` 只有 before/after 路径） |
| P0-10 12 条漏网文案 | IA §2.2 末尾补 14 行（含出处与处置），issue 35 第 7 步 grep 清单逐条加入并写清洗守卫作用域（只扫前端界面字符串，不扫 `Finding.detail` 与原型 16） |
| P0-12 原型 03 无 inspector-extra 承载 | IA §5 第 03 行 + UI-SPEC §03 + issue 35 第 2 步：三按钮点击在按钮行下方展开 `#inspector-extra`（≤140，再点收起） |
| P0-13 Reference / Template preview 归属 | Reference：入口在轨底、仍以 Sheet 呈现；Template preview：右卡内联帧是唯一形态、不开 Sheet；原型 16 Sheets 清单与 removed 清单同步（新增 Credentials、LAN QR、Watch folder 菜单项、系统入口登记行） |
| 原型自身新引入的说明句 | 原型 01 正文样例改为真实文案 `Published to production · 7 files`；原型 05 筛选胶囊 `images` → `Images` |
| 其余 P1/P2 | 已在 UI-SPEC / issue 35 对应条目落脚（6 个 server flag 接线、Keep Actions… 第二按钮、四通知开关、Client ID 输入、Check 四个 stat 卡片明确删除、Dart Sass 不报版本、Open folder 目标目录、Appearance 四选一、`2 warnings` 跳 Check 无过滤……） |

## 复验

`./scripts/verify.sh` 3k 守卫已扩展为检查：IA §2.3、issue 35 第 8 步、本评审文件、L21、以及原型中不再出现 `Show full diff` / `a1b2c3d` / `Sync destinations when the source is ready`；原型 16 页重新导出并重渲染（renders 中 01/05/08/11/13/16 更新）。

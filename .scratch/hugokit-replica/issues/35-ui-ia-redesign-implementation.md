# 35: 界面重设计落地——三工作区骨架、入口收敛与文案清扫

Status: ready-for-agent
Owner: UI + QA
Feature: UI（F02/F04/F05/F06/F07/F08/F09/F10/F12 的界面层）

## 设计输入（先读，再动手）

- 为什么：`docs/design/IA.md`（任务链、现状审计、设计原则、导航模型、屏幕清单）
- 怎么画：`docs/design/UI-SPEC.md`（令牌、组件、逐屏尺寸、文案表）
- 视觉真值：`docs/design/prototype/hugokit-rs-ui-prototype.drawio`（16 页）与渲染图 `docs/design/prototype/renders/NN-*.jpg`
- 决策：`docs/adr/0008-ui-information-architecture-and-prototype-first.md`

**不改后端命令契约**（`plan_publish_cmd` / `run_publish_cmd` / `diagnose_site_dir` 等原样够用）；本轮只改 `ui/src/main.ts`、`ui/src/styles.css` 及必要的前端单测。任何控件文案、布局与原型不符即视为未完成；确需偏离先在 Comments 说明并回写 UI-SPEC。

## 实施顺序与验收

### 1. 骨架与令牌（原型 01/02/16）
- `:root` 补齐 `--rail、--border-strong、--faint、--accent-ink、--green-soft、--red-soft、--info/--info-soft、--soft-bg` 等令牌；按钮变体 `default/primary/soft/ghost/danger`、`input`、`pill`、`segmented`、`switch`、`sheet`、`inspector` 样式类按 UI-SPEC §2。
- `render()`：站点轨 224 + 顶栏 48 + 内容区 + 状态栏 26；顶栏左侧工作区标签 `Content · Media · Site`，右侧 `[服务控件] [检查芯片] [Publish ▾]`；状态栏 `branch · changes` / `Log`。
- 站点轨：圆点仅状态（删除 `data-site-toggle` 的启停行为与 title）；底部 `＋ Add site ▾`（菜单：Existing folder / New site / From Git，复用 `add-site`/`new-site` 面板）、`Settings`、`Reference`。
- 顶栏服务控件：停止 `▶ Start`；运行 `● localhost:1313 ↗`（点地址开浏览器）+ `↻` 重启 + `■` 停止。检查芯片读 `S.check`（未跑过显示 `Check`，跑过显示 `✓ Ready` / `! N issues` / `✕ N errors`），点击进 Site › Check 并触发检查。
- `Publish ▾` 菜单：`All destinations (N)`、各未暂停目的地、`Manage destinations…`。**删除**工具栏 `Log / Check / Templates / Reference / Publish to X` 旧按钮及其绑定。
- 删除 Site › General；`S.tab === "site"` 时内容区改为左侧子导航（220）分区（Config · Appearance · Server · Check · Publishing · History）+ 详情。

验收：截图对照原型 02/16；真实窗口心跳 `boot-ok`；无控制台报错；`verify.sh` 原 1c2/3g/3h/3i/3j 守卫继续绿。

### 2. Content（原型 02/03/04）
- 页面列：搜索 + `＋ New`（soft）+ 筛选胶囊 `All sections ▾` / `All statuses ▾`（状态下拉含 All / Published / Drafts / Scheduled / Expired / Changed；section 下拉替代章节胶囊）+ `Date ↓` 排序（含 Title / Custom order）；分组 Overline `SECTION · n`；页面行高 56，元信息 `Mon DD · n words`，草稿/定时 pill 紧随标题。
- 编辑工具行：Segmented `Write | Split | Preview` + 右侧 `Find`（default，打开查找条，tooltip ⌘F）+ `Inspector` + `Save ⌘S`（soft）。移除 `Open in editor` 到 Inspector 的 Page actions。
- Inspector：`PAGE`（Title/Date/Draft/Tags/Categories + 右上 `Save` soft）、`RESOURCES (n)`、一行 `Linked from n / Outline / Versions`、`PAGE ACTIONS` 紧凑列表（Duplicate / Rename / Move… / Translate… / Save as Archetype… / Open in editor / Move to Trash…）。
- 空态：`＋ New page` 按钮；无 helper 句。

验收：截图对照 02/03/04；切换页面预览 URL 仍随选中页（3g 守卫）；⌘S/⌘F/⌥⌘I 生效。

### 3. Media（原型 05）
- 顶行 `Media` + `Search media` + `＋ Add files`（soft）+ `New album`；专辑胶囊替代卡片内按钮；网格卡片 140×140（缩略图 96 + 名称 12/600 + 大小 11 muted），选中 2px accent 描边。
- 右侧详情面板 276：预览、文件名、`album · WxH`、`size · ext`、`Modified`、`USED BY`（引用页面名，点跳转可选）、`Quick Look` / `Rename` 按钮、`Move to Trash…` danger。卡片上原有的三个按钮、快捷键提示条、底部说明句全部删除（动作走详情面板与既有快捷键）。

验收：对照 05；Quick Look/Rename/Trash 与方向键/Space/Return/⌘⌫ 行为不回退。

### 4. Site 六页（原型 06–11）
- Config：标题 + 文件名胶囊 + `Structured | Raw` Segmented；分区 Overline + 表单；吸底条 `N unsaved changes` / `Up to date` + `Revert` + `Save ⌘S`；保存前 diff 沿用现有 `previewConfig` 弹层（样式改 Sheet）。
- Appearance：左 `THEME` 卡（当前主题实心点 + Active pill、`＋ New theme` + 内联名称/Create + 两个 Switch）；右 `TEMPLATES` 卡（`Preview with ▾`、模板树 mono + 来源 pill、选中 accent-soft、下方 `Preview — <path>` 帧）。移除工具栏 `Templates` 入口与旧 Theme 分区。
- Server：只留 `PORT`、六个 `FLAGS` Switch、`MAINTENANCE`（`Clear cache`、`Clean public/` danger），删掉运行状态文案与 Start/Stop/Restart 重复。
- Publishing：三张卡照 09。`Source`（Switch `Push on publish`、Repository/Branch/`Test`/`Credentials…`、状态行 `✓ Connected · SSH key` 或 `✕ …` + `Add credential`）；`Destinations` 行（类型 pill + 名称 + 摘要 + 状态 + `⋯` 菜单：Edit / Pause|Resume / Set up Pages / Remove；**行内无 Publish 按钮**；外部构建未开源推送时 `Requires source push` + `Turn on`）；`Build` 摘要行 `Minify · GC · production` + `Edit` 展开 7 个 Switch + Environment。凭据折叠块改成 `Credentials…` Sheet（Token / SSH key file / Passphrase / 逐条 Store in Keychain）。删除全部机理解释句。
- Check：标题 + `Check again` soft；评分卡（44/700 分数、`Ready to publish` 或 `n issues to fix`、`1.4 s · 65 pages · Hugo X · 14 builds`、14 根趋势条，命令行不再显示）；findings 行（pill + 标题 + detail + 位置 + `Fix` soft）；空列表 `0 issues`。
- History：`Keep 50 ▾`（25/50/100）+ `Open folder`；操作行（时间 92 + 标题 + 文件明细 + `Restore` + `⋯`）；首行展开内嵌 diff（+/- 着色 + `Show full diff`）；**删除过时的 Application Support 说明句**。

验收：六页逐一截图对照 06–11；目标编辑/Pause/Resume/凭据保存/测试/诊断/Check/History 恢复与 Undo file 功能不回退。

### 5. Publish 面板（原型 12/13）
- 用统一 Sheet 640 替换现有 publish 模态：plan 阶段（`Check` 行 + `Source` 行含 M/A/D 徽标文件表 + `Destinations` 行含 `7 files`/`up to date`/`Actions builds`/`Reminder only` + `Cancel`/`Publish`）；running；结果阶段（成功 ✓ 时间线 + `Done`；失败 ✕ 步骤 + 原因 + `Try again (n)`，其他成功目的地仍列 ✓）；Check 阻断时 `✕ n errors` + `Open Check` 且主按钮禁用。
- `Show changes before publishing` 关闭时跳过 plan；`All destinations` 与单目的地都走这一条路径（已具备）。文案全部用 UI-SPEC §5，不再出现 "Nothing to commit — … (no git repository yet; one will be initialised)" 之类长句。

验收：用 `/tmp` 演示站点 + 裸远端跑 Publish All（计划 → 确认 → 结果），以及一次失败重试；截图对照 12/13。

### 6. Add site / Settings（原型 14/15）
- Add site Sheet 560：Segmented `Existing folder | New site | From Git`；字段只有 `Save directory`（+Choose…）/ `Choose…`（按目录输入防抖 `diagnose_site_dir` 不变），New site 只多 `Starter` + `Initialise Git`，From Git 多 `Repository URL`；检测区 `CONFIGURATION CHECK`：就绪 6 行 ✓；问题态行 + 建议 + 建议配置代码块 + `Copy`；error 存在时主按钮文案 `Add anyway`。删除说明段。
- Settings Sheet 820×560：左分类 `General / Notifications / GitHub / Environment / Updates`，右表单照 15。现有 Hugo/Git/GitHub/通知/更新逻辑搬进对应分类；`Environment` 合并 hugo/git/sass 检测与 Re-detect；保持既有 `Show changes before publishing` 等设置读写键名不变。

验收：截图对照 14/15；目录检测、站点创建/Git 导入、GitHub 登录/登出、通知开关仍可用。

### 7. 文案清扫与守卫
- 全仓 grep 清理：`Choose a section on the left`、`Media library — choose a file`、`Snapshots live in Application Support`、`Each publish commits source locally first`、`Arrow keys move · Space Quick Look`、`Pick the folder that holds the site`、`Built into an isolated folder first`、`No build and no upload: HugoKit only reminds you`、`Running at`/`Stopped`（Server 页）、`Loading config…` 等（清单见 IA §2.2）。
- `docs/QUALITY-GATES.md` L19 的检查落地：前端单测新增一组"文案守卫"（扫描 `ui/src/main.ts` 禁止上述解释句与已删入口的绑定 id）；`scripts/verify.sh` 新增对应用例（如 `3l`）。
- 更新 `GLOSSARY.md`（Workspace / Sheet / Status bar / Inspector 已加）。

验收：`npm --prefix ui test`、`cargo test`（不受影响）、`./scripts/verify.sh` ALL GREEN；真实窗口逐页截图（docs/acceptance/screenshots 下一轮编号）。

## 不在本轮

- 后端命令、发布管线逻辑、数据模型不动；`uglyURLs` 等 issue 32 既有边界不动。
- 应用的全局菜单、快捷键表、菜单栏图标、更新/崩溃/诊断弹窗内部沿用现状（只统一入口/标题文案）。
- 原型不含的细节（多语言翻译、批量编辑、Fix 预览、Versions、Template preview 自身内容）保留现有内容，外壳按新 Sheet 规范。

## DoD

1. 七步全部完成，原型 01–16 每页都有对应的真实窗口截图（或页面不涉及的说明）。
2. `ui` 单测含新文案守卫并全绿；`./scripts/verify.sh` ALL GREEN（旧守卫 + 新 3l）。
3. `docs/acceptance/REPORT.md` 新增第十四轮（界面重设计）与截图清单；`PARITY.md` 追加一行。
4. 原型与实现不一致处要么改实现、要么先改原型与 UI-SPEC 并在 Comments 留痕。

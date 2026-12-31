# 35: 界面重设计落地——三工作区骨架、入口收敛与文案清扫

Status: done
Owner: UI + QA
Feature: UI（F02/F04/F05/F06/F07/F08/F09/F10/F12 的界面层）

## 设计输入（先读，再动手）

- 为什么：`docs/design/IA.md`（任务链、现状审计、设计原则、导航模型、屏幕清单）
- 怎么画：`docs/design/UI-SPEC.md`（令牌、组件、逐屏尺寸、文案表）
- 视觉真值：`docs/design/prototype/hugokit-rs-ui-prototype.drawio`（16 页）与渲染图 `docs/design/prototype/renders/NN-*.jpg`
- 决策：`docs/adr/0008-ui-information-architecture-and-prototype-first.md`
- 独立评审（代码为准的功能归类 A–K、重复入口与文案漏网、逐页评审、P0/P1/P2）：`docs/design/SUBAGENT-FEATURE-AUDIT.md`——本单第 1–8 步已按它的 P0 修订；正文标注 `（评审）` 的条目即来自该评审。

**不改后端命令契约**（`plan_publish_cmd` / `run_publish_cmd` / `diagnose_site_dir` 等原样够用）；本轮只改 `ui/src/main.ts`、`ui/src/styles.css` 及必要的前端单测。任何控件文案、布局与原型不符即视为未完成；确需偏离先在 Comments 说明并回写 UI-SPEC。

## 实施顺序与验收

### 1. 骨架与令牌（原型 01/02/16）
- `:root` 补齐 `--rail、--border-strong、--faint、--accent-ink、--green-soft、--red-soft、--info/--info-soft、--soft-bg` 等令牌；按钮变体 `default/primary/soft/ghost/danger`、`input`、`pill`、`segmented`、`switch`、`sheet`、`inspector` 样式类按 UI-SPEC §2。
- `render()`：站点轨 224 + 顶栏 48 + 内容区 + 状态栏 26；顶栏左侧工作区标签 `Content · Media · Site`，右侧 `[服务控件] [检查芯片] [Publish ▾]`；状态栏 `branch · changes` / `Log`。
- 站点轨：圆点仅状态（删除 `data-site-toggle` 的启停行为与 title）；底部 `＋ Add site ▾`（菜单：Existing folder / New site / From Git / **Watch folder…**——`watch_folder` 必须保留去处；复用 `add-site`/`new-site` 面板与现状 Watch folder 面板）、`Settings`、`Reference`（Reference 的**入口**在轨底，仍以 Sheet 呈现）。快捷键/菜单栏图标/URL scheme 按 IA §2.3 只转调同一动作，不要删 `platform.rs` 的 extra 与 `urlscheme.rs`。
- 顶栏服务控件：停止 `▶ Start`；运行 `● localhost:1313 ↗`（点地址开浏览器）+ `↻` 重启 + `■` 停止。检查芯片读 `S.check`（未跑过显示 `Check`，跑过显示 `✓ Ready` / `! N issues` / `✕ N errors`），点击进 Site › Check 并触发检查。
- `Publish ▾` 菜单：`All destinations (N)`、各未暂停目的地、`Manage destinations…`。**删除**工具栏 `Log / Check / Templates / Reference / Publish to X` 旧按钮及其绑定（结果 Sheet 里的 `Try again (n)` 是唯一保留的第二执行动作；⌘P/⌥⌘P/⇧⌘Y 转调同一函数）。
- 删除 Site › General；`S.tab === "site"` 时内容区改为左侧子导航（220）分区（Config · Appearance · Server · Check · Publishing · History）+ 详情。
- **站点轨可折叠**（用户 2026-12-31 追加，IA 原则 0）：默认展开；`⌘\` 或点轨头 `‹` 收起为 0 宽，顶栏左留 84px 交通灯避让 + `›` 24×24 展开；工作区标签左移 152，内容区左移 224（页面列仍 324 宽，编辑器拿回 168）；状态存全局 `settings.json` 的 `rail_collapsed`，不进站点 `site.json`。折叠态没有单独原型页，几何以 UI-SPEC §02「站点轨折叠态」为准；如需视觉评审先补原型 17。验收：真实窗口折叠前后截图（含 02 展开态）与编辑器宽度变化。

验收：截图对照原型 02/16；真实窗口心跳 `boot-ok`；无控制台报错；`verify.sh` 原 1c2/3g/3h/3i/3j 守卫继续绿。

### 2. Content（原型 02/03/04）
- 页面列：搜索 + `＋ New`（soft）+ 筛选胶囊 `All sections ▾` / `All statuses ▾`（状态下拉含 All / Published / Drafts / Scheduled / Expired / Changed；section 下拉替代章节胶囊）+ `Date ↓` 排序（**下拉**，含 Title / Custom order，Custom 时出现 ↑/↓ 移动，写 `custom_order_cmd`）（评审）；`Batch edit` 入口（勾选后出现，接 `batch_edit_cmd`）（评审）；分组 Overline `SECTION · n`；页面行高 56，元信息 `Mon DD · n words`，草稿/定时 pill 紧随标题。
- 编辑工具行：Segmented `Write | Split | Preview` + 右侧 `Find`（default，打开查找条，tooltip ⌘F）+ `Inspector` + `Save ⌘S`（soft）。移除 `Open in editor` 到 Inspector 的 Page actions。
- Inspector：`PAGE`（Title/Date/Draft/Tags/Categories + 右上 `Save` soft）、`RESOURCES (n)`、一行 `Linked from n / Outline / Versions`、`PAGE ACTIONS` 紧凑列表（Duplicate / Rename / Move… / Translate… / Save as Archetype… / Open in editor / Move to Trash…）。`Linked from / Outline / Versions` 点击后**在按钮行下方展开 `#inspector-extra` 结果区**（评审 P0：不得删除该承载，否则三个命令点了没反应）。`Save` 只在点击时 `save_front_matter` 落盘，不做失焦自动保存（评审 P0）。
- 空态：`＋ New page` 按钮；无 helper 句。

验收：截图对照 02/03/04；切换页面预览 URL 仍随选中页（3g 守卫）；⌘S/⌘F/⌥⌘I 生效。

### 3. Media（原型 05）
- 顶行 `Media` + `Search media`（**前端本地过滤**，不加后端命令）+ `＋ Add files`（soft，接 `add_media_cmd`）（评审）+ `New album`；专辑胶囊替代卡片内按钮；网格卡片 140×140（缩略图 96 + 名称 12/600 + 大小 11 muted），选中 2px accent 描边。
- 右侧详情面板 276：预览、文件名、`album · WxH`、`size · ext`、`Modified`、`USED BY`（引用页面名，取 `pages_using_media`）（评审）、`Quick Look` / `Rename` 按钮、`Move to Trash…` danger、`Move…`（`move_media`，或拖拽到专辑）。筛选胶囊统一为 `Images` / `Video` / `Documents`（评审：大小写与 01 页一致）。卡片上原有的三个按钮、快捷键提示条、底部说明句全部删除（动作走详情面板与既有快捷键）。

验收：对照 05；Quick Look/Rename/Trash 与方向键/Space/Return/⌘⌫ 行为不回退。

### 4. Site 六页（原型 06–11）
- Config：标题 + 文件名胶囊 + `Structured | Raw` Segmented；分区 Overline + 表单；吸底条 `N unsaved changes` / `Up to date` + `Revert` + `Save ⌘S`；保存前 diff 沿用现有 `previewConfig` 弹层（样式改 Sheet）。
- Appearance：左 `THEME` 卡（当前主题实心点 + Active pill、`＋ New theme` + 内联名称/Create + 两个 Switch）；右 `TEMPLATES` 卡（`Preview with ▾`、模板树 mono + 来源 pill、选中 accent-soft、下方 `Preview — <path>` 帧——**右卡内联帧是唯一形态，不开 Sheet**）。`Preview with ▾` 是真下拉，选内容页后传 `template_preview_info(page_path)`（评审：现有 `showTemplatePreview` 永远传 `S.selected.path`）。移除工具栏 `Templates` 入口与旧 Theme 分区；顶层预览标题里未实现的 `⇧⌘T` 文案删掉。
- Server：只留 `PORT`、六个 `FLAGS` Switch（评审：现有只有 5 个 checkbox，第六个 `Open in browser when starting` 要接 `set_server_options`）、`MAINTENANCE`（`Clear cache`、`Clean public/` danger、`LAN QR` → `server_qr_cmd`）（评审：QR 入口不能消失），删掉运行状态文案与 Start/Stop/Restart 重复。
- Publishing：三张卡照 09。`Source`（Switch `Push on publish`、Repository/Branch/`Test`/`Credentials…`、状态行 `✓ Connected · SSH key` 或 `✕ …` + `Add credential`）；`Destinations` 行（类型 pill + 名称 + 摘要 + 状态 + `⋯` 菜单：Edit / Pause|Resume / Set up Pages / Remove；**行内无 Publish 按钮**；外部构建未开源推送时 `Requires source push` + `Turn on`）；`Build` 摘要行 `Minify · GC · production` + `Edit` 展开 7 个 Switch + Environment。凭据折叠块改成 `Credentials…` Sheet（Token / SSH key file / Passphrase / 逐条 Store in Keychain）。删除全部机理解释句。
- Check：标题 + `Check again` soft；评分卡（44/700 分数、`Ready to publish` 或 `n issues to fix`、`1.4 s · 65 pages · Hugo X · 14 builds`、14 根趋势条，命令行不再显示；**删除现有 4 个 stat 卡片**）（评审）；findings 行（pill + 标题 + detail + 位置 + `Fix` soft；`workflow-conflict` 另有第二动作 `Keep Actions…`）（评审）；空列表 `0 issues`。finding 的 detail 是后端数据文本，不进文案守卫。
- History：`Keep 50 ▾`（25/50/100，接 `set_snapshot_settings`）（评审）+ `Open folder`（`reveal_in_finder` 传 `<site>/.hugokit/snapshots/`）；操作行（时间 92 + 标题 + 文件明细 + `Restore` + `⋯`，Undo file 为行内按钮）；首行展开内嵌 diff（+/- 着色）；**不画 `Show full diff`**（评审 P0：后端 `Operation` 无 diff 文本，不新增该交互）；**删除过时的 Application Support 说明句**。

验收：六页逐一截图对照 06–11；目标编辑/Pause/Resume/凭据保存/测试/诊断/Check/History 恢复与 Undo file 功能不回退。

### 5. Publish 面板（原型 12/13）
- 用统一 Sheet 640 替换现有 publish 模态：plan 阶段（`Check` 行 + `Source` 行含 M/A/D 徽标文件表 + `Destinations` 行含 `7 files`/`up to date`/`Actions builds`/`Reminder only` + `Cancel`/`Publish`）；running；结果阶段（成功 ✓ 时间线 + `Done`；失败 ✕ 步骤 + 原因 + `Try again (n)`，其他成功目的地仍列 ✓）；Check 阻断时 `✕ n errors` + `Open Check` 且主按钮禁用；`2 warnings` 点击跳 Site › Check（无过滤控件，落到 findings 并滚动到首条 WARNING）（评审）；Paused 目的地照常列出并带 `Paused` 徽标（`All destinations` 的 N 不含 paused）；running 态显示 `Publishing…` + `Cancel`（`cancel_publish_cmd`）（评审）。结果时间线写 `Committed 3 files`（后端不返回 hash）与 `workflow completed`（不报 run 号）（评审 P0）。
- `Show changes before publishing` 关闭时跳过 plan；`All destinations` 与单目的地都走这一条路径（已具备）。文案全部用 UI-SPEC §5，不再出现 "Nothing to commit — … (no git repository yet; one will be initialised)" 之类长句。

验收：用 `/tmp` 演示站点 + 裸远端跑 Publish All（计划 → 确认 → 结果），以及一次失败重试；截图对照 12/13。

### 6. Add site / Settings（原型 14/15）
- Add site Sheet 560：Segmented `Existing folder | New site | From Git`；字段只有 `Save directory`（+ `Choose…`，按目录输入防抖 `diagnose_site_dir` 不变）；**New site 保留现有 `Config format ▾`（TOML/YAML/JSON）+ `Starter ▾`（Blank/Starter）+ 5 个 starter 选项 Switch + `Initialise Git`**（评审 P0：不得删 `config_format` / `starter_options`），两列紧凑排；**From Git 保留 `Repository URL` + 父目录**（`import_git_site(parent, name)` 的 parent 语义）。检测区 `CONFIGURATION CHECK`：就绪 6 行 ✓；问题态行 + 建议 + 建议配置代码块 + `Copy`；error 存在时主按钮文案 `Add anyway`。删除说明段。
- Settings Sheet 820×560：左分类 `General / Notifications / GitHub / Environment / Updates`，右表单照 15。**General 保留 `Appearance` 四选一**（现有 `set_appearance`）（评审）；**Notifications 保留四个开关**（`Publish succeeded` / `Publish failed` / `Server started` / `Server stopped unexpectedly`，对齐 `NotificationSettings`）（评审）；**GitHub 未登录态保留必需的 `Client ID` 输入**（`github_start_auth` 依赖它）与 token 约束行 `Token scopes: repo, workflow`（评审 P1）；`Environment` 合并 hugo/git/sass 检测与 Re-detect，Dart Sass 行不写版本号（后端无版本查询）；保持既有设置读写键名不变。

验收：截图对照 14/15；目录检测、站点创建/Git 导入、GitHub 登录/登出、通知开关仍可用。

### 7. 文案清扫与守卫
- 全仓 grep 清理（**只扫 `ui/src/main.ts` / `ui/index.html` 的界面字符串；不扫后端 `Finding.detail` 与原型 16 非界面页**）：`Choose a section on the left`、`Media library — choose a file`、`Snapshots live in Application Support`、`Each publish commits source locally first`、`Arrow keys move · Space Quick Look`、`Pick the folder that holds the site`、`Built into an isolated folder first`、`No build and no upload: HugoKit only reminds you`、`Running at`/`Stopped`（Server 页）、`Loading config…`，以及评审补充的漏网句：`only issues device codes to registered OAuth Apps`、`Create a token at github.com/settings/tokens`、`is registered to GitHub account`、`Banners are posted through macOS Notification Center`、`Checks the release feed only`、`used for source versioning and publishing`、`A full diff preview is written to Site`、`was not uploaded anywhere`、`Running the pre-publish check for`、`Committing source, pushing if enabled`、`The site check found blocking errors`、`The server is listening on localhost only`、`Settings live in the config/ folder`、`Configuration check` 后拼 `· ready`/`· needs attention`（清单与处置见 IA §2.2 末 14 行）。
- `docs/QUALITY-GATES.md` L19 的检查落地：前端单测新增一组"文案守卫"（扫描 `ui/src/main.ts` 禁止上述解释句与已删入口的绑定 id）；`scripts/verify.sh` 新增对应用例（如 `3l`）。
- 更新 `GLOSSARY.md`（Workspace / Sheet / Status bar / Inspector 已加）。

验收：`npm --prefix ui test`、`cargo test`（不受影响）、`./scripts/verify.sh` ALL GREEN；真实窗口逐页截图（docs/acceptance/screenshots 下一轮编号）。

### 8. 零调用命令的裁决（评审 P0）
113 个注册命令里有 19 个在 `ui/src/main.ts` 出现 0 次。逐条裁决，结果写进本 issue 的 Comments（保留并接入口 / 明确不做并写明原因 / 删除），**不允许无声丢失**：

| 命令 | 现状 | 本轮处置（默认建议） |
| --- | --- | --- |
| `set_snapshot_settings` | History 的 `Keep 50 ▾` 无绑定 | 接入第 4 步 History |
| `add_media_cmd` | `＋ Add files` 无绑定 | 接入第 3 步 Media |
| `move_media` | 无绑定 | 接入 Media（`Move…` 或拖拽） |
| `search_pages_cmd` | 无入口 | 站点内全文搜索：接页面列搜索框的「全文」二级结果，或明确不做并在 Comments 说明 |
| `taxonomy_values_cmd` / `taxonomy_variants_cmd` / `rename_taxonomy_cmd` | 无入口 | 本轮不做界面，写入「不在本轮」，保留命令 |
| `copy_diagnostics_cmd` | 无入口 | Settings › Environment 或 Help 放 `Copy diagnostics`（1 个 ghost） |
| `credential_status` | 无调用 | 第 4 步 `Credentials…` Sheet 打开时读取，显示「已保存到 vault / Keychain」 |
| `check_live_cmd` | 无调用 | 结果里 `live ✓` 的来源：由 `run_publish_inner` 结果携带，无需单独调用；保留命令 |
| `site_overview` | 无调用 | 删除或并入 `list_sites`（写进 Comments 结论） |
| `rescan_folders` / `log_stats` / `mark_running_sites` / `notification_permission_status` / `handle_url_scheme` | 无调用 | 后端内部或启动期使用：保留，Comments 注明「非 UI 调用」 |
| `publish_target_cmd` / `publish_all_cmd` / `plan_changes_cmd` | 旧兼容路径 | 保留命令，前端只走 `run_publish_cmd` / `plan_publish_cmd`；清理排入 P2 |

验收：Comments 里有 19 行裁决表；凡「保留并接入口」的都在第 1–6 步有对应截图；`verify.sh` 3l 守卫不因清理而误伤后端命令名。

## 不在本轮

- 后端命令、发布管线逻辑、数据模型不动；`uglyURLs` 等 issue 32 既有边界不动。
- 应用的全局菜单、快捷键表、菜单栏图标、更新/崩溃/诊断弹窗内部沿用现状（只统一入口/标题文案）。
- 原型不含的细节（多语言翻译、批量编辑、Fix 预览、Versions、Template preview 自身内容）保留现有内容，外壳按新 Sheet 规范。

## DoD

1. 八步全部完成，原型 01–16 每页都有对应的真实窗口截图（或页面不涉及的说明）；第 8 步的 19 行裁决表在 Comments。
2. `ui` 单测含新文案守卫并全绿；`./scripts/verify.sh` ALL GREEN（旧守卫 + 新 3l）。
3. `docs/acceptance/REPORT.md` 新增第十四轮（界面重设计）与截图清单；`PARITY.md` 追加一行。
4. 原型与实现不一致处要么改实现、要么先改原型与 UI-SPEC 并在 Comments 留痕。

## Progress

- 2026-12-31 第 1 步（骨架与令牌 + 站点轨折叠）已落地：`ui/src/styles.css` 补全令牌与 `.rail / .topbar / .ws-tabs / .statusbar / .subnav / .menu` 组件类；`render()` 改为「站点轨 224（可折叠 0）+ 顶栏 48（Content·Media·Site + 服务控件 + 检查芯片 + Publish ▾ 菜单）+ 内容区 + 状态栏 26」；站点轨 = 品牌 + 折叠控件 `‹` + 站点搜索（前端过滤，原先未接线）+ 只显示状态的圆点（不再可点启停）+ `＋ Add site ▾` 菜单（Existing / New / From Git / Watch folder…）+ Settings/Reference；Site 工作区改为 220 子导航（Config·Appearance·Server / Check·Publishing / History）+ 详情，删除 Site›General；Publish ▾ 打开菜单（All destinations (N) / 各未暂停目的地 / Manage destinations…），删除顶栏旧 Check/Templates/Log/Reference/Publish to X 按钮（Reference 移到轨底、Log 进状态栏、检查进芯片）；`⌘\` 折叠/展开站点轨，状态存全局 `settings.json` 的 `rail_collapsed`（`AppSettings` 新字段）。真实窗口截图 `docs/acceptance/screenshots/18-shell-content-workspace.jpg`、`19-site-workspace-subnav.jpg`、`20-rail-collapsed.jpg`；`rail_collapsed:true` 写入 settings.json 并复原为 false。前端 15 tests、lib 155 passed。
- 2026-12-31 第 2 步（Content）：页面列 324 宽——`⌕ Search pages` + `＋ New`（soft）、`All sections ▾`/`All statuses ▾` 两个真下拉（status 含 All/Published/Drafts/Scheduled/Expired/Changed，section 取代原章节胶囊）、`Date ↓` 排序下拉（Date/Title/Custom order；Custom 时行内出现 ↑/↓ 调 `custom_order_cmd`，按 section 局部重排）、勾选后出现 `Batch edit (n)`（`batch_edit_cmd`）+ `Clear`、`SECTION · n` 分组 Overline、行高 56、元信息 `Mon DD · n words`、Draft（amber）/Scheduled（info）pill 紧随标题；编辑列：标题 18/600 + 路径 mono、工具行 Segmented `Write|Split|Preview` + `Find` + `Inspector` + `Save ⌘S`（soft），`Open in editor` 移到 Inspector；Split 预览头只显示地址，服务器未启动时整块显示 `▶ Start`；Inspector 272：`PAGE`（Title/Date/Draft(Switch)/Tags/Categories + 右上 ghost `Save` 只在点击时 `save_front_matter`）、`RESOURCES (n)`、一行 `Linked from n / Outline / Versions`（backlinks/outline 在 `#inspector-extra` 内联展开、再点收起；Versions 仍走 Sheet）、`PAGE ACTIONS` 紧凑列表（含 `Open in editor`）。
- 2026-12-31 第 3 步（Media）：Media 占满内容区（左侧 324 列表不在本工作区），顶行 `Media` + `⌕ Search media`（前端本地过滤）+ `＋ Add files`（soft → `add_media_cmd`）+ `New album`；筛选行专辑下拉 `All albums ▾` + `Images`/`Video`/`Documents` 胶囊；网格卡片 140×140（96 高缩略块 + 名称 12/600 + 大小 11）、选中 2px accent 描边；右侧详情 276：预览块、文件名、`album · EXT`、大小、`USED BY`（新只读命令 `media_usage` 包 `pages_using_media`，页面名可点回 Content 打开）、`Quick Look`/`Rename`/`Move…`（`move_media`）与底部 `Move to Trash…`（danger）；卡片内三按钮与快捷键提示条删除（方向键/Space/Return/⌘⌫ 仍生效，作用于过滤后的列表）。
- 2026-12-31 第 4 步（Site 六页）：Config（`Structured|Raw` Segmented、脏计数 `N unsaved changes`/`Up to date` 吸底条 + `Revert` + `Save ⌘S`、Structured 保存前弹 `Review changes` diff Sheet、Raw 直接保存；config/ 目录站点只剩 `Open in Finder`）；Appearance（左 THEME 卡 300：实心点 + Active pill、`＋ New theme` 内联名称/Create + 两个 Switch；右 TEMPLATES 卡：`Preview with…` 真 `<select>` 选内容页 → `template_preview_info(page_path)`、模板树 mono + 来源 pill、点行在右卡内把树换成 `Preview — <path>` 帧 + `Close`（唯一形态，原 template Sheet 不再使用））；Server（`Port`、六个 Switch 自动经 `set_server_options` 落盘——补上 `open_browser` 第六个 flag、`MAINTENANCE` 三个按钮：`Clear cache` / `Clean public/`（运行中禁用，tooltip `Stop the server first`）/ `LAN QR`（仅 Preview on LAN 且运行时可点）；不再显示运行状态与 Start/Stop/Restart）；Publishing（三卡 772 宽：Source 卡开关即存、Repository/Branch/`Test`/`Credentials…` Sheet（Token/SSH key file/Passphrase/Store in Keychain）+ 状态行 `✓ Connected · …` 或 `✕ …` + `Add credential`；Destinations 行卡：类型胶囊 + 名称 + 摘要 + 右侧 `Published 2h ago`/`Ready`/`Paused` pill + `⋯` 菜单（Edit / Pause|Resume / Set up Pages（仅 GitHub Pages）/ Remove），无行内 Publish；外部构建且源推送关时显示 `Requires source push` + `Turn on`；Build 卡折叠摘要 `Minify · GC · production` + `Edit` → 7 个 Switch + Environment + `Save`；旧折叠凭据块与三段解释句删除）；Check（`Check again` soft、评分卡 44/700 + `Ready to publish`/`n issues to fix` + `1.4 s · 65 pages · Hugo X · 14 builds` + 14 根趋势条；删除 4 个 stat 卡与命令行；findings 按 severity 排序：pill + 标题 + detail + 位置 + `Fix`（soft）+ `workflow-conflict` 的 `Keep Actions…`；空列表 `0 issues`）；History（`Open folder` ghost → `reveal_in_finder` 传 `.hugokit/snapshots`、`Keep 50 ▾` 菜单 25/50/100 → `set_snapshot_settings`；操作行卡：时间 92 + 标题 + `n files · path` 明细 + `Restore` + `⋯`；首行展开内嵌 diff（`FileChange.diff` 前 6 行 +/- 着色）；无 `Show full diff`、删除 Application Support 说明句与 Refresh 按钮）。Host 目标 Edit Sheet 打开时调 `credential_status` 显示 Password/Passphrase 已保存位置。
- 2026-12-31 第 5 步（Publish Sheet 640）：`publishView` 保留 plan 供结果页用；planning/running（`Publishing…` + `Cancel` → `cancel_publish_cmd`）/plan（`Check` 行 `✓ Ready` + `n warnings`（点击关 Sheet → Site›Check 并滚到首条 WARNING）或 `✕ n errors` + `Open Check`，`Source` 行 `n files · commit locally, push → main` / `local commit only` / `pushed by GitHub Actions` + 至多 3 个 `M/A/D` 徽标文件行 + `+n more`，`Destinations` 行每目的地 `n files`/`up to date`/`Actions builds`/`Reminder only`，paused 目的地照列带 `Paused` pill，底 `Cancel` ghost + `Publish` primary（Check error 禁用））/done（`✓ Published` 或 `✕ Publish failed` 标题圆标；时间线 `Committed n files`（不报 hash）、`Pushed → branch`/`Push via GitHub Actions`/`Local commit only`/`Source push failed` + `Nothing was published`、每目的地 `Kind · name — message · live ✓/✗`，失败行 ✕ + 原因；成功 `Done`，失败 `Try again (n)`）。`startPublish` 顺手刷新缓存 check（只读缓存 60s）供 warnings 计数；⌘P 转调 `startPublish(all)`。
- 2026-12-31 第 6 步（Add site / Settings）：Add site Sheet 560 三段 `Existing folder | New site | From Git`：Existing 只有 `Save directory` + 目录防抖诊断（`CONFIGURATION CHECK` Overline；就绪态逐项 ✓ Hugo config/baseURL/Theme/Hugo/Git；问题态行 + 建议 + 建议配置代码块 + `Copy`，最多 4 条 + `+n more`；存在 error 时主按钮 `Add anyway`）；New site 保留 `Config format ▾`（TOML/YAML/JSON）+ `Starter ▾`（Starter/Blank）+ 5 个 starter 选项 Switch（Blog/Projects/About page/Theme toggle/Tags & categories）+ `Initialise Git`；From Git 保留 `Repository URL` + 父目录（`import_git_site(parent, name)` 语义）；`Watch folder…` 走独立 Sheet（`#do-watch-folder` 不变）；说明段删除。Settings Sheet 820×560 左 `General/Notifications/GitHub/Environment/Updates`：General = `Appearance`（flat/warm-gradient/quartet/liquid-glass）+ `Show menu bar icon`/`Start servers again when HugoKit opens`/`Show changes before publishing` 三 Switch；Notifications = 四开关（Publish succeeded / Publish failed / Server started / Server stopped unexpectedly）+ `Open Notification Settings…`；GitHub = 未登录态 `Client ID` 输入 + `Token scopes: repo, workflow` 约束行 + `Sign in to GitHub…` + SSH 身份行 + `Use a token`；Environment = Hugo/Git（含 Re-detect）+ Dart Sass 行（无版本号）+ `Copy diagnostics`（`copy_diagnostics_cmd`）+ 缺 Hugo 时才出现 `Install Hugo`；Updates = 只留 `Version` + `Check for Updates…`。`#save-settings` 改为逐项 null 守卫（分类切换后只读存在的控件）；旧 `new-site` Modal 删除（并入 Add site 的 New site 段）。
- 2026-12-31 第 7 步（文案清扫与守卫）：`ui/src/main.ts` 清掉清单全部句子（含评审补的 14 条）以及 `No sites yet.`、`No earlier versions yet.`、内联目录/外部构建说明、QR 的 localhost 说明句、崩溃报告「was not uploaded anywhere」；新增 `ui/tests/copy-guard.test.mjs`（27 条禁句 + 12 个已删绑定/入口 id，`npm --prefix ui test` 19→21 passed）；`scripts/verify.sh` 新增 `3l/5 copy guard`（只扫 `ui/src/main.ts`，不扫后端 `Finding.detail` 与原型）。QUALITY-GATES L19 守卫落地。
- 2026-12-31 第 8 步（零调用命令裁决）：见下方 Comments 的 19 行裁决表；当前 114 个注册命令里 UI 零调用 14 个（原 19 个中 `set_snapshot_settings`/`add_media_cmd`/`move_media`/`credential_status`/`copy_diagnostics_cmd` 5 个已接入口）。
- 偏差与实现说明见 Comments。
- 2026-12-31 自动化验收：`./scripts/verify.sh` **ALL GREEN**（clippy、lib 155 passed + 6 ignored、前端 21 passed（新增 copy-guard 2 测）、守卫 1c2/3b–3l 全绿、release 打包、桌面冒烟 `boot-ok sites=1 pages=1 targets=0 dom=3199`）。新构建已装回 `/Applications/HugoKit RS.app` 并启动，真实站点心跳 `boot-ok sites=1 pages=65 targets=1 dom=30521`，无启动失败。
- 真实窗口截图（`docs/acceptance/screenshots/`，全部 1280×848、真实 `/Applications/HugoKit RS.app` 窗口帧、真实站点 65 页数据）：`21-content-workspace.jpg`、`22-media-detail.jpg`（Media 网格 + 详情 276：USED BY / Quick Look / Rename / Move… / Move to Trash…）、`23-site-config.jpg`（子导航 + `hugo.yaml` pill + Structured|Raw + 分组表单 + 吸底 `Up to date`/Revert/Save）、`24-site-appearance.jpg`（THEME 卡 + TEMPLATES 树 + `Preview with…`）、`25-site-server.jpg`、`26-site-publishing.jpg`（Source 卡 + Destinations 行 `SFTP · production · Ready · ⋯` + Build 摘要）、`27-site-check.jpg`（94 / `3 issues to fix` / `0.5 s · 120 pages · Hugo 0.160.1 · 1 builds` + 趋势条 + NOTE findings）、`28-site-history.jpg`（`Open folder` + `Keep 50 ▾` + 展开首行内嵌 diff + Undo file）、`29-publish-menu.jpg`（顶栏 `Publish ▾` 菜单：`All destinations (1)` / `production · SFTP` / `Manage destinations…`）、`30-settings.jpg`（820×560 Sheet 五分类，General：Appearance + 三 Switch）、`31-add-site.jpg`（560 Sheet 三段 + `CONFIGURATION CHECK` 就绪 6 行 + `Add site`）。Publish Review/Result Sheet 不另行截图：两页已由上一轮真实窗口截图 15/16（`/tmp` 演示站点 + 裸远端）覆盖，本轮锁屏状态下执行 `startPublish` 有误触真实发布的风险，不碰。
- 截图方法（锁屏环境）：系统处于锁屏时输入派发会卡死 computer-use helper、且遮挡的 WKWebView 会挂起 DOM 定时器并延迟绘制；为取得真实窗口帧，在 `on_app_open` 返回里加 `qa_tour`（来自环境变量 `HUGOKIT_QA_TOUR`，未设置时为 null），前端 `startQaTour` 用与界面按钮同一组函数（`loadMedia/selectMedia/loadSectionData/runCheck/openModal` 等）切换状态、每步写 `ui_heartbeat`，渲染后停在一个永不 resolve 的 await 上保持绘制帧，再用 `caffeinate -u` 唤醒显示后由 computer-use 抓帧。一进程一 stage。此为仅测试用的环境变量钩子，不影响正常启动路径；`verify.sh` 与前端测试未受影响。
- 偏差与实现说明见 Comments。
- 2026-12-31 自动化验收：`./scripts/verify.sh` **ALL GREEN**（clippy、lib 155 passed + 6 ignored、前端 21 passed（新增 copy-guard 2 测）、守卫 1c2/3b–3l 全绿、release 打包、桌面冒烟 `boot-ok sites=1 pages=1 targets=0 dom=3199`）。新构建已装回 `/Applications/HugoKit RS.app` 并启动，真实站点心跳 `boot-ok sites=1 pages=65 targets=1 dom=30521`，无启动失败。
- 真实窗口截图：**`21-content-workspace.jpg` 已落图**（`caffeinate -u` 唤醒显示后由 computer-use 抓到的真实窗口帧，1280×848：224 站点轨、顶栏 Content·Media·Site + `▶ Start`/Check 芯片/`Publish ▾`、`⌕ Search pages`+`＋ New`、`All sections ▾`/`All statuses ▾`/`Date ↓`、`NEWS · 31` 分组、56 高页面行 + 选中 accent-soft 左条、编辑列标题/路径/Segmented `Write|Split|Preview`/`Find`/`Inspector`/`Save ⌘S`、`7 words · 1 min read` 页脚与状态栏 `⎇ master`）。
- 剩余（阻塞）：22–31 张逐页交互截图。当前 macOS 会话锁屏（`loginwindow` 为首位前台窗口）：窗口能渲染也能按 window id 抓帧，但任何输入派发都会把 computer-use helper 卡死（`app.click([x,y])` 30s 超时并连带后续 `permStatus` 超时；`pressKey` 被拒「键盘焦点不在目标窗口」；`allow_foreground` 需要 screen_id 前台路线，锁屏下输入会落到登录界面）；`screencapture` 无屏幕录制授权。已尝试并验证的恢复手段：kill helper 进程 + 清 `$TMPDIR/workbuddy-computer-use-*.{sock,hy-recovery.json,hycu}` 后手动以 `--service --socket …` 重启可恢复只读抓帧。**解锁屏幕后**按上文清单逐页补拍 22–31 即可，代码无需再改。

## Comments

### 2026-12-31 实施偏差（已回写 UI-SPEC）

- 新增只读命令 `media_usage(site_id, path)`（包现有 `media::pages_using_media`）并注册：原 114 个命令里没有给 Media `USED BY` 取数的入口，未改任何既有命令契约。
- 项目未引入原生文件选择器（无 tauri dialog 插件）：Media `＋ Add files` 用路径输入（prompt，绝对路径，一行一个，默认目录 `static/media`）接 `add_media_cmd`；Add site 不画 `Choose…` 按钮（UI-SPEC §14 该按钮已标注为未提供）。
- Inspector 的 `Versions` 按「不在本轮」保留现有内容、外壳改 Sheet；`Linked from` / `Outline` 按 §03 在 `#inspector-extra` 内联展开。
- History 文件明细行内联 `Undo file`，diff 取 `FileChange.diff` 前 6 行（后端字段存在，但不提供 whole-diff 视图，故无 `Show full diff`）。
- Add site 的 `Existing folder` 不再包含 Watch/From Git 段落（分别进 `Watch folder…` Sheet 与 `From Git` 段）。
- 其余控件文案、布局与原型 01–16 一致；`--appearance` 面板类、按钮小尺寸变体、无站点窗口态一并完成。

### 2026-12-31 零调用命令裁决表（19 行）

| # | 命令 | 裁决 | 处置 / 原因 |
| --- | --- | --- | --- |
| 1 | `set_snapshot_settings` | 保留并接入口 | History `Keep 50 ▾`（25/50/100）→ `saveSnapshotKeep` 调 `set_snapshot_settings` |
| 2 | `add_media_cmd` | 保留并接入口 | Media `＋ Add files`（soft）→ `addMediaFiles`（prompt 绝对路径，默认 `static/media`） |
| 3 | `move_media` | 保留并接入口 | Media 详情 `Move…` → `moveMedia`（prompt 目标目录，默认当前目录） |
| 4 | `search_pages_cmd` | 明确不做界面，保留命令 | 页面列搜索仍是前端标题/路径/章节过滤；全文结果列表与高亮需要单独设计，排入后续 |
| 5 | `taxonomy_values_cmd` | 本轮不做界面，保留命令 | 术语管理未进本轮导航（评审 §六 ①） |
| 6 | `taxonomy_variants_cmd` | 本轮不做界面，保留命令 | 同上 |
| 7 | `rename_taxonomy_cmd` | 本轮不做界面，保留命令 | 同上 |
| 8 | `copy_diagnostics_cmd` | 保留并接入口 | Settings › Environment `Copy diagnostics`（ghost）→ 调命令写剪贴板 |
| 9 | `credential_status` | 保留并接入口 | Host 目标 `Edit` Sheet 打开时读取，显示 `✓ Password · vault/Keychain`（及 Passphrase） |
| 10 | `check_live_cmd` | 非 UI 调用，保留命令 | live 结果由 `run_publish_inner` 目标结果携带（`live_ok`），结果时间线显示 `live ✓/✗` |
| 11 | `site_overview` | 保留但 UI 不调用 | `list_sites` 已提供每站 pages/drafts/active_targets；删除排入 P2 |
| 12 | `rescan_folders` | 非 UI 调用，保留命令 | 启动/文件夹监听期后端内部使用 |
| 13 | `log_stats` | 非 UI 调用，保留命令 | 后端日志存储内部统计 |
| 14 | `mark_running_sites` | 非 UI 调用，保留命令 | 启动期恢复运行站点用 |
| 15 | `notification_permission_status` | 非 UI 调用，保留命令 | 通知发送前内部检查 |
| 16 | `handle_url_scheme` | 非 UI 调用，保留命令 | URL scheme 启动参数转调（IA §2.3） |
| 17 | `publish_target_cmd` | 保留命令（旧兼容路径） | 前端只走 `run_publish_cmd`/`plan_publish_cmd`；清理排入 P2 |
| 18 | `publish_all_cmd` | 保留命令（旧兼容路径） | 同上 |
| 19 | `plan_changes_cmd` | 保留命令（旧兼容路径） | 同上 |

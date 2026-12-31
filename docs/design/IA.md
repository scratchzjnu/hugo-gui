# HugoKit RS 信息架构与界面归类

日期：2026-12-31 · 状态：已定稿（交接基线）· 原型：`docs/design/prototype/hugokit-rs-ui-prototype.drawio`

本文件回答三个问题：用户用 Hugo 管内容时实际要完成的活有哪些；这些活现在散落在哪些入口；重设计后每个功能唯一的归属在哪。界面细节（尺寸、颜色、组件、逐屏文案）见 `docs/design/UI-SPEC.md`，视觉真值以 drawio 原型为准。

## 1. 用户任务链

Hugo 站点的日常被一条链串起来，界面按这条链组织，而不是按后端模块组织：

**选站点 → 写内容 / 管媒体 → 调配置与外观 → 本地预览 → 检查 → 发布 → 后悔了能回滚**

对应的九个任务域（J1–J9）与功能清单（`docs/research/FEATURE-INVENTORY.md` F01–F12）的归属：

| 任务域 | 用户的问题 | 覆盖的功能 | 唯一归宿 |
| --- | --- | --- | --- |
| J1 进入站点 | 从哪打开我的站点？ | 添加已有 / 新建 / 从 Git 导入、保存目录与后台配置检测、站点搜索、置顶分组归档、站点菜单 | 站点轨 + Add Site 面板 |
| J2 写作与组织 | 页面在哪、怎么写、怎么理？ | 页面列表、搜索、筛选排序、新建、Write/Split/Preview、front matter、查找替换、补全、复制/移动/翻译/存为 archetype/删除、批量、拖入 | Content 工作区（列表 + 编辑器 + Inspector） |
| J3 媒体 | 图放哪、怎么管理？ | 媒体网格、相册、添加/拖入、Quick Look、重命名、移动、删除、引用提示 | Media 工作区（网格 + 详情） |
| J4 配置与外观 | 站点怎么设？ | Config 结构化/Raw + diff、主题列表/新建、模板树与预览、服务器参数 | Site › Config / Appearance / Server |
| J5 本地预览与服务 | 站点现在长什么样？ | 启停/重启、地址打开、端口与标志、日志、清缓存、QR | 顶栏服务控件 + 状态栏 Log + Site › Server |
| J6 检查 | 能发了吗？哪里坏了？ | 隔离构建、评分、findings、Fix 预览、构建趋势 | Site › Check（顶栏状态芯片唯一入口） |
| J7 发布 | 把成品送出去 | 源码提交与推送、目的地（FTP/SFTP、本地目录、GitHub Pages、外部构建提醒）、构建标志、计划/确认/结果/重试 | Publishing 设置（管理）+ 顶栏 Publish 面板（执行） |
| J8 回滚保护 | 改坏了怎么办？ | 写前快照、History 操作列表、逐文件 diff、Undo file、Restore、保留份数 | Site › History + Inspector › Versions |
| J9 应用级 | 这台机器上的工具与账号 | Hugo/Git/Sass 检测与安装、GitHub 账号、通知、更新、Reference、诊断/崩溃恢复 | 站点轨底部（Settings / Reference）+ Add Site 内联安装引导 |

## 2. 现状审计：重复入口与冗余文案

### 2.1 同一功能出现在多处（违反「一个功能一个家」）

| 功能 | 现在出现在 | 问题 | 重设计后 |
| --- | --- | --- | --- |
| 启动 / 停止 / 重启服务 | 顶栏 Start · Stop；侧栏站点圆点也能点；Site › Server 里的 Restart；快捷键 ⌘R / ⌘.；菜单栏图标（platform.rs:158-182）；URL scheme Start/Stop/Restart（urlscheme.rs:9-13） | 三处 GUI 控制同一个进程，另有三个系统级入口 | 顶栏服务控件唯一 **GUI** 启停（▶ Start ／ ● 地址 + ↻ + ■）；侧栏圆点只表示状态不可点；Server 页只留参数与维护；系统入口保留但只转调同一动作（§2.3） |
| 检查结果入口 | 顶栏 Check 按钮；Site › Check 页；发布面板自动检查；快捷键 ⌥⌘P；URL scheme Check | 两个按钮入口 + 一个自动流程 + 两个系统入口 | 顶栏一个状态芯片（✓ Ready / ! N issues）→ 进 Site › Check；发布面板内联同一份结果；⌥⌘P 与 URL scheme 转调同一动作（§2.3） |
| 模板预览 | 顶栏 Templates 按钮；Site › Theme 里的模板树（另：顶栏预览标题声称 `⇧⌘T`，`onKey` 里并无此分支——虚假承诺） | 同一个模板树两处入口 | 只留 Site › Appearance（主题 + 模板 + 预览，右卡内联帧）；删掉未实现的 `⇧⌘T` 文案或补齐分支 |
| 发布执行 | 顶栏 Publish to X；Site › Publishing 每个目的地行上的 Publish；Publish to All；快捷键 ⌘P | 三个执行入口、状态回写互相打架 | 顶栏 Publish ▾ 唯一执行入口（菜单：All destinations / 单目的地）；Publishing 页只管理不做发布；**唯一例外**：结果 Sheet 里的 `Try again (n)` 只重跑失败目标，属失败后的下一步；⌘P 属系统层（§2.3） |
| 目的地管理 | Publishing 页行内按钮 + 「Publish Here」 | 管理动作与执行动作混在同一行 | Publishing 行只留状态 + ⋯（Edit / Pause / Resume / Remove） |
| Hugo Reference | 顶栏 Reference 按钮 | 全局查表工具占着站点工作区顶栏 | 移到站点轨底部（全局入口），与 Settings 并列 |
| 日志 | 顶栏 Log (n) 按钮 | 与服务器状态、错误数分散 | 底部状态栏右端 Log 开关 + 错误数 |
| 站点总览 | Site › General（pages / drafts / targets 三个数字） | 与列表、检查、状态栏重复 | 删除；信息在各自发生地就地显示 |
| 添加站点 | 轨底「Add Site」与「New Site」两个按钮；Add Site 面板内的 Watch folder | 同属「加一个站点」 | 一个「＋ Add site ▾」菜单：Existing folder / New site / From Git / **Watch folder…**（watch_folder 不能丢） |
| 设置 | 有站点时在轨底；无站点时顶栏又出现一个 Settings | 两处 | 只在轨底 |
| 媒体操作 | 卡片上 Quick Look / Rename / Trash 三个按钮 + 快捷键 + 拖拽 | 卡片被按钮塞满 | 卡片只显示缩略图与名称；动作在右侧详情面板 + 快捷键 |
| 页面操作 | Inspector 里 6 个按钮常驻 | 与编辑区按钮职责不同但视觉重量相同 | 保留在 Inspector，改为紧凑列表（Duplicate / Rename / Translate / …） |

### 2.2 冗余与过时文案（逐条给出处置）

判据：**界面文字只有三种可以留**——① 控件标签（按钮动宾、标题名词）；② 防止出错的约束（格式、范围、后果）；③ 失败后的下一步。其余一律删。

| 位置 | 现在写的 | 判定 | 处置 |
| --- | --- | --- | --- |
| 编辑器无选中 | "Select a page, or press ⌘N to write a new one." | 教程句 | 空状态一行按钮：`＋ New page`（⌘N 在按钮上） |
| 无站点 | "Open or create a Hugo site to get started." | 说明句 | 空状态只有 `＋ Add site` |
| 无站点选 Site 分区 | "Choose a section on the left." | 无信息量 | 删除；Site 工作区默认落 Config |
| 媒体空 | "No media yet. Use Add Media for a new album, or drop files in Finder." | 说明句 | `＋ Add files` 空状态按钮 + 「Drop files to add」占位一句 |
| 媒体快捷键提示条 | "Arrow keys move · Space Quick Look · Return rename · ⌘⌫ move to Trash" | 教程条 | 删除（快捷键进菜单/工具提示） |
| Publishing 源管理 | "Each publish commits source locally first; with the switch on it is pushed to this remote. Credentials try the site SSH key, then the site token, then whatever the system already has." | 两行机理解释 | 删除；状态用结果表达（`✓ Connected · SSH key`），凭据优先级写进凭据区 placeholder |
| 源推送诊断 | "Tried: system credentials · repo · branch — configure a token or SSH key above if the system credential is not enough" | 排障长句 | 失败一行：`✗ Cannot reach github.com · Add credential`（右侧按钮） |
| History 页头 | "Snapshots live in Application Support, never in your repository." | **过时且错误**（ADR-0007 后快照在站点 `.hugokit/snapshots/`） | 删除整句 |
| Add Site 目录说明 | "Pick the folder that holds the site (its Hugo config, source repository and, once publishing, everything HugoKit manages under .hugokit/). The configuration check starts as soon as a folder is chosen." | 三行说明 | 删除；字段标签 `Save directory` + 检测区标题 `Configuration check` 自解释 |
| 本地目录目的地 | "Built into an isolated folder first, then synced incrementally (only files this app synced before are touched)." | 机理解释 | 删除；字段本身说明一切 |
| 外部构建目的地 | "No build and no upload: HugoKit only reminds you… Requires 「Push source files to Git remote」…" | 说明段 | 面板内一行状态：`Reminder only — requires source push`（未开时给出可点开关） |
| 发布计划模态 | "Nothing to commit — working tree is clean (no git repository yet; one will be initialised)." | 长括号句 | 分成两种短句：`Working tree clean` ／ `No repository yet — will be initialised` |
| 发布计划源段 | "Source push is off — source is only committed locally." | 解释 | `Local commit only` |
| 发布计划目标行 | 每行重复 "Everything is up to date." | 重复句 | 只在有变更时列出计数，无变更行显示 `—` |
| 发布按钮 | "Publish to production" 与 "Publish to All (3)" 混用 | 命名不一致 | 顶栏 `Publish ▾`；面板标题 `Publish`；菜单项 `All destinations (3)` / 各目的地名 |
| Check 空态 | "Press “Run Check” to build the site into .hugokit/ and inspect it." | 说明句 | `Run check` 按钮 |
| Check 评分副标题 | 长命令行 | 调试信息 | 命令行进日志抽屉；卡片只留 `1.4 s · 65 pages · Hugo 0.146.2` |
| 按钮文案 | "Save Source Settings" · "Test Connection" · "Add Output Destination…" · "Check Again" · "New Blank Theme" | 冗长/大小写不一 | `Save` · `Test` · `Add destination` · `Check again` · `New theme`；统一句首大写 |
| 端口冲突 | "Port 1313 is in use" + 长解释 | 可留但收敛 | 标题 `Port 1313 is in use` + 两个动作 `Use 1314` / `Cancel`（**issue 36 已改为顶栏下非阻断提示条，见 §4**） |
| 配置空 / 加载中 | "Loading config…" | 可留一行 | 保留骨架行即可，不写句子 |
| Server 区 | "Running at localhost:1313" / "Stopped" 与顶栏重复 | 重复状态 | 删除，Server 页不含运行状态 |
| GitHub 未登录说明（UI:222） | "GitHub only issues device codes to registered OAuth Apps: create one at github.com/settings/applications …" | OAuth 机理解释（上一轮漏网） | 删；UI-SPEC §15 保留 `Client ID` 输入 + placeholder `Client ID` |
| PAT 说明（UI:238） | "Create a token at github.com/settings/tokens with repo and workflow … checked with GitHub before being stored in the Keychain." | 教程句 | 改为约束行 `Token scopes: repo, workflow` |
| SSH 身份提示（UI:225） | "No token yet, but the SSH key … is registered to GitHub account … publishing pushes over SSH without any token. Workflow status … still need a sign-in." | 两句机理解释 | 状态行 `SSH key detected · @login` |
| 通知设置（UI:855） | "Banners are posted through macOS Notification Center. If none appear, allow notifications for Script Editor / HugoKit RS …" | 解释句，且与 `notification_permission_status` 的 hint 重复 | 删；按 UI-SPEC §15 的 `Allow notifications` / `Open System Settings` |
| 更新说明（UI:866） | "Current version …. Checks the release feed only — no identifiers are sent." | 解释遥测原理 | 只留 `Version 1.0.0` |
| Git 检测说明（UI:861） | "… — used for source versioning and publishing" | 解释用途 | 删后半句 |
| 批量编辑（UI:987） | "A full diff preview is written to Site › History before anything changes." | 机理解释 + **与代码矛盾**（`batch_edit` 只写快照，无 diff 预览面板） | 改成后果提示 `6 pages will be changed` |
| 崩溃报告（UI:1019） | "The last run crashed. This report stays on this Mac and was not uploaded anywhere." | 第二句是隐私解释 | 留首句，删第二句 |
| 发布规划中 / 进行中（UI:1043,1044） | "Running the pre-publish check for …" / "Committing source, pushing if enabled, then publishing to …" | 说明句 + 解释发布顺序 | `Checking…` / `Publishing…`（并给 running 态 `Cancel`） |
| 发布计划错误（UI:1054） | "The site check found blocking errors:" | 说明句 | 按 UI-SPEC §12：`✕ 2 errors` + `Open Check` |
| QR 说明（UI:998） | "The server is listening on localhost only. Enable \"Preview on this network (--bind 0.0.0.0)\" …, then start the server …" | 教程句且暴露 CLI flag | `Preview on LAN` 开关 + `Restart` 动作；QR 入口在 Server › MAINTENANCE 的 `LAN QR` |
| config/ 目录站点（UI:740） | "Settings live in the config/ folder. Open it in Finder to edit them." | 解释句 | 只留 `Open in Finder` |
| 目录诊断标题（UI:498,502） | "Configuration check · ready / · needs attention" | 与逐条 ✓/✕ 重复的状态 | 标题只写 `Configuration check`；问题态右上计数 `2 issues` |
| 原型 01 正文样例（本轮新引入） | "Sync destinations when the source is ready." | 原型里的说明句会被实现抄走 | 已改为真实界面文案 `Published to production · 7 files` |

### 2.3 非 GUI 入口（受控的第二类入口）

独立评审指出：上一版把「一个功能只有一个家」写得过绝对，而快捷键表（UI:1713-1754）、菜单栏图标（platform.rs:158-182）、URL scheme（urlscheme.rs:9-13）是三套与按钮并列的发起入口。裁决：**唯一归属只约束 GUI 按钮**；下列系统入口保留，但只允许转调同一动作，不得自己维护第二套状态。

| 系统入口 | 现状 | 约束 |
| --- | --- | --- |
| 全局快捷键 | ⌘1/2/3 工作区、⌘N/⌘O/⇧⌘N 新建与添加站点、⌘R/⌘. 启停、⌘P 发布、⌥⌘P 检查、⇧⌘Y 日志、⌥⌘I Inspector、⌘, 设置、⌘S 保存、⌘F 查找；媒体网格方向键/Space/Return/⌘⌫ | 只调用与对应按钮/菜单项相同的函数；不得直接改 `S` 里的状态后绕过管线 |
| 菜单栏图标（extra） | Open in Browser / Restart / Stop（按站点 id） | 保留；动作等同顶栏服务控件 |
| URL scheme `hugokit-rs://` | `start / stop / restart / stopAll / check / publish / open …`（urlscheme.rs:9-13） | 保留；动作等同 GUI，结果照常走状态回写与通知 |
| 文案里的快捷键 | `⇧⌘T`（模板预览，无实现）、`⌘↩`（Sheet 主按钮，无实现） | 要么实现，要么删文案；不允许只在标题里声称 |

## 3. 设计原则

0. **写作与发布优先**：这个应用不是常驻工具，绝大多数时间是「选定站点 → 写内容 / 发内容」。站点轨是低频导航，可折叠（⌘\，默认展开，折叠后为 0 宽，写作区拿回全部宽度）；折叠状态记全局设置，不占站点设置。
1. **一个功能只有一个家（GUI 内）**：任一件事只能从一个 GUI 入口发起；其他位置最多只读地显示它的结果（状态、计数、摘要）。快捷键、菜单栏图标、URL scheme 登记在 §2.3，只转调同一动作，不算第二个家。
2. **三层骨架**：全局（站点轨）→ 工作区（Content · Media · Site）→ 详情（编辑器 / 设置页 / 面板）。导航只有这一条路径。
3. **状态就近、操作就地**：运行状态在顶栏服务控件；检查结果在顶栏芯片；发布结果在发布面板。不再把同一状态抄到多个页面。
4. **文字即标签**：按钮动宾、标题名词、字段标签短；说明句只在三种情形出现（约束 / 后果 / 失败下一步），且每屏不超过一行。
5. **原型即规格**：任何看得见的变化，先改 `docs/design/prototype/*.drawio` 对应页与 `UI-SPEC.md`，再写代码；PR 附对应页的 PNG。

## 4. 导航模型

```
站点轨 (224，可折叠 224 ⇄ 0，⌘\)
├─ 搜索站点 · 站点列表（圆点=运行状态，仅指示）
├─ ＋ Add site ▾  →  Existing folder / New site / From Git / Watch folder…
└─ Settings ⌘,   ·   Reference
工作区顶栏 (48)
├─ Content | Media | Site                  （左：工作区切换）
└─ [服务控件] [检查芯片] [Publish ▾]        （右：当前站点的执行动作）
Content：页面列表 (324) | 编辑器 + Write/Split/Preview | Inspector (272，可收起)
Media  ：媒体网格 + 筛选 | 详情面板 (276)
Site   ：子导航 (220) | 详情
          SITE     Config · Appearance · Server
          PUBLISH  Check · Publishing
          DATA     History
状态栏 (26)：⎇ 分支 · 变更数  …  ! 错误数  ·  Log
```

全局面板（Sheet，居中遮罩）：Publish（计划 → 进行中 → 结果）、Add site（含后台配置检测）、Settings、Versions、Fix 预览、Batch edit、Media lightbox、Clean public confirm、QR、Template preview、Reference、Site menu。
端口冲突不是 Sheet：顶栏下非阻断提示条 `Port banner`（`Use N as default` / `Stop server` / `×`），Server 页 PORT 行同步显示实际端口与 `Use N`。

## 5. 屏幕清单（drawio 页 ↔ 实现对象）

| 页 | 名称 | 对应界面 | 关键内容 |
| --- | --- | --- | --- |
| 01 | Design System | — | 色板、字阶、间距、按钮/输入/开关/分段/胶囊/行/面板 |
| 02 | Shell — Content | `render()` 外壳 + Content | 站点轨含运行点、**折叠控件 `‹`（折叠后顶栏左 `›`）**、顶栏三工作区、Pages 列表（跨年日期带年份）、Write 编辑器、状态栏；折叠态几何见 UI-SPEC §02 |
| 03 | Editor — Inspector | `renderInspector` | front matter 字段、Resources、Linked from/Outline/Versions（点击在按钮行下方展开结果区 `#inspector-extra`，不跳页）、页面动作列表 |
| 04 | Editor — Split preview | `renderMainColumn` split | 编辑器 + 真实服务器预览并排，预览页头只留地址 |
| 05 | Media | Media 工作区 | 网格（图片卡显示真实缩略图）、专辑筛选（`Images`/`Video`/`Documents` 与 01 同大小写）、选中态、右侧详情（大图预览 + Modified + `USED BY` 页面/模板配置两类 + 动作）、点击图片打开 `Media lightbox`；`＋ Add files` 走 `add_media_cmd`，`Search media` 是前端本地过滤 |
| 06 | Site — Config | `renderSiteSection("config")` | Structured/Raw 分段、分区表单、脏状态计数、Revert/Save；diff 在 Raw 即见，Structured 保存前用 Fix preview 同款 Sheet（不单独画页） |
| 07 | Site — Appearance | `renderSiteSection("theme")` | 主题列表 + New theme、模板树（来源胶囊）、`Preview with ▾` 选真实内容页（`template_preview_info` 已支持 `page_path`）；预览是右卡内联帧，**不开 Sheet** |
| 08 | Site — Server | `renderSiteSection("server")` | 端口（冲突时显示 `Running on N (M in use)` + `Use N` 与顶栏下 `Port banner`）、6 个运行标志（含 `Open in browser when starting`，须接 `set_server_options`）、维护动作 `Clear cache` / `Clean public/`（二次确认 Sheet）/ `LAN QR`（无状态文案、无启停重复） |
| 09 | Site — Publishing | `renderSiteSection("publishing")` | Source 区（开关/仓库/分支/Test/`Credentials…` Sheet）、Destinations 行 + ⋯（`Set up Pages` 仅 GitHub Pages 目标出现）、Build 摘要行 |
| 10 | Site — Check | `renderCheckView` | 评分卡（`Site health score` + 分级摘要 + 一行元信息，删除现有 4 个 stat 卡片）、findings 分级、`Fix` soft（`workflow-conflict` 另有第二按钮 `Keep Actions…`）；首次未跑过按钮为 `Check` |
| 11 | Site — History | `renderSiteSection("history")` | 保留份数（`set_snapshot_settings`）、操作行、展开的 diff、Undo file / Restore；`Open folder` 目标 `<site>/.hugokit/snapshots/`；**无 `Show full diff`**（后端不返回 diff 文本） |
| 12 | Publish — Review | `publish` 模态 plan 阶段 | Check 行（`2 warnings` 点击跳 Check 页、无过滤控件）、Source 变更、Destinations 计数、Cancel / Publish |
| 13 | Publish — Result | `publish` 模态 done 阶段 | 成功步骤时间线（`Committed 3 files`，后端不返回 hash；`workflow completed`，不报 run 号）；右侧失败变体（原因 + Try again） |
| 14 | Add site | `add-site` / `new-site` / Git 导入 | 三段切换、Save directory、后台配置检测两种状态（就绪 / 需处理 + 建议配置）；原型画的是 Existing folder 两态，**New site 保留 `Config format` + 5 个 starter 选项 + `Initialise Git`，From Git 保留 `Repository URL` + 父目录（`Into folder`）**，控件形态沿用现状（UI-SPEC §14） |
| 15 | Settings | `settings` 模态 | 左侧分类（General / Notifications / GitHub / Environment / Updates）+ 右侧表单；General 含 `Appearance` 四选一，Notifications **四个**开关，GitHub 含 `Client ID` 输入；原型只画 General，其余四类以 UI-SPEC §15 为准 |
| 16 | Navigation map | — | 导航树（含 `Rail toggle ⌘\` 一行）+ 「入口收敛」清单（给开发对照） |

## 6. 不在本轮原型内（开发时按现状保留）

- 应用菜单、全局快捷键表、菜单栏图标、更新检查、崩溃恢复、诊断复制：无界面形态变化，沿用现有实现。
- 站点列表的置顶/分组/归档菜单、语言翻译、批量编辑、Fix 预览、Versions、Template preview、QR、Reference 的**内部内容**沿用现状；本轮只统一它们的入口与外壳（Sheet 标题、按钮命名）。
- 多语言/多主题等未在真实站点出现的能力不新增界面。
- `Credentials…` Sheet（Publishing › Source 的凭据）、`LAN QR`（Server）、Versions / Fix preview / Batch edit / Site menu / Reference 的**内部内容**沿用现状，只统一外壳与入口。
- 独立评审列出的 19 个「已注册命令、前端零调用」的处置（保留并接入口 / 明确不做 / 删除）写进 issue 35 第 8 步，逐条有去处，不允许无声丢失。

## 7. 交接

- 实施拆解与验收标准：`.scratch/hugokit-replica/issues/35-ui-ia-redesign-implementation.md`（`Status: done`，Owner: UI + QA）。
- 首次公开测试审计修复与原型回写：`.scratch/hugokit-replica/issues/36-beta-audit-fixes.md`（`Status: done`）；ADR-0009，原型 05/08/10 页与渲染图同步更新；P3 打磨与补测见 issue 37。
- 决策记录：`docs/adr/0008-ui-information-architecture-and-prototype-first.md`。
- 质量门槛：`docs/QUALITY-GATES.md` L19（界面改动必须挂原型页与设计系统组件）、L21（交接单必须覆盖注册命令 → 界面入口的映射）。
- 独立评审：`docs/design/SUBAGENT-FEATURE-AUDIT.md`（子智能体以代码为准的 A–K 功能归类、重复入口与文案漏网、逐页评审、P0/P1/P2）；P0 的设计侧裁决已并入本文件、`UI-SPEC.md` 与原型，功能侧（19 命令裁决、逐页漏做项）并入 issue 35。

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
| 启动 / 停止 / 重启服务 | 顶栏 Start · Stop；侧栏站点圆点也能点；Site › Server 里的 Restart | 三处控制同一个进程 | 顶栏服务控件唯一启停（▶ Start ／ ● 地址 + ↻ + ■）；侧栏圆点只表示状态不可点；Server 页只留参数与维护 |
| 检查结果入口 | 顶栏 Check 按钮；Site › Check 页；发布面板自动检查 | 两个按钮入口 + 一个自动流程 | 顶栏一个状态芯片（✓ Ready / ! N issues）→ 进 Site › Check；发布面板内联同一份结果 |
| 模板预览 | 顶栏 Templates 按钮；Site › Theme 里的模板树 | 同一个模板树两处入口 | 只留 Site › Appearance（主题 + 模板 + 预览） |
| 发布执行 | 顶栏 Publish to X；Site › Publishing 每个目的地行上的 Publish；Publish to All | 三个执行入口、状态回写互相打架 | 顶栏 Publish ▾ 唯一执行入口（菜单：Publish to All / 单目的地）；Publishing 页只管理不做发布 |
| 目的地管理 | Publishing 页行内按钮 + 「Publish Here」 | 管理动作与执行动作混在同一行 | Publishing 行只留状态 + ⋯（Edit / Pause / Resume / Remove） |
| Hugo Reference | 顶栏 Reference 按钮 | 全局查表工具占着站点工作区顶栏 | 移到站点轨底部（全局入口），与 Settings 并列 |
| 日志 | 顶栏 Log (n) 按钮 | 与服务器状态、错误数分散 | 底部状态栏右端 Log 开关 + 错误数 |
| 站点总览 | Site › General（pages / drafts / targets 三个数字） | 与列表、检查、状态栏重复 | 删除；信息在各自发生地就地显示 |
| 添加站点 | 轨底「Add Site」与「New Site」两个按钮 | 同属「加一个站点」 | 一个「＋ Add site ▾」菜单：Existing folder / New site / From Git |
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
| 端口冲突 | "Port 1313 is in use" + 长解释 | 可留但收敛 | 标题 `Port 1313 is in use` + 两个动作 `Use 1314` / `Cancel` |
| 配置空 / 加载中 | "Loading config…" | 可留一行 | 保留骨架行即可，不写句子 |
| Server 区 | "Running at localhost:1313" / "Stopped" 与顶栏重复 | 重复状态 | 删除，Server 页不含运行状态 |

## 3. 设计原则

1. **一个功能只有一个家**：任一件事只能从一个入口发起；其他位置最多只读地显示它的结果（状态、计数、摘要）。
2. **三层骨架**：全局（站点轨）→ 工作区（Content · Media · Site）→ 详情（编辑器 / 设置页 / 面板）。导航只有这一条路径。
3. **状态就近、操作就地**：运行状态在顶栏服务控件；检查结果在顶栏芯片；发布结果在发布面板。不再把同一状态抄到多个页面。
4. **文字即标签**：按钮动宾、标题名词、字段标签短；说明句只在三种情形出现（约束 / 后果 / 失败下一步），且每屏不超过一行。
5. **原型即规格**：任何看得见的变化，先改 `docs/design/prototype/*.drawio` 对应页与 `UI-SPEC.md`，再写代码；PR 附对应页的 PNG。

## 4. 导航模型

```
站点轨 (224)
├─ 搜索站点 · 站点列表（圆点=运行状态，仅指示）
├─ ＋ Add site ▾  →  Existing folder / New site / From Git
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

全局面板（Sheet，居中遮罩）：Publish（计划 → 进行中 → 结果）、Add site（含后台配置检测）、Settings、Versions、Fix 预览、Batch edit、Port conflict、QR、Template preview、Reference、Site menu。

## 5. 屏幕清单（drawio 页 ↔ 实现对象）

| 页 | 名称 | 对应界面 | 关键内容 |
| --- | --- | --- | --- |
| 01 | Design System | — | 色板、字阶、间距、按钮/输入/开关/分段/胶囊/行/面板 |
| 02 | Shell — Content | `render()` 外壳 + Content | 站点轨含运行点、顶栏三工作区、Pages 列表、Write 编辑器、状态栏 |
| 03 | Editor — Inspector | `renderInspector` | front matter 字段、Resources、Linked from/Outline/Versions、页面动作列表 |
| 04 | Editor — Split preview | `renderMainColumn` split | 编辑器 + 真实服务器预览并排，预览页头只留地址 |
| 05 | Media | Media 工作区 | 网格、专辑筛选、选中态、右侧详情（信息 + 动作） |
| 06 | Site — Config | `renderSiteSection("config")` | Structured/Raw 分段、分区表单、脏状态计数、Revert/Save、diff |
| 07 | Site — Appearance | `renderSiteSection("theme")` | 主题列表 + New theme、模板树（来源胶囊）、Preview with |
| 08 | Site — Server | `renderSiteSection("server")` | 端口、运行标志、维护动作（无状态文案、无启停重复） |
| 09 | Site — Publishing | `renderSiteSection("publishing")` | Source 区（开关/仓库/分支/Test/凭据）、Destinations 行 + ⋯、Build 摘要行 |
| 10 | Site — Check | `renderCheckView` | 评分卡（一行元信息）、findings 分级、Fix 按钮 |
| 11 | Site — History | `renderSiteSection("history")` | 保留份数、操作行、展开的 diff、Undo file / Restore |
| 12 | Publish — Review | `publish` 模态 plan 阶段 | Check 行、Source 变更、Destinations 计数、Cancel / Publish |
| 13 | Publish — Result | `publish` 模态 done 阶段 | 成功步骤时间线；右侧失败变体（原因 + Try again） |
| 14 | Add site | `add-site` / `new-site` / Git 导入 | 三段切换、Save directory、后台配置检测两种状态（就绪 / 需处理 + 建议配置） |
| 15 | Settings | `settings` 模态 | 左侧分类（General / Notifications / GitHub / Environment / Updates）+ 右侧表单；Hugo/Git 检测并入 Environment |
| 16 | Navigation map | — | 导航树 + 「入口收敛」清单（给开发对照） |

## 6. 不在本轮原型内（开发时按现状保留）

- 应用菜单、全局快捷键表、菜单栏图标、更新检查、崩溃恢复、诊断复制：无界面形态变化，沿用现有实现。
- 站点列表的置顶/分组/归档菜单、语言翻译、批量编辑、Fix 预览、Versions、Template preview、QR、Reference 的**内部内容**沿用现状；本轮只统一它们的入口与外壳（Sheet 标题、按钮命名）。
- 多语言/多主题等未在真实站点出现的能力不新增界面。

## 7. 交接

- 实施拆解与验收标准：`.scratch/hugokit-replica/issues/35-ui-ia-redesign-implementation.md`（`Status: ready-for-agent`，Owner: UI + QA）。
- 决策记录：`docs/adr/0008-ui-information-architecture-and-prototype-first.md`。
- 质量门槛：`docs/QUALITY-GATES.md` L19（界面改动必须挂原型页与设计系统组件）。

# HugoKit RS 界面规格（UI-SPEC）

配套：`docs/design/IA.md`（为什么这样归）、`docs/design/prototype/hugokit-rs-ui-prototype.drawio`（视觉真值，共 16 页）。
界面语言：英文（沿用现有）。本规格里的尺寸以 1280×820 默认窗口为准，单位为 px。每页渲染图在 `docs/design/prototype/renders/NN-*.jpg`。

## 1. 设计令牌（沿用并补全 `ui/src/styles.css` 的 :root）

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| `--bg` | `#F6F5F3` | 窗口底色、分段控件槽 |
| `--rail` | `#EFEDE8` | 站点轨 |
| `--panel` | `#FFFFFF` | 面板、卡片、Sheet |
| `--border` | `#E3E0DA` | 分隔线与默认描边 |
| `--border-strong` | `#D5D1C8` | 输入框描边、选中描边 |
| `--text` | `#23211D` | 主文字 |
| `--muted` | `#77716A` | 次要文字、字段标签、占位 |
| `--faint` | `#A39E95` | 元信息弱化、禁用 |
| `--accent` | `#E4572E` | 主按钮、激活指示、选中描边 |
| `--accent-ink` | `#C4431F` | 浅底上的强调文字（soft 按钮、激活标签） |
| `--accent-soft` | `#FDE8E0` | 选中行、soft 按钮底 |
| `--green` / `--green-soft` | `#2F8F4E` / `#E7F3EA` | 运行中、通过、连接成功 |
| `--amber` / `--amber-soft` | `#C98A12` / `#F9EFD6` | 草稿、跳过、提醒 |
| `--red` / `--red-soft` | `#C93A3A` / `#FBE1E1` | 错误、失败、危险动作 |
| `--info` / `--info-soft` | `#32608F` / `#E5EEF7` | 中性提示（Note）、外部构建 |

圆角：窗口/Sheet `14`，卡片 `10`，输入/按钮/分段项 `7`，列表选中行 `8`，状态点/胶囊 `999`。
间距：4 的倍数。面板内边距 24（栅格）/ 16（紧凑列）；行内水平内边距 10；字段行垂直间距 10。
字体：`-apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif`；等宽 `"SF Mono", ui-monospace, Menlo, monospace`。

| 层级 | 字号/字重 | 行高 | 用途 |
| --- | --- | --- | --- |
| Display | 18 / 600 | 24 | 详情页标题、Sheet 标题 |
| Title | 15 / 600 | 20 | 品牌字、空状态标题 |
| Body | 13 / 400（强调 600） | 18 | 正文、列表标题、字段值 |
| Secondary | 12 / 400 | 16 | 行元信息、helper（全屏 ≤1 行） |
| Overline | 10 / 600，字距 .06em，全大写 | 14 | 分组小标题（SITE、PUBLISH、NEWS · 12） |
| Mono | 12 / 400 | 18 | 路径、命令、diff、Markdown 编辑区（13/1.6） |

## 2. 组件规格

- **Button**：高 30（regular）/ 26（small）；水平内边距 10；圆角 7；字号 12（regular 视语境 12–13）。
  变体：`default`（白底 + `--border`）、`primary`（`--accent` 底白字）、`soft`（`--accent-soft` 底 + `--accent-ink` 字、无描边）、`ghost`（透明无描边，hover 才出色块）、`danger`（透明底红字）。禁用统一 `opacity .45`。图标按钮 26×26。
- **Input / Select**：高 30，圆角 7，描边 `--border-strong`，focus 描边 accent；placeholder 用 `--faint`；路径/分支/仓库用等宽 12。
- **Search field**：高 30，底 `--bg`，无描边或 `--border`，左放 ⌕ 图形，快捷键提示在右侧 11px `--faint`。
- **Segmented**：槽 `--bg`，圆角 8，内边距 2；项高 24；选中项白底 + `--border` + 600 字重。用于工作区切换之外的二元/三元选择（Write/Split/Preview、Structured/Raw、Add site 的三段）。
- **Switch**：34×20 胶囊；开 = `--accent`，关 = `#D8D4CB`，白色圆钮 16。
- **Pill**：高 20，圆 999，内边距 0 8，字号 11；颜色变体对应 green/amber/red/info/neutral（`--bg` + border）。
- **Status chip**（顶栏检查入口）：高 26，圆 999，左侧状态字形 + 文本：`✓ Ready`（green-soft）／`! 2 issues`（amber-soft，存在 error 时为 red-soft `✕ 2 errors`）；整块可点。
- **行样式**：
  - 站点行 h32：8px 状态点 + 13px 名称；选中白底 + 细描边；圆点不可点。
  - 页面行 h56：标题 13/600 单行省略；次行 11px 元信息「日期 · 词数」，草稿/定时在标题后放 pill；选中 `--accent-soft` + 左侧 3px accent 条。
  - 子导航行 h32：13px；选中 `--accent-soft` + `--accent-ink` 600。
  - 目的/快照/操作行：卡片式，高 ≥56，左侧主体 + 右侧动作。
- **Sheet（面板）**：白底圆角 14，标题 18/600 居左；底部动作右对齐（次要在下、主要在最右）；遮罩 `rgba(20,18,14,.35)`。宽度：Publish 640、Add site 560、Settings 820。
- **Inspector**：宽 272，左边框；分区标题 Overline；字段为 label(11 muted) + input 上下结构；动作是紧凑列表行（h28，hover 底色 `--bg`）。

## 3. 骨架与通用交互

```
┌ 站点轨 224 ─┬ 顶栏 48 ─────────────────────────────────────────────┐
│ (交通灯)    │ Content  Media  Site      [服务控件] [芯片] [Publish▾] │
│ HugoKit     │                                                       │
│ 搜索        ├ 内容区 ───────────────────────────────────────────────┤
│ 站点列表    │                                                       │
│             │                                                       │
│ ＋ Add site │                                                       │
│ ⚙  ?        ├ 状态栏 26：⎇ main · 3 changes      ! 0 errors · Log ─┤
└─────────────┴───────────────────────────────────────────────────────┘
```

- **顶栏左侧**：三个文本式工作区标签（13px），选中加粗 + 2px accent 底条；没有「站点名」重复显示（轨里已选中）。
- **顶栏服务控件**：停止 = `▶ Start`（default 按钮）；运行 = `● localhost:1313 ↗`（绿字白底描边胶囊，点地址开浏览器）+ `↻`（重启）+ `■`（停止）两个 26×26 图标按钮。已运行且无错误时不显示错误数（错误数在状态栏）。
- **顶栏 Publish ▾**：primary 按钮，高 30；菜单项：`All destinations (N)`（N=未暂停数）、分隔线、每个未暂停目的地名（带类型小字），底部 `Manage destinations…` 进 Site › Publishing。
- **状态栏**：左 `⎇ main · 3 changes`（非仓库时 `No repository`，点开为 Source 设置），右 `! 2 errors`（仅 Check 有 error 时红字出现）+ `Log` 开关（打开时高亮）。日志抽屉高 210，沿用现有 All/Errors、复制、导出、清空。
- **Sheet 的打开方式**：顶栏 Publish、轨底 Add site / Settings、Site › Check 的 Fix 预览、Inspector 的 Versions、页面批量、Media 灯箱、Server 的 `Clean public/` 确认等；Esc 关闭，⌘↩ 触发主按钮。
- **端口冲突提示条（非阻断）**：期望端口被占用时顶栏下方出现 `Port N in use · running on M` 一行提示条，动作 `Use M as default` / `Stop server` / `×`；不弹模态、不阻断其他操作，Esc 或下一次采纳/停服/关闭即收起并清 `S.portConflict`。Server 页 PORT 行同步显示 `Running on M (N in use)` + `Use M`。
- **Hugo/Git 缺失**：顶栏 Publish 位置换成 `Install Hugo`（primary）；Git 缺失时 Publish 面板与 Publishing 页显示一行失败态 + `xcode-select --install` 复制按钮，其余界面照常。

## 4. 逐屏规格

### 02 Shell — Content
- 站点轨 224：交通灯 y22；品牌 16,46（橙方块 18 + 「HugoKit」15/600）；**折叠控件 `‹` ghost 24×24 在 184,45（tooltip `Hide sidebar ⌘\`）**；搜索 12,84,200×28；分组 `PINNED` y120；站点行 y140 起 h32；底部 `＋ Add site ▾` 12,744,200×32（虚线描边）；y784 一行两个 ghost：`⚙ Settings`、`?  Reference`。
- **站点轨折叠态（轻量模式，写作/发布为主）**：`⌘\` 或点 `‹` 后站点轨整条收起（宽 0）；顶栏左侧留 84px 给交通灯，`›` ghost 24×24 紧接其后（x≈88，tooltip `Show sidebar ⌘\`），工作区标签整体左移 152（`Content` 88 / `Media` 162 / `Site` 224）；内容区左移 224：页面列仍 324 宽但起点变 0，编辑器/Site 子导航同步左移，编辑器拿回 168 宽。折叠是前端布局状态，默认展开；持久化到**全局** `settings.json` 的 `rail_collapsed`（布尔，默认 false），不写站点 `site.json`。折叠时站点轨内的一切（搜索、列表、Add site、Settings、Reference）仅在展开后可及，不另画图标栏。原型 02 只画展开态 + 折叠控件，16 页登记规则。
- 页面列表 224→548（宽 324，白底，右边框）：
  - 搜索 236,60,214×30；`＋ New` 458,60,78×30（soft 按钮）。
  - 筛选行 y98：`All sections ▾` 116×24、`All statuses ▾` 118×24（胶囊描边），右侧 `Date ↓` 11px muted。
  - 分组 Overline `NEWS · 12`（y130）；页面行自 y146 起 h56、左右 8。
  - 元信息：`Nov 26 · 1,240 words`（非当前年份显示 `2025 Dec 26 · …`）；草稿 pill 在标题后。
- 编辑器（548→1280）：
  - 标题 572,62（18/600）；路径 572,90（11 mono muted）。
  - 工具行 y118：Segmented `Write | Split | Preview`（186×28）；右侧：`Find`（default，tooltip 标 ⌘F）、`Inspector` toggle、`Save ⌘S` soft（粗体）。外部编辑器入口在 Inspector 的 Page actions 里（`Open in editor`），不占工具行——Inspector 打开时编辑列只有 424 宽，工具行仍是这四项，不换行、不折叠。
  - 编辑区 572,160 → 1262,742：白底、1px `--border`、圆角 10；等宽 13/1.6，内边距 14；front matter 用 muted，标题行 accent-ink 600？不——保留 markdown 原样，仅语法色：标题 `#C4431F`，front matter 键 `--muted`，正文 `--text`。
  - 页脚 y752：左 `1,860 words · 12 min read`，右 `content/posts/education-is-not-filling.md`（11 muted）。
- 选中页有未保存修改时标题后加 `•`；无选中时详情区空态：一个 `＋ New page` 按钮，不写字。
- 快捷键保留：⌘N 新建、⌘S 保存、⌘F 查找、⌥⌘I Inspector、⌘1/2/3 工作区。

### 03 Editor — Inspector
- Inspector 1008→1280（272），左 1px 边框，内边距 12。
- `PAGE` 分区：Title / Date / Draft（标签在左、Switch 在右的一行）/ Tags / Categories 五个字段（其余四个 label 上、input 下 30 高）；分区右上 `Save` mini ghost，**只在点它时调用 `save_front_matter` 落盘**（不做失焦自动保存）。
- `RESOURCES (2)`：文件名两行（12px mono）。
- 一行三个等宽 ghost：`Linked from 3` · `Outline` · `Versions`；点击任一个在按钮行**下方展开结果区**（`#inspector-extra`，高 ≤ 140，再点收起），不跳页、不弹 Sheet。`Linked from` 的计数来自 `backlinks_cmd`，页面打开时取一次。
- `PAGE ACTIONS`：紧凑列表 `Duplicate`、`Rename / Move…`、`Translate…`、`Save as Archetype…`、`Open in editor`、`Move to Trash…`（red）。

### 04 Editor — Split preview
- 编辑区左半 572→884，预览 884→1262；中间 1px 边框。
- 预览头高 26：只显示地址 `localhost:1313/posts/education-is-not-filling/` 11 mono muted；服务器未启动时整块显示一个 `▶ Start` 按钮（不写句子）。
- 预览体：真实站点渲染（原型里用站点页眉 `亿点点思考`、文章标题 22/600、日期、两段正文、一张图占位）。

### 05 Media
- 顶行 y60：标题 `Media` 18/600；右侧 `Search media` 200×30、`＋ Add files` soft、`New album` default。
- 筛选行 y100：`All albums ▾`、`Images`、`Video`、`Documents` 胶囊（选中共 accent-soft；大小写与 01 页、原型 05 一致）。`Search media` 只是前端本地过滤，不调后端。
- 网格起点 240,138；卡片 140×140，列距 14，行距 16；缩略图 140×96 圆角 8 底 `#EFEAE2`，图片经站点根受限 `asset://` scope 的 `convertFileSrc` 渲染真实缩略图，加载失败回退扩展名占位；名称 12/600 单行；元信息 11 muted `248 KB`。选中卡片 2px accent 描边。
- 详情面板 1004→1280（276）：预览 236×160 同样渲染真实图片；文件名 13/600；属性行（Album · Size · Modified，Dimensions 有数据时附在 Album 行）；`USED BY` 区分两类：页面引用显示标题并可点跳 Content，模板/配置引用显示相对路径（mono 11，不可跳）；动作 `Quick Look`、`Rename`、`Move to Trash…`（danger，底部）；快捷键提示不进界面；`＋ Add files` 接 `add_media_cmd`，拖拽移动接 `move_media`。
- **Media lightbox**：点缩略图或详情预览区打开应用内灯箱 Sheet（文件名 + `×`，大图居中，Esc 关闭）；`Quick Look` 调系统 `qlmanage -p`，失败时 toast 报错并自动回退灯箱。切换筛选若当前选中素材不在结果内，清空详情与 `USED BY`。

### 06 Site — Config
- 子导航列 224→444（220，白底）：分组 Overline + 行（见 IA §4）。默认选中 `Config`。
- 详情内边距 32：标题 `Config` 18/600 + 文件名胶囊 `hugo.yaml`；右上 Segmented `Structured | Raw`。
- 表单宽 640：分区 Overline `BASICS` / `BUILD` / `AUTHOR`；字段行 label 150 + 输入 430、h30；开关用 Switch。
- 底部吸底条（y 750 高 44，上边框）：左 `3 unsaved changes`（无改动时 `Up to date`，11 muted；脏字段计数是前端新增状态）；右 `Revert` ghost + `Save ⌘S` soft。diff 在 Raw 视图即见；Structured 下保存前弹 diff 预览 Sheet（沿用 Fix preview 样式；本 Sheet 不单独画页）。
- `config/` 目录站点：详情区只有一个 `Open in Finder` 按钮。

### 07 Site — Appearance
- 标题 `Appearance`。左卡（476→776，300 宽）：`THEME` Overline；两行主题（`PaperMod` 激活，前有实心点；`hugo-book` 未激活）；`＋ New theme` default 按钮（点开内联一行：名称输入 + `Create`，选项放弹出 Popover：include placeholder / set active）。
- 右卡（800→1264）：`TEMPLATES` Overline + 右 `Preview with ▾`（选项为真实内容页，调用 `template_preview_info(page_path)`；不再是静态标签）；模板树行 h26：名称 12 mono + 右来源胶囊 `Project` / `PaperMod`；选中行 accent-soft。
- 模板预览：点树行后**在右卡内把树替换成预览帧**（唯一形态，不开 Sheet），标题 `Preview — partials/head.html` + `Close`。

### 08 Site — Server
- 标题 `Server`。字段 `Port` 1313（100 宽）；`FLAGS` Overline：六个 Switch 行 `Include drafts`、`Include future content`、`Include expired content`、`Disable fast render`、`Preview on LAN`、`Open in browser when starting`（现有 `onchange` 只是 5 个 checkbox，需补这一个并全部经 `set_server_options`）。
- `MAINTENANCE`：`Clear cache`、`Clean public/`（danger 文案，点击弹确认 Sheet `Cancel` / `Clean public/`，服务运行时禁用并给 tooltip `Stop the server first`）、`LAN QR`（打开 QR Sheet，`server_qr_cmd`；仅 `Preview on LAN` 开启且服务运行时可用）。
- 本页不出现运行状态、不出现 Start/Stop/Restart。

### 09 Site — Publishing
- 标题 `Publishing`。三段式卡片，宽 772（476→1248）。
- **Source**（卡 h≈168）：标题行 `Source` 13/600 + 右侧 Switch（`Push on publish`，开关右侧小字标签只放一次）；开启时两列：`Repository`（等宽，宽 420，placeholder 为 origin）、`Branch`（等宽，130）、`Test` default 按钮、`Credentials…` ghost（打开 Sheet：Token / SSH key file / Passphrase + 逐条 `Store in Keychain` Switch）；状态行：`✓ Connected · SSH key`（green）或 `✕ Cannot reach github.com` + `Add credential` soft 按钮。仓库为空时字段填 origin 解析值。
- **Destinations**：标题行 + `＋ Add destination` soft。每行卡片 h56：左类型胶囊（`SFTP`/`FTP`/`GitHub Pages`/`Local folder`/`External build`）+ 名称 13/600 + 次行摘要 11 muted；右状态 `Published 2h ago` / `Paused`（amber）/ `Ready` + `⋯` 菜单（Edit / Pause|Resume / Set up Pages（**仅 GitHub Pages 目标出现**）/ Remove）。行内 **没有** Publish 按钮。
- **Build**：一行摘要：`Minify · GC · production ▾` 右侧 `Edit` ghost → 展开成 7 个 Switch + Environment 输入；默认折叠（折叠状态是前端会话内存状态，**不写 site.json**——`SiteSettings` 没有 ui 字段）。
- 外部构建目标：摘要 `Reminder only`；源推送关闭时该行次行显示 amber `Requires source push` + `Turn on` soft（直接切开关，不写说明句）。

### 10 Site — Check
- 标题 `Check` + 右 `Check` soft（首次未跑过时）/ `Check again` soft（跑过后）。
- 评分卡：左大号分数 44/700（≥80 green / ≥50 amber / 其余 red）；右侧 `Site health score` Overline 10 muted + 分级摘要 13/600（`error`+`warning` 计 `n issues to fix`，`note` 单独显示 `n notes`；全为 NOTE 时 `Ready to publish · n notes`）+ 元信息 11 muted `1.4 s · 65 pages · Hugo 0.146.2 · 14 builds`，末尾迷你趋势条（14 根 6px 竖条，tooltip `Recent build times`）；最右可留空。命令行不放这里。
- **明确删除**现有 `renderCheckView` 的 4 个 stat 卡片（HTML pages / assets / build time / Hugo 版本）——它们的信息已在这一行元信息里。
- Findings：按严重级别排序显示；每行：severity pill（`ERROR` red / `WARNING` amber / `NOTE` info）+ 标题 13/600 + detail 12 muted 单行 + 文件位置 11 mono faint；右侧 `Fix` soft（可修时）；`workflow-conflict` 类型另有第二动作 `Keep Actions…`（soft）。空列表：绿色 `0 issues` 一行，无说明句。

### 11 Site — History
- 标题 `History` + 右 `Keep 50 versions ▾`（25 / 50 / 100，写 `set_snapshot_settings`）与 `Open folder` ghost（`reveal_in_finder` 传 `<site>/.hugokit/snapshots/`）。
- 操作行卡 h≥56：左时间 11 muted（`Today 12:08`，宽 92）；主体：标题 13/600（`Edited 教育不是充填，而是点亮`、`Published to production`、`Batch edit · 6 pages`）+ 次行 11 muted（`1 file · content/posts/…md`）；右 `Restore` default + `⋯`（Undo file 是执行行内的内联按钮）。首行展开：内嵌 diff 块（mono 12，`+` 行 green-soft / `-` 行 red-soft，最多 6 行）。**不提供 `Show full diff`**：后端 `Operation` 只有 before/after 文件路径，不返回 diff 文本。

### 12 Publish — Review（Sheet 640）
- 标题 `Publish`；右小字范围 `3 destinations`（11 muted）。
- 行 1 `Check`：`✓ Ready` green，右 `2 warnings` ghost（点击跳 Site › Check；Check 页没有 severity 过滤器，直接落到 findings 列表并由前端滚动到首条 WARNING）；存在 error 时改 `✕ 2 errors` red + 右 `Open Check`（原型画就绪态即可），底部主按钮禁用。
- 行 2 `Source`：`3 files · commit locally, push → main`（推送关时 `3 files · local commit only`；Actions 目的地接管时 `pushed by GitHub Actions`）；下方至多 3 个文件行 mono 12（`M`/`A`/`D` 徽标）+ `+2 more` ghost。工作区干净：`Nothing to commit` 一行。
- 行 3 `Destinations`：每目的地一行：类型胶囊 + 名称 + 右计数/说明：`7 files` / `up to date` / `Actions builds` / `Reminder only`；有目的地级错误用 red 一行 `✕ reason`。Paused 目的地**列出并带 `Paused` 徽标**：`All destinations (N)` 的 N 不含 paused，后端 `selected_targets` 也不按 paused 过滤（行内单发仍可执行）。
- 底部：左 `⌘↩` 淡提示（可省）；右 `Cancel` ghost + `Publish` primary。`Show changes before publishing` 关闭时跳过本 Sheet 直接进入执行态。

### 13 Publish — Result（Sheet 640）
- 标题 `Published`（✓ 圆标在标题左）或 `Publish failed`（✕ 红标）。
- 步骤时间线（左侧 16px 状态字形列 + 文本 13，行距 26）：
  `Committed 3 files`（后端只返回 `commit_message`，**不报 commit hash**）；`Pushed → main`（或 `Local commit only` / `Push via GitHub Actions`）；每个目的地一行：`SFTP · production — uploaded 3, deleted 1 · live ✓`；`GitHub Pages · blog — workflow completed · live ✓`（不报 run 号）；`External build · vercel — CI builds after push`。
- 有失败时：失败步骤 ✕ + 原因 12 muted（可执行下一步）+ 底部 `Try again (n)` primary；成功时底部 `Done` primary。`Aborted` 情况：`Source push failed` 行 + `Nothing was published` 12 muted。
- 失败变体见原型 13 右侧。

### 14 Add site（Sheet 560）
- 标题 `Add site`；Segmented `Existing folder | New site | From Git`。
- 字段 `Save directory`：输入（等宽）+ `Choose…` default；站点名取目录名（placeholder 给示例，不写说明句）。
- **New site 不清空现有选项**：目录字段下方两列紧凑排列 `Config format ▾`（TOML / YAML / JSON）与 `Starter ▾`（Blank / Starter），`Starter` 选中时展开 5 个 starter 选项 Switch（沿用现状，接 `create_site` 的 `config_format` / `starter_options`），再加 `Initialise Git` Switch。
- **From Git**：`Repository URL` + 父目录（现有 `Into folder`，`import_git_site(parent, name)` 语义是父目录，UI 字段名标 `Save directory` 时按父目录解释并建子目录）。
- 菜单 `＋ Add site ▾` 的第四项 `Watch folder…` 继承现状 `watch_folder` 面板（不在 14 页原型内）。
- `CONFIGURATION CHECK` 区（目录输入 500ms 后自动出现，不阻断）：
  - 就绪态：每项一行 ✓（green）+ 标签；行：Hugo config `hugo.yaml`、baseURL、Theme、Hugo `0.146.2`、Git `2.39.5`、Test build `1.4 s`。
  - 问题态：✕/! 行 + 建议 12 muted + 建议配置用等宽代码块（`baseURL = "https://example.com/"`、`theme = "PaperMod"`）右带 `Copy` mini；最多显示 4 条，其余 `+3 more`。
- 底部：`Cancel` ghost + `Add site` primary（有 error 不阻止点，但主按钮文案改 `Add anyway`）。

### 15 Settings（Sheet 820×560）
- 左导航 180：`General`、`Notifications`、`GitHub`、`Environment`、`Updates`；选中 accent-soft。
- General：`Appearance` 四选一（`Flat` / `Warm gradient` / `Quartet` / `Liquid glass`，保留现有 `set_appearance` 能力）、`Show changes before publishing` Switch（开）、`Restore running servers on launch` Switch（开）、`Menu bar icon` Switch（开）。
- Notifications：**四个** Switch（对齐 `NotificationSettings`）：`Publish succeeded`、`Publish failed`、`Server started`、`Server stopped unexpectedly` + 系统通知权限一行（`Allow notifications` default，拒绝时显示 `Open System Settings`）。
- GitHub：`Signed in as @scratchzjnu` + `Sign out` ghost；未登录：`Sign in with GitHub` primary（下方 `Client ID` 输入，必需——`github_start_auth` 靠它）+ `Use a token` ghost（Token 输入 + 约束行 `Token scopes: repo, workflow`）；令牌不显示明文；SSH 身份命中时状态行 `SSH key detected · @login`。
- Environment：检测行：`Hugo 0.146.2 /opt/homebrew/bin/hugo`、`Git 2.39.5`、`Dart Sass`（只显示是否就绪与路径，后端没有版本查询命令，不写版本号）；Hugo/Git 行右 `Re-detect` ghost，Hugo/Git 缺失时行变 red + `Install Hugo` / `Copy install command`。
- Updates：`Version 1.0.0` + `Check for updates` default。

### 16 Navigation map
- 非界面页：给开发对照的导航树与「入口收敛」清单，与 IA.md §2 一致（**不受 §5 文案守卫约束**）。

## 5. 文案表（实现直接抄）

| 场景 | 文案 |
| --- | --- |
| 顶栏工作区 | `Content` `Media` `Site` |
| 服务控件 | `Start`；`Restart`（tooltip）；`Stop`（tooltip） |
| 检查芯片 | `Ready`；`1 issue`；`2 errors` |
| Publish 菜单 | `All destinations (3)`；`Manage destinations…` |
| 状态栏 | `No repository`；`⋯ changes`；`Log` |
| 空状态 | `＋ New page`；`＋ Add site`；`Run check` |
| 站轨底 | `＋ Add site`；`Settings`；`Reference` |
| 列表筛选 | `All sections`；`All statuses`；`Date ↓` |
| 列分组 | `NEWS · 12`；`POSTS · 28` |
| 编辑器 | `Write` `Split` `Preview`；`Find`（tooltip `⌘F`）；`Inspector`；`Save ⌘S` |
| Inspector | `PAGE`；`RESOURCES`；`PAGE ACTIONS`；`Duplicate`；`Rename / Move…`；`Translate…`；`Save as Archetype…`；`Open in editor`；`Move to Trash…` |
| Media | `Media`；`Search media`；`Add files`；`New album`；`All albums`；`USED BY`；`Quick Look`；`Rename`；`Modified` |
| 子导航 | `Config` `Appearance` `Server` `Check` `Publishing` `History` |
| Config | `Structured` `Raw`；`3 unsaved changes`；`Up to date`；`Revert`；`Save ⌘S` |
| Appearance | `New theme`；`Preview with`；`Project`；`Modern` 等主题名 |
| Server | `Port`；`Running on N (M in use)`；`Use N`；`Port N in use · running on M`；`Use N as default`；`Stop server`；`Clear cache`；`Clean public/`；`Cancel`；`Stop the server first`（tooltip） |
| Publishing | `Source`；`Push on publish`；`Repository`；`Branch`；`Test`；`Credentials…`；`Connected · SSH key`；`Add destination`；`Published 2h ago`；`Paused`；`Ready`；`Reminder only`；`Requires source push`；`Turn on`；`Build`；`Edit` |
| Check | `Check`；`Check again`；`Site health score`；`n issues to fix · n notes`；`Ready to publish · n notes`；`Recent build times`（tooltip）；`1.4 s · 65 pages · Hugo 0.146.2`；`Fix`；`0 issues` |
| History | `Keep 50 versions`；`Restore` |
| Publish 面板 | `Publish`；`3 destinations`；`Check`；`Source`；`Destinations`；`Nothing to commit`；`up to date`；`Actions builds`；`Publish`；`Cancel`；`Published`；`Publish failed`；`Try again (1)`；`Done`；`Source push failed`；`Nothing was published` |
| Add site | `Add site`；`Existing folder`；`New site`；`From Git`；`Save directory`；`Choose…`；`Starter`；`Initialise Git`；`Repository URL`；`Configuration check`；`Add site` / `Add anyway` |
| Settings | `General` `Notifications` `GitHub` `Environment` `Updates`；`Re-run detection`→`Re-detect`；`Check for updates` |
| 失败下一步（允许的第三种文字） | `Cannot reach github.com`；`Stop the server first`；`Fix the build error above`；`xcode-select --install`；`Check the password, or switch to an SSH key.`；`Use the address where the site is served.` |

禁用：任何解释「这个功能怎么工作」的句子、任何以句号结尾的界面描述、任何重复顶栏状态的页面文字。

守卫作用域（避免误扫）：只约束 `ui/src/main.ts` / `ui/index.html` 里的界面字符串；**不约束**后端 `Finding.detail` 等数据文本（如 `They fall back to the build date`、`breaks sub-path sites`）与原型 16 这类非界面说明页。

## 6. 实现注记（issue 35 / 36 回写，2026-12-31）

- **§05 Media**：`＋ Add files` 走 `add_media_cmd`，因未引入原生文件选择器，以路径输入（绝对路径一行一个）代替文件对话框，落盘目录默认 `static/media`；详情面板除 `Quick Look` / `Rename` 外多一个 `Move…` ghost（接 `move_media`，默认当前目录）；`USED BY` 由只读命令 `media_usage` 提供（页面名可点回 Content）。
- **§03 Inspector**：`Versions` 仍以 Sheet 呈现（「不在本轮」保留现有内容）；`Linked from` / `Outline` 在 `#inspector-extra` 内联展开。
- **§11 History**：文件明细行内联 `Undo file`；首行内嵌 diff 取 `FileChange.diff` 前 6 行。
- **§14 Add site**：不画 `Choose…` 按钮（无原生目录选择器）；`Existing folder` 段只保留目录 + 检查；`Watch folder…` 与 `From Git` 各自独立。
- **§06 Config**：`Structured` 保存前弹 `Review changes` diff Sheet 再落盘；`Raw` 直接保存；吸底条脏计数来自前端 `configEdits`。
- **issue 36 回写（首次公开测试审计，2026-12-31）**：§05 Media 缩略图与详情预览通过站点根受限的 `asset://` 渲染真实图片（ADR-0009），加载失败回退扩展名块；点缩略图/详情预览打开应用内灯箱，`Quick Look` 失败时 toast 并回退灯箱；详情补 Modified，`USED BY` 区分可跳页面的 `page` 与只显示路径的 `template`/`config`；切换筛选清理失效的详情选中项。§08 Server 端口冲突改为顶栏下非阻断提示条（`Use N as default` / `Stop server` / `×`）并在 PORT 行显示 `Running on N (M in use)` 与 `Use N`；`Clean public/` 增加确认 Sheet。§10 Check 分级摘要（`N issues to fix · N notes`，全 NOTE 时为 `Ready to publish · N notes`），评分区标 `Site health score`，趋势条 tooltip 为构建耗时，首次未跑过时按钮为 `Check`；§02 Content 跨年日期带年份。

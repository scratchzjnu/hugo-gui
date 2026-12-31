# HugoKit RS 公开测试报告（tester-01）

> 所有结论均来自实际点击界面与截图，未读取源码/日志/设计文档。

## 探索日志（按时间追加）

### 1. 初始界面（tester-01.jpg）
- 窗口标题 "HugoKit RS"。三栏布局：最左为站点侧栏（搜索框 "Search sites"、站点列表仅一个 "site"、底部 "+ Add site ▾"、"⚙ Settings"、"? Reference"）；中间为分区导航；右侧为主内容区。
- 顶部标签：Content / Media / Site（当前在 Site）。右上角：▶ Start、Check、Publish ▾。底部状态栏：左侧 "⎇ master"，右侧 "Log"。
- Site 分区导航：SITE: Config / Appearance / Server；PUBLISH: Check / Publishing；DATA: History。
- Config 页：标题 "Config"，文件标签 "hugo.yaml"，右上切换 "Structured | Raw"。字段分组：ADDITIONAL FIELDS（description="一个记录的站点"、menu="(…)"、pagination="(…)"）；BASICS（baseURL=https://www.ilester.net、languageCode=zh-CN、theme=my-theme、title=亿点点思考）；MARKUP（markup="(…)"）；PARAMS（params="(…)"）。底部 "Up to date"、"Revert"(置灰)、"Save ⌘S"。
- 异常观察：用 `drive.py text` 读取界面文本时，读取结果中夹带一段完整的 JavaScript 源码（window error/rejection 监听器，创建 id="fatal" 的红色错误层）。初始截图中并没有可见的红色错误层。说明界面 DOM/可访问性文本里混入了脚本内容（疑似脚本未正确执行或注入方式异常），需进一步观察。

### 2. Content 标签（tester-02.jpg ~ tester-03.jpg）
- 左列表：搜索框 "Search pages"、"+ New"、筛选 "All sections ▾ / All statuses ▾"、排序 "Date ↓"、分组标题 "NEWS · 31"。列表项显示标题、日期（如 "Nov 01"）、字数（如 "9 words"）。列表未显示年份，跨年条目（2026-11 与 2025-12 混排）只能靠位置推断年份。
- 右侧编辑器：标题下方显示文件路径 `content/news/26.06-teaching-reform-project-pbl-course.md`；"Write / Split / Preview" 切换，"Find"、"Inspector"、"Save ⌘S"。
- Write 视图为纯文本编辑：front matter 为 `+++` TOML（title/date/draft/description/tags/categories）+ Markdown 正文。底部状态栏 "7 words · 1 min read" + 路径 —— 中文文章只统计出 "7 words"，字数统计对中文明显不准（例：该篇正文上百汉字显示 7 words）。
- Preview 视图：不直接渲染，而是一个整块空白区域中央显示橙色 "▶ Start" 按钮，提示需要先启动本地服务；在未启动服务时无法预览。
- 观察：front matter 里 `date = "2026-06-01T00:00:00+08:00"` 与列表显示的 "Jun 01" 一致。

### 3. Media 标签（tester-04.jpg ~ tester-07.jpg）
- 顶部：搜索 "Search media"、"+ Add files"、"New album"；筛选 "All albums ▾"、Images / Video / Documents 三个胶囊按钮。
- 初次进入时 "Video" 胶囊为高亮选中态，但网格为空；右侧详情却显示 logo.png（属 Images）—— 筛选态与详情面板内容不一致（tester-04.jpg）。
- 点 "Images" 后显示 3 个素材：feature.jpg (42 KB)、logo.png (277 KB)、wechat_offiicial_1.png (49 KB)。**三个素材卡片全部只显示 "JPG"/"PNG" 文字占位块，没有任何图片缩略图**；右侧详情框同样是 "PNG"/"JPG" 文字占位块（tester-05.jpg、tester-06.jpg）。作为媒体库无法看到图片内容，是明显缺失。
- 选中 feature.jpg 后右侧详情：`static/images · JPG`、42 KB、USED BY "—"（未显示被哪些文章引用）。按钮：Quick Look / Rename / Move… / Move to Trash…。
- **点击 "Quick Look" 后界面无任何变化**（无弹层、无预览、无提示），右栏依旧只有 "JPG" 占位块（tester-07.jpg）。
- 注：文件名 "wechat_offiicial_1.png" 有拼写错误（offiicial），疑似真实文件名，非界面问题。

### 4. Site > Appearance（tester-08.jpg、tester-09.jpg）
- 左卡片 THEME：my-theme（Active），"+ New theme"。
- 右卡片 TEMPLATES：列出主题模板 404.html、_default/baseof.html、list.html、rss.xml、single.html、terms.html、index.html、partials/*.html 等，每行右侧都有 "my-theme" 徽标（重复冗余）；右上角有 "Preview with…" 下拉选择器（选项为站点全部页面，一长串，无分组/搜索）。
- 点击 "index.html" 行：模板列表整体被替换为 "Preview — index.html  Close" 预览区，中间仍是橙色 "▶ Start" 按钮（需启动本地服务才能预览）。**模板只能预览，不能在其中编辑**；"Close" 返回列表。
- 问题：TEMPLATES 列表很长且 "Preview with…" 下拉里塞入 60+ 篇文章标题，没有搜索/分组；对只读预览而言交互略显笨重。

### 5. Site > Server（tester-10.jpg）
- Port：1313（数字输入框，带上下步进）。
- FLAGS 开关：Include drafts（开）、Include future content（关）、Include expired content（关）、Disable fast render（关）、Preview on LAN（关）、Open in browser when starting（关）。
- MAINTENANCE 区："Clear cache"、"Clean public/"（红字危险操作样式）、"LAN QR"（置灰，可能依赖 Preview on LAN）。三者并排，危险操作 "Clean public/" 与普通按钮紧挨，未见二次确认提示区（未实际点击以免删除真实站点 public/ 目录）。
- 观察：预览相关设置（Include drafts 等）只在 Server 页，但 Preview 区提示只有 "Start" 按钮；未见说明是否需要先保存。

### 6. Site > Check（tester-11.jpg、tester-12.jpg）
- 初次进入 Check 页几乎是空页：只有一条 "—" 和右上角 "Check again" 按钮，没有任何说明/上次检查结果/状态（tester-11.jpg）。
- 点击 "Check again" 后出现结果（tester-12.jpg）：大号绿色数字 "94"（无标题、无单位，推测为评分）、"3 issues to fix"、"0.5 s · 120 pages · Hugo 0.160.1 · 9 builds"、一串无坐标轴无标签的橙色柱状小图。
- 3 条结果均为 "NOTE" 级别：
  1) "baseURL has no slash at the end" — 说明 "baseURL is https://www.ilester.net; Hugo expects a trailing slash." 来源标注 **hugo.toml**。**但 Config 页的文件标签写的是 hugo.yaml**，两处配置文件来源不一致（tester-12.jpg vs tester-01.jpg）。
  2) "Pages lack a draft field" — 5 page(s)，无法点击查看是哪 5 篇。
  3) "Changes are not committed" — 28 changed file(s)（git 未提交），同样无法点击查看明细。
- 问题：三条都标 NOTE 却汇总为 "3 issues to fix"；卡片不可点击跳转到对应页面/文件；"94" 无解释；柱状图无含义说明。检查后顶部右上原 "Check" 按钮变为绿色 "✓ Ready" 状态徽标。

### 7. Site > Publishing（无截图：截图命令连续 4 次报错，仅能靠界面文本读取）
- 进入该页后 `drive.py shot` 连续 4 次失败（IndexError: win_id 解析窗口列表失败），但 `drive.py text` 仍能读到页面文本，说明应用进程仍在。此现象本身记录为观察项（可能是窗口枚举偶发问题，也可能与页面有关，待后续截图恢复后确认）。
- 从文本读到的内容：分组 "Source"：Push on publish、Repository、Branch、Test、Credentials…；分组 "Destinations"：＋ Add destination；已有一个外部构建目标 "Vercel-deploy"（EXTERNAL / BUILD 徽标），地址显示为 "Https://www.ilester.net"，状态 "Ready"，操作 "⋯"、"Build"、"Minify · GC"、"Edit"。
- 待截图恢复后补充核对布局与细节。

### 8. Site > History（截图失败期间，仅文本）
- 顶部："Open folder"、"Keep 50 ▾"。列表按日期分组（"Today 11:29"）：条目 "Save page · 1 file · content/news/26.11-project-ai-teaching-competency.md"，附统一 diff 视图（`--- a/... +++ b/...`，显示新增的 "## 项目概况 -黄小烘等同学申报的…" 一行）。条目操作："Undo file"、"Restore⋯"。
- 观察：文本中同一时刻（Today 11:29）出现两条几乎相同的 Save 记录，第二条没有任何 diff 内容，疑似重复记录或空记录。
- 限制：截图工具在该页开始持续失败，无法核对视觉布局。

### 9. 顶部 ▶ Start 与端口冲突（截图失败期间，仅文本）
- 点击右上角 "▶ Start" 后，应用弹出提示（文本读到）：**"Port 1313 is in use — Another program is already listening on port 1313. Hug…"**（后半句被截断，未能读全；该提示在随后一次点击时被点到而消失）。
- 随后顶栏出现运行状态条：`● http://localhost:1314/ ↗ ↻ ■ ✓` —— 应用自动改用 1314 端口并把地址显示出来，这一点是好的容错；但：1) Server 设置页 Port 显示 1313，实际跑在 1314，界面未在 Server 页体现实际端口；2) 提示文字被截断/可能是一次性 toast，无法完整阅读（我未能看到完整文案）。
- 再次说明：点击 Start 后截图工具仍持续报错（累计 12+ 次，跨 4 个页面），仅 `text` 可用。此为测试工具侧故障，记录现象，不推断原因。

### 10. 顶部 Publish ▾ 菜单（截图失败期间，仅点击回声文本）
- 按 Esc 关掉端口冲突弹层后，点击右上 "Publish ▾" 展开菜单，内容为："All destinations (1)" → "Vercel-deploy  External · build reminder · Https://www.ilester.net" → "Manage destinations…"。
- 按约束未点击任何发布目的地；菜单本身只是目的地列表 + 管理入口，未看到发布前摘要/确认信息（无法确认点击后是否有确认步骤，未验证）。

### 11. 左下 Settings（点击回声文本）
- 点击左下 "⚙ Settings" 打开一个覆盖层，内含标签页：General / Notifications / GitHub / Environment / Updates。由于此时截图工具已失效且 text 输出被截断，未能看到各标签页的具体内容；点击其覆盖区域后弹层关闭。只能确认存在这 5 个设置分组。

### 12. Content 筛选下拉（点击回声文本）
- Content 页 "All sections ▾" 的下拉选项为：(root)、categories、news、posts、tags、training —— 说明站点并非只有 news 一个分区，而列表标题显示 "NEWS · 31"、筛选项却显示 "All sections"（见 Bug 清单）。

### 13. 交互统计与限制说明
- 本次共约 30 次界面交互（点击/按键）。截图自第 13 张（点击 Publishing 之后）起 `drive.py shot` 持续报 `IndexError`（win_id 解析失败，累计尝试 15+ 次、跨多个页面、含按 Esc 关闭弹层后），`text` 和 `click` 始终可用；`text` 输出在 Content 页会被前 31 条列表占满而被截断，无法读到页面尾部内容（编辑区/弹层/设置内容）。
- 本次未对站点做任何保存、提交、推送、删除操作；仅在本地启动了应用自带的预览服务（实际监听 1314 端口），未能确认如何停止（顶栏状态条有 ↗ ↻ ■ ✓ 四个图标，因无截图未盲点）。

---

## 一、功能完备情况（以 Hugo 用户视角）

### 能完成/已具备的
- **站点管理骨架**：多站点侧栏（搜索站点、+ Add site）、站点级导航（Config / Appearance / Server / Check / Publishing / History）。
- **内容管理**：文章列表（搜索、按 section/status 筛选、按日期排序、分组计数）、新建（+ New）、Markdown 正文 + TOML front matter 编辑、Write / Split / Preview 三视图、Find、Inspector、Save ⌘S、底部路径与字数/阅读时间。
- **配置管理**：hugo.yaml 的 Structured 表单视图（description、menu、pagination、baseURL、languageCode、theme、title、markup、params，复杂项以 "(…)" 折叠）与 Raw 原始视图切换；Revert；Save。
- **主题/外观**：当前主题 my-theme 及模板清单（404、baseof、list、single、rss、terms、index、partials 等），模板可预览（需本地服务运行）。
- **本地预览**：▶ Start 一键启动 Hugo（识别到 0.160.1），顶栏显示可点击的 http://localhost:1314/，带外部打开/重载/停止/日志类图标；服务器标志（drafts/future/expired/fast render/LAN/自动开浏览器）可配置。
- **发布前检查**：跑真实 Hugo 构建（0.5 s / 120 pages）并给出提示（baseURL 末尾缺斜杠、5 页缺 draft 字段、28 个文件未提交 git）。
- **发布目的地管理**：Publishing 页可配置 Source（Push on publish / Repository / Branch / Test / Credentials…）与 Destinations（已有 Vercel-deploy 外部构建目标，可 Build、Minify·GC、Edit）；顶栏 Publish ▾ 可直接选择目的地。
- **媒体库**：素材列表、按类型筛选、搜索、+ Add files、New album、详情（路径/类型/大小/USED BY）、Rename / Move… / Quick Look / Move to Trash…。
- **历史与回滚**：按时间记录 Save 操作，带 diff 与 Undo file / Restore⋯。

### 看起来缺失或半成品
1. **媒体库没有缩略图/图片预览**：所有图片只显示 "JPG/PNG" 文字占位块，右侧详情与网格一致；Quick Look 点击无反应。Hugo 用户日常要选封面图、检查图片内容，这一块基本不可用。
2. **USED BY 永远显示 "—"**：至少对 3 张图片均未显示被哪些文章引用（在 31+ 篇文章、120 页的站点里不太可能全都没用到；至少无法验证其准确性）。
3. **Check 结果不可操作**：只列 3 条 NOTE，不能点进去看是哪 5 篇缺 draft、哪些文件未提交，也不能一键修复 baseURL 末尾斜杠；"94" 分数无标题无单位，柱状图无图例。
4. **模板只能看不能改**（Appearance 页）：对想微调主题模板的用户不够；不过这可能是有意为之（主题管理而非代码编辑）。
5. **配置复杂字段（menu / pagination / markup / params）在 Structured 视图里只是 "(…)" 折叠项**，未展开验证是否能编辑子项；对菜单、params 这类 Hugo 高频配置，若是只读则实用性大打折扣（本次未展开确认）。
6. **文章属性没有表单化的元数据编辑入口**（如日期、tags、draft 的专用控件/Inspector 未验证），只能直接改 front matter 文本；对非技术写作者不友好。
7. **新建内容、新建相册、添加目的地、New theme 等创建流程均未验证**（未点击，避免改动真实站点），无法评价完整度。
8. **没有看到站点级搜索（跨文章全文搜索）**，只有按标题的 "Search pages"（未验证是否搜正文）。

## 二、不合理的操作设置与交互问题

1. **端口冲突提示遮挡整个界面且不随回退消失**（无截图）
   - 路径：Site > Server（Port=1313）→ 顶栏 ▶ Start。
   - 现象：弹出 "Port 1313 is in use — Another program is already listening on port 1313. Hug…" 提示层；与此同时应用其实已经自动改用 1314 端口启动成功（顶栏显示 ● http://localhost:1314/）。但该提示层一直停留在界面上，我随后点 (703,143) 和 (1230,21) 两次都被它拦截（点击回声均为该 DIV），只有按 Esc 才关闭。对用户而言：服务已经跑起来了，却被一个"失败"提示挡住无法操作，且不确定是点按钮还是点别处才能关。
   - 另外 Server 页仍显示 Port 1313，与实际 1314 不一致，用户不知道怎么改回。

2. **Preview 视图未启动服务时是空白 + 一个 Start 按钮**，没有文字说明"需要先启动本地服务"；而且 Stop 之后是否仍显示 Start 未验证。对首次使用者略显突兀。

3. **Media 默认筛选状态与详情不一致**：刚进入 Media 时 "Video" 胶囊高亮、网格为空，右侧详情却显示 logo.png（明显是图片）。用户会困惑：到底是筛了视频还是没筛。

4. **Check 页面初始为空白**：进入 Check 只看到一条 "—" 和 "Check again"，没有任何"尚未检查/上次检查时间/检查项说明"。用户必须猜要手动点一下。而且检查完成后顶部按钮变成 "✓ Ready" 徽标，把"检查"入口替换掉了，再次检查只能依赖页面里的 "Check again"。

5. **Server 页 MAINTENANCE 区危险操作与普通按钮并排**："Clear cache"、"Clean public/"（红字）、"LAN QR" 同一行紧挨；"Clean public/" 会删除构建产物，没有独立分区和二次确认提示（未实际点击，仅从文案与样式判断风险高）。

6. **Appearance 页 "Preview with…" 下拉塞入全站 60+ 篇文章标题**，无分组/搜索；模板列表每一行都重复 "my-theme" 徽标，信息冗余。

7. **Content 列表日期不带年份**（"Nov 01"、"Dec 12"、"Oct 20"），站点跨 2026/2025 两年，列表里 2026-01-01 之后直接接 2025-12-12，只能靠排序位置推断年份。

8. **Publish ▾ 菜单直接列出目的地**，菜单里看不到"将构建并推送到哪里、是否有未保存/未提交改动"的摘要；点击目的地后的确认步骤未验证。

9. **CJK 字数统计按英文单词切分**：整篇中文文章显示 "7 words · 1 min read"，对中文站点几乎无参考价值。

## 三、Bug 清单

| # | 现象 | 严重程度 | 复现步骤 | 截图 |
|---|------|---------|---------|------|
| 1 | Media 中点 "Quick Look" 无任何反应（无弹层、无预览、无提示） | 中 | Media → Images → 选中 feature.jpg → 点 Quick Look | tester-06.jpg（点前）、tester-07.jpg（点后） |
| 2 | Media 网格与详情均不显示图片缩略图，只有 "JPG/PNG" 文字占位块 | 中 | Media → Images → 观察 3 个素材与右侧详情 | tester-04.jpg、tester-05.jpg、tester-06.jpg |
| 3 | 端口 1313 被占用时，提示层挡住界面不消失；服务已自动改用 1314 正常运行；Server 页仍显示 1313 | 高（阻断操作） | Site > Server（Port 1313 被其他程序占用）→ 点右上 ▶ Start → 观察弹层 → 尝试点击其他按钮 | 截图工具此时失效，无截图（文案：Port 1313 is in use — Another program is already listening on port 1313） |
| 4 | Check 提示来源为 "hugo.toml"，但 Config 页标签写的是 "hugo.yaml" | 低-中（误导） | Site > Config 看文件标签 → Site > Check → Check again → 看第 1 条 NOTE 的来源标注 | tester-01.jpg vs tester-12.jpg |
| 5 | 进入 Media 默认高亮 "Video" 筛选、网格为空，但右侧详情显示图片 logo.png | 低 | 点顶部 Media 标签直接观察 | tester-04.jpg |
| 6 | Check 页进入时空白仅 "—"；结果卡片不可点击查看明细；"94" 无说明；柱状图无标注 | 低 | Site > Check（不点任何东西）→ 再点 Check again | tester-11.jpg、tester-12.jpg |
| 7 | Content 筛选显示 "All sections"，但列表标题 "NEWS · 31"；Check 报告全站 120 pages、筛选下拉含 (root)/categories/posts/tags/training 等分区 | 低-中（筛选语义可疑，未确认原因） | Content 标签 → 观察筛选按钮与分组标题 → 点开 All sections 下拉 | tester-02.jpg、tester-12.jpg |
| 8 | 中文文章字数统计为 "7 words"，明显按空格切词 | 低 | Content → 任选一篇中文文章 → 看底部状态栏与列表项 | tester-02.jpg |
| 9 | History 中同一时刻（Today 11:29）出现两条相同的 "Save page · 1 file" 记录，第二条无 diff | 低 | Site > History（服务运行中查看） | 无截图（截图失效期间） |
| 10 | 用文本方式读取界面时，每页都混入一段 JavaScript 源码（window error/unhandledrejection → id="fatal" 的红色错误层） | 低（技术/可访问性层面） | 任意页面执行界面文本读取 | — |
| 11 | （测试工具侧，非应用缺陷）点击 Publishing 之后 `drive.py shot` 持续报 IndexError，无法再截图 | — | Site > Publishing 后执行 shot | — |

## 四、整体使用体验与改进建议

**整体印象**：这是一款方向正确、结构清晰的 Hugo 桌面管理工具——把"内容编辑 / 媒体 / 站点配置 / 本地预览 / 发布前检查 / 发布目的地 / 历史回滚"整合进一个三栏界面，信息架构对 Hugo 用户是友好的（hugo.yaml Structured 表单、"▶ Start" 一键起 Hugo、Check 里直接跑真实构建并给出 Hugo 版本与页面数，都是加分项）。

**主要短板**：
1. **媒体库不可用**：没有缩略图、Quick Look 无效、USED BY 恒为 "—"，这三点让它现在只是个文件列表。建议优先实现图片缩略图与快速预览，并真正计算静态资源在内容中的引用。
2. **服务启动/端口冲突处理**：自动换端口是好的，但提示层应随时间/操作自动转为非阻断通知，并在 Server 页明确显示"实际使用端口 1314（1313 被占用）"，同时提供一键切换到其他端口的入口。
3. **Check 的可操作性**：结果应可点击跳转到对应页面/文件（如那 5 篇缺 draft 的文章、28 个未提交文件），对可自动修复项（baseURL 末尾斜杠）提供修复按钮；"94" 应标注含义（如"站点健康分"），柱状图应标注 9 次构建的耗时/大小含义；明确区分 NOTE 与必须修复的 issue；统一配置文件名（hugo.toml vs hugo.yaml）。
4. **中文本地化**：字数统计需支持 CJK 字符计数；界面文案全部为英文而站点内容是中文，可考虑界面语言选项。
5. **列表与筛选的一致性**：Content 页 "All sections" 标签要与实际列表范围一致；日期显示年份；筛选下拉里不要混入 categories/tags 这类 taxonomy；列表项可加 section 徽标。
6. **危险操作隔离**："Clean public/ / Move to Trash… / Undo / Restore" 等应统一二次确认并单独分区，避免与"Clear cache"等安全操作并排。
7. **预览体验**：Preview 空白时给出说明文字；若 Split 视图能自动提示"需要 Start"会更好。
8. **Appearance 页**："Preview with…" 改为可搜索的选择器；模板行去掉重复的 my-theme 徽标；如果允许编辑模板会更完整。
9. **可访问性/测试友好**：页面文本中混入内联脚本源码，建议把该脚本外置或加 aria-hidden，以免影响读屏工具与自动化读取。

**未能验证的部分（如实说明）**：新建页面/新建相册/添加发布目的地/New theme 的完整流程（未点，避免改动真实站点）；Publish 的最终确认步骤（按约束未点目的地）；Structured 视图中 menu/pagination/markup/params 展开后的编辑能力；Raw 视图的实际表现；Split 视图；Inspector；Find；Settings 五个标签页的具体内容；Search pages 是否检索正文；History 的 Undo/Restore 是否可用；端口冲突弹层被关闭后的完整文案。这些在后续有截图能力的测试中应优先补测。

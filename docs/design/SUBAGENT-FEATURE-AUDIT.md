# 界面设计独立评审：功能清单 → 归类 → 原型核对

日期：2026-12-31 · 基准：当前 `main`（7dd12ac 及之前）。证据以代码为准：`ui/src/main.ts`（下称 UI）、`src-tauri/src/app/commands.rs`（下称 CMD）、`src-tauri/src/app/mod.rs:33-147`（113 个注册命令）、`src-tauri/src/app/state.rs`、`{content,publish,check,config,hugo,domain}/` 的 `pub fn`；设计侧 `docs/design/IA.md`、`UI-SPEC.md`、16 页 drawio、`docs/adr/0005–0008`、issue 35。行号均为实际文件行号。

## 一、功能清单与归类（以代码为准）

先按「用户任务」自行归类（A–K），不采用 IA.md 的 J1–J9。每条：能力 → 证据 → 归类。

### A. 进入与整理站点
| 能力 | 证据 | 类 |
| --- | --- | --- |
| 列出站点并给出 valid/warning、pages/drafts/active_targets、watched_folders | `list_sites` CMD:82-104，UI:246-250 | A |
| 选站点、记住上次页面（`last_page`）、载入补全/目标/源码状态 | `selectSite` UI:254-269；`update_site_record` CMD:154-166 | A |
| 添加已有站点（最终保存目录） | `add_site` CMD:106-111，UI:1252 | A |
| 新建站点（Blank/Starter、配置格式、git init、starter 五个开关、名称取目录名） | `create_site` CMD:127-138；`create_site_with_options` domain/site.rs:200；UI:887-901,1255-1268 | A |
| 从 Git URL 克隆导入 | `import_git_site` CMD:140-145，`import_from_git` domain/site.rs:284；UI:1254 | A |
| 监视文件夹 / 重扫 | `watch_folder`/`rescan_folders` CMD:113-125；`on_app_open` CMD:1373-1394 | A |
| 站点搜索、置顶、分组、emoji、归档、从列表移除（不删文件） | UI:542-560,1005-1015,1398-1415 | A |
| 目录选定即刻后台配置检测（config/baseURL/theme/Hugo/Git/origin/冒烟构建 + 建议配置值） | `diagnose_site_dir` CMD:1139-1221；UI:496-514,1188-1192 | A |
| Reveal in Finder / 复制站点路径 / 浏览器打开 URL | CMD:1320-1332；UI:1180-1181 | A |

### B. 写作与组织内容
| 能力 | 证据 | 类 |
| --- | --- | --- |
| 扫描页面（title/section/date/draft/tags/categories/publishDate/expiryDate/weight/section landing/leaf bundle/bundle_resources/字数/字符/阅读时间/url） | `scan_pages` content/pages.rs:189，`Page` pages.rs:14-32；CMD:267-271 | B |
| 列表筛选 all/published/drafts/scheduled/expired/changed/section、搜索、排序 date/title/custom | `filteredPages` UI:332-352；UI:598-614 | B |
| 读写页面、保存（写前快照）、脏标记与 ⌘S | `read_page`/`save_page` CMD:280-302；UI:297-315,1730-1735 | B |
| front matter 字段编辑（字节忠实、保留 lastmod） | `set_fields` frontmatter.rs:193；`save_front_matter` CMD:304-319；UI:1141-1151 | B |
| 新建页面（title/section/archetype） | `create_page_cmd` CMD:321-325；UI:316-324 | B |
| Write / Split / Preview（Split、Preview 显示选中页自己） | UI:648-688，`previewUrlFor` UI:99-100 | B |
| 查找/替换、编辑器快捷键（⌘B/I/K、⌃⌘H、⇧⌘L、⌘F/⌥⌘F） | UI:1385-1390,1417-1492 | B |
| 编辑器内补全（`[[` 页面链接 / `{{` 短代码 + 参数） | `site_completions_cmd` CMD:387-405；UI:1467-1526 | B |
| 页面动作：复制、重命名/移动（追加 aliases + 反链）、翻译、存为 archetype、删除到废纸篓 | CMD:327-365,1521-1543；content/pages.rs:575,612,663；UI:1372-1384 | B |
| 批量编辑（draft、加/删 tags）、自定义顺序（写 weight） | `batch_edit_cmd`/`custom_order_cmd` CMD:367-377；pages.rs:447,464 | B |
| 大纲、反链、页面版本 | `outline_cmd`/`backlinks_cmd`/`page_versions` CMD:379-411,431-435 | B |
| 拖文件入编辑器/媒体（Finder 拖放，按落点插入引用）、外部编辑器打开 | UI:1543-1588；CMD:1312-1318 | B |
| 站点内全文搜索（含摘录与行号） | `search_pages_cmd` CMD:273-278；pages.rs:219 | B |
| taxonomy 值/变体/全局改名 | `taxonomy_values_cmd`/`taxonomy_variants_cmd`/`rename_taxonomy_cmd` CMD:413-429；pages.rs:498,521,540 | B |

### C. 媒体
`list_media` CMD:453-457 与 `scan_media` media.rs:33；新建相册 `new_album_cmd` CMD:1539-1543（pages.rs:677）；`add_media_cmd` CMD:459-463；拖入导入 `import_media_cmd` CMD:467-472（media.rs:216，HEIC→JPEG 见 media.rs:77）；Quick Look CMD:1573-1585；重命名并同步引用 `rename_media_cmd`/media.rs:127；移入废纸篓并报引用页 `trash_media` CMD:480-487；移动 `move_media` CMD:489-498；键盘导航 UI:1713-1726；引用检测 media.rs:161。归 C。

### D. 配置与外观
`get_config`/`preview_config`/`save_config_cmd` CMD:502-521 与 config/edit.rs:103,131,207,321,333（sections、行级 diff、expected_raw 冲突保护）；`config/` 目录站点只读引导 UI:740；主题列表/新建空白主题/设为激活 CMD:553-563,theme.rs:28,56；模板合并树与来源 `template_tree_cmd` CMD:565-569,theme.rs:113；模板预览信息（回退首页、依赖运行中 server）CMD:571-586,theme.rs:133,150。归 D。

### E. 本地服务与预览
`server_state`/`start`/`stop`/`restart` CMD:170-205；`set_server_options` CMD:212-222（运行中改端口/标志自动重启）；`ServerOptions`/`server_args` hugo/command.rs:73（--buildDrafts/-F/-E/--disableFastRender/--bind/--openBrowser）；端口冲突与端口冲突弹窗 UI:277-289,969-977,1312-1326；外部 Hugo server 观察 `external_hugo_server_for` hugo/server.rs:104；LAN 预览 QR `server_qr_cmd` CMD:1549-1570；日志 All/Errors/清空/导出 CMD:245-263,UI:831-842；`clear_hugo_cache`/`clean_public` CMD:1334-1347；意外退出通知 `poll_server_notifications` CMD:226-234。归 E。

### F. 检查与修复
`run_check_cmd` CMD:590-610（60 秒缓存）；`run_check` health.rs:392，`compute_score` health.rs:63，14 次构建趋势 health.rs:809-872；`CheckReport` health.rs:30-45；`fix_preview_cmd`/`fix_apply_cmd` CMD:612-622，`plan_fix` fixes.rs:239（baseurl/config-syntax/yaml-quotes/libsass/workflow-conflict/submodule/raw-html/remove-missing-asset/taxonomy:/site-isserver/config-wrong-table）；`copy_diagnostics_cmd` CMD:624-627。归 F。

### G. 发布（两轴 + 统一管线）
源码轴：`source_push_status`/`save_source_push`/`diagnose_source_push` CMD:716-765；目的地四型 `add_target`/`update_target`/`remove_target` CMD:636-657；目标连接测试 CMD:791-823；GitHub Pages 免发布设置 `github_prepare_target` CMD:662-670；构建标志 `set_build_options` CMD:236-241（7 个 flag + environment，UI:776-778）；统一管线 `plan_publish_cmd` CMD:963-1016 → `run_publish_cmd`/`run_publish_inner` CMD:1018-1097（Check → 本地提交 → 可选源码推送 → 逐目标）；`cancel_publish_cmd` CMD:1110-1114；`check_live_cmd` CMD:1223-1226；凭据 `credential_status`/`save_target_credentials` CMD:767-789。归 G。

### H. 历史与回滚
`list_history`/`undo_file`/`restore_operation`/`set_snapshot_settings` CMD:525-549；`restore_version` CMD:437-449；`SnapshotStore::write_file/write_batch/undo_file/restore/prune` snapshot.rs:118,205,329,354,376；`SnapshotSettings{enabled,keep_per_file:50}` snapshot.rs:31-40。归 H。

### I. 应用级：环境与账号
Hugo 探测/安装/确保 Sass CMD:60-78；Git 探测 CMD:672-675；GitHub 设备码登录/PAT 登录/登出/账号状态/SSH 身份识别 CMD:1228-1293；设置读写 `get_settings`/`update_settings` CMD:1297-1310 与 state.rs:32-56。归 I。

### J. 应用级：系统能力与辅助
通知开关与系统设置跳转 CMD:1405-1419,platform.rs:158-182（菜单栏 extra 的 Open in Browser / Restart / Stop）；更新检查与下载 CMD:1495-1506；崩溃报告 `on_app_open`/`clear_crash_report_cmd` CMD:1373-1403；URL scheme 跨进程控制 `handle_url_scheme`/`run_pending_url_actions` CMD:1432-1491,urlscheme.rs:1-45；Hugo Reference 195 条 `reference_search` CMD:1349-1352；`ui_heartbeat` CMD:1510-1517。归 J。

### K. 全局快捷键层（独立一类，设计文档没有为它建类）
UI:1713-1754 定义 ⌘1/2/3、⌘N、⌘O、⇧⌘N、⌘R、⌘.、⌘P、⌥⌘P、⇧⌘Y、⌥⌘I、⌥⌘0、⌘,、⌘S、⌘F 等；UI:1473-1491 另有编辑器内快捷键；UI:1713-1726 有媒体网格快捷键。这些是**与按钮并列的第二套发起入口**，见第三节。归 K。

**与 IA.md 归类的差异（先自己归，再对照）**：IA 把「服务器参数」放进 J4「配置与外观」、把「预览」放 J5，同时把「源码管理」和「目的地」一起塞进 J7。我的归类按对象分：服务器参数与启停同属 E（一个对象的设置与控制）、源码轴与产物轴在 G 里保持两轴以便核对 ADR-0005。IA 缺 K 这一类——这正是重复入口审计漏项的根源。IA 的 J9 把「Hugo/Git/Sass 检测与安装」「GitHub 账号」「通知、更新、Reference、诊断/崩溃恢复」合并为一类，跨了 I/J 两个不同生命周期（每机一次 vs 每会话一次），导致 Settings 页把「环境检测」和「应用偏好」混在一个 Sheet 里（见 15 页评审）。IA J2 声称覆盖「拖入」，但拖入同时是 C 的入口（UI:1543-1551），一处动作两个归属。

## 二、与 Hugo 内容管理惯例的对照

| 惯例 | 判定 | 代码依据 |
| --- | --- | --- |
| front matter 编辑、字节忠实改写 | 已覆盖但**不符合惯例的一半**：Inspector 只暴露 title/date/draft/tags/categories 5 个字段（UI:690-715,1141-1151），而扫描层已读 description/publishDate/expiryDate/weight（pages.rs:152-172），编辑层却不写。Hugo 站长常要改 slug/url/aliases/weight/lastmod。 | CMD:304-319 的 `FmValue` 支持 String/Bool/Number/List/Date（frontmatter.rs:16-23），后端能力闲置 |
| archetype | 已覆盖：`create_page_cmd` 带 `archetype` 参数、`save_as_archetype`；但**新建页 UI 用 `prompt()` 只问 title/section，从不传 archetype**（UI:316-324），「存为 archetype」之后用户无处选用。 | CMD:321-325；UI:1383 |
| section 树 / `_index.*` / leaf bundle | 已覆盖：section 分组筛选、`is_section_landing`/`is_leaf_bundle`/`bundle_resources`、目录 URL 规则。 | pages.rs:95-188；UI:596,606,621,700-702 |
| taxonomy / term 值与大小写变体 | 后端已覆盖（`taxonomy_variants`/`rename_taxonomy`/`existing_taxonomy_values`、finding `taxonomy:` fix），**前端无任何入口**：`taxonomy_values_cmd`/`taxonomy_variants_cmd`/`rename_taxonomy_cmd` 三个命令未在 UI 中调用（对比 CMD 注册表 mod.rs:69-71 与 UI 全文）。 | CMD:413-429；fixes.rs:323；health.rs:715 |
| slug / url | 只读覆盖：`page_url_path` 尊重 front matter `slug` 与显式 `url`（pages.rs:95-125），但没有任何编辑控件可改 slug/url/aliases（aliases 仅在重命名时自动追加）。 | CMD:344-365；UI:1372-1380 |
| draft / publishDate / expiryDate | 部分不符合惯例：列表能按 publishDate 算出 Scheduled、expiryDate 算 Expired（UI:332-342），Inspector 却不能编辑这两个字段，也没有「定时发布」这一动作，只能手写 front matter。 | UI:690-698；CMD:304-319 |
| bundle 资源 | 已覆盖：leaf bundle 资源列在 Inspector，拖入图片落到页旁（media.rs:116）。 | UI:700-702；media.rs:116,216 |
| 多语言 | 已覆盖（复制成 `<lang>` 文件）：`translate_page_cmd` / `translate_page`（pages.rs:612），Inspector 的 `Translate…`。**是否需要现在做**：已做，无需新增；但原型 16 页与 IA §6 把它列为「原型不含的细节」，属于交接后会被漏做的既有功能。 | UI:711,1382 |
| theme 组件 / 模板树 | 已覆盖：合并 `layouts/` 树带来源标签、Preview with 真实页、partials/shortcodes/baseof 回退首页。 | CMD:565-586；theme.rs:113,133,150 |
| `hugo server` LiveReload / -D / -F / -E | 已覆盖：-D/-F/-E/--disableFastRender/--bind（UI:727-731 → command.rs:73），Split/Preview 用 iframe 加载真实 server（UI:672,685-688），运行中改标志自动重启 CMD:212-222。 | 同上 |
| baseURL 与相对链接 | 已覆盖：诊断 baseURL 缺失/localhost（CMD:1160-1167）、Check 的 `baseurl` fix、模板 `/css/...` 无 `relURL` 的 finding（health.rs:490-500）、逐目标以 Public URL 作 baseURL 构建（CMD:848-860）。 | 同上 |
| 短代码 / 模板片段补全 | 已覆盖：站点短代码与参数扫描（CMD:387-405,pages.rs:309-381），编辑器弹层补全（UI:1467-1526）。 | 同上 |

**缺失且需要现在做**（都属于「后端已有、界面无处发起」，会在交接后直接丢功能）：① taxonomy 管理/改名 3 个命令；② Inspector 补齐 description/slug/url/weight/publishDate/expiryDate；③ `create_page_cmd` 的 archetype 参数接上「存为 archetype」；④ `search_pages_cmd`（全文+摘录+行号，UI 只有前端标题/路径过滤）；⑤ `add_media_cmd`、`move_media`、`set_snapshot_settings`（保留份数）、`copy_diagnostics_cmd`、`site_overview`、`rescan_folders`、`log_stats`、`credential_status`、`plan_changes_cmd`、`publish_all_cmd`、`publish_target_cmd`、`check_live_cmd`、`notification_permission_status`、`handle_url_scheme`、`mark_running_sites` 共 19 个注册但前端未调用的命令（脚本比对 mod.rs:33-147 与 UI `call("...")` 全量）。其中 `set_snapshot_settings` 与原型 11 页的 `Keep 50 ▾` 直接冲突：UI-SPEC:143 要求 25/50/100 可选，后端有命令但没有任何前端调用，属于**原型画了但实现没有承载**。

**合理不做**：不引入账号/后端/遥测（spec.md）；不实现 Hugo module 管理、内容编辑器里渲染 shortcode 预览（超出本机文件管理边界）；不做 term 页面的可视化建页（Hugo 由模板自动生成）。

## 三、重复入口与冗余文案审计

### 3.1 重复入口（逐处 file:line + 唯一归属是否处理干净）

1. **启停/重启服务**：`renderToolbar` UI:574-575（Start/Stop）、侧栏圆点 `data-site-toggle` UI:550 + 绑定 1108-1115、`restart-server` UI:733 + 绑定 1121、快捷键 ⌘R/⌘. UI:1739-1740、菜单栏 extra `restart:{id}`/`stop:{id}` platform.rs:176-177、URL scheme `Start/Stop/Restart/StopAll` urlscheme.rs:9-13 + CMD:1432-1455。IA §2.1:33 只收了前 3 处；**快捷键、菜单栏、URL scheme 三处漏了**。IA:33 说「顶栏唯一启停」与 ADR-0008「一个功能只有一个家」在这些入口下不成立。建议：明确区分「用户发起的 GUI 入口」与「系统级自动化入口」，在 IA 里把菜单/URL scheme 登记为受控的第二类入口，或把「唯一归属」措辞改成「GUI 内唯一」；否则 issue 35 第 1 步删 `data-site-toggle` 后，菜单栏与 URL scheme 仍会写 `S.server` 之外的状态，开发容易按字面把 platform.rs 一起改坏。
2. **检查**：顶栏 `#open-check` UI:580 + 绑定 1210、Site›Check 的 `#run-check` UI:811,816 + 绑定 1209、快捷键 ⌥⌘P UI:1742、发布管线内自动 `run_check` CMD:970,1028、URL scheme `Check` CMD:1448-1453、检查芯片（新增）。IA:34 只列 3 处，漏快捷键与 URL scheme。UI-SPEC:148 的「`2 warnings` ghost 跳 Site › Check 的 Warnings 过滤」**原型 12 页没有过滤控件，Check 页（10 页）也没有 severity 过滤器**——`renderCheckView` UI:823-828 只是按后端顺序平铺 findings，无过滤状态。这是原型/规格画了后端不支持的交互。
3. **发布执行**：`#publish-btn` UI:583+1213、每个目的地 `data-publish-target` UI:1608+1193、`#publish-all` UI:1039+1299、`#publish-retry` UI:1040,1083+1301、快捷键 ⌘P UI:1741、空目标时 `#add-target` UI:1038。IA:36 宣称「顶栏 Publish ▾ 唯一执行入口」并删目的地行 Publish，但 `Try Again (n)` 仍是结果 Sheet 内的**第二个执行入口**（UI-SPEC:157、原型 13 页右半也画了 `Try again (1)`）。它是失败后的下一步，不算重复，但 IA 未把它列入例外，开发按「删所有目的地行 Publish 按钮」的字面理解可能连 `Try Again` 一起删。
4. **模板预览**：顶栏 `#open-template-preview` UI:581+1211、Site›Theme 模板树 UI:788-789+1205、快捷键 ⇧⌘T 只在文案中出现（UI:788 的标题里）而 `onKey` 无对应分支（UI:1713-1754）。IA:35 收了前两处，漏了「文案声称存在但代码没有」的快捷键——属于**虚假承诺**而非重复入口，需单独处理。
5. **添加站点**：`#add-site`/`#new-site` UI:558-559、⌘O/⇧⌘N UI:1737-1738、Add Site 面板里三段（Watch folder / Import from Git）UI:878-885。IA:41 合并为一个 `＋ Add site ▾` 菜单后，**Watch folder 整个能力无处安放**（原型 14 的三段只有 Existing folder / New site / From Git；UI-SPEC:161 同）；`watch_folder` 命令 UI:1253 会被漏做。
6. **日志**：`#toggle-log` UI:579+1123、⇧⌘Y UI:1743、`renderLogDrawerHtml` 的 All/Errors/Clear/Export UI:831-840。IA:39 只说收进状态栏，未处理 ⇧⌘Y 与抽屉内的 4 个动作归属；issue 35 第 1 步要求「删除 Log 旧按钮及其绑定」但保留状态栏 Log，未说 ⇧⌘Y 是否保留。
7. **媒体动作**：卡片三按钮 UI:633-635 + 绑定 1333-1335、方向键/Space/Return/⌘⌫ UI:1715-1725、原型 05 详情面板 Quick Look/Rename/Move to Trash。IA:43 说「动作在右侧详情面板 + 快捷键」——**快捷键本身是第二个发起入口，与「一个功能一个家」原则冲突**；同时 `move_media`（CMD:489-498）与「拖拽移动」在 UI 中无绑定，原型 05 详情面板也没有 Move 动作。
8. **保存**：`#save-page` UI:666+1136、⌘S UI:1730-1735、`#save-config` UI:747+1178 也走 ⌘S、`#save-fm` UI:698+1141、Inspector 的 `Save` UI:698/UI-SPEC:97、「⌘↩ 触发 Sheet 主按钮」UI-SPEC:75 与 ADR-0008 但 `onKey` 无 ⌘↩ 实现。UI-SPEC:97 说 Inspector `Save` mini ghost「失焦即改但显式保存仍保留」——**后端 `save_front_matter` 是显式调用才写**（CMD:304-319），没有 blur 自动保存；这句规格与代码矛盾，且会诱导开发写自动保存。
9. **发布计划/执行命令冗余（后端也重复）**：`run_publish_cmd` CMD:1094-1097、`publish_all_cmd` CMD:1129-1134、`publish_target_cmd` CMD:1099-1108 三个命令都调 `run_publish_inner`；`plan_publish_cmd` 与 `plan_changes_cmd` 都能出变更计划。前端只用 `run_publish_cmd`。IA/ADR 未声明这些是兼容入口，属于长期可清理项（P2）。

### 3.2 冗余 / 错误文案（上一轮 24 条之外的漏网，及原型/UI-SPEC 新引入）

判据按 IA:48：只允许控件标签、防错约束、失败后的下一步。

| 位置 | 原文 | 建议 |
| --- | --- | --- |
| UI:770（Publishing 源管理） | `Each publish commits source locally first; with the switch on it is pushed to this remote. Credentials try the site SSH key, then the site token, then whatever the system already has.` | IA:57 已判删除；**issue 35 第 4 步说「删除全部机理解释句」、第 7 步 grep 清单里却没有这一条**，会漏。补进 `3l` 守卫。 |
| UI:769（诊断结果） | `Tried: … · repo · branch … — configure a token or SSH key above for this site if the system credential is not enough` | IA:58 已判；同上未进 grep 清单。 |
| UI:791（History） | `Snapshots live in Application Support, never in your repository.` | IA:59 已判且与 ADR-0007 矛盾（快照现于 `<site>/.hugokit/snapshots/`，state.rs:126-131）；issue 35 第 7 步已列，OK。 |
| UI:222（GitHub 未登录说明） | `Not signed in. GitHub only issues device codes to registered OAuth Apps: create one at github.com/settings/applications (enable Device Flow) and paste its Client ID below.` | **漏网**：整句解释 OAuth 机制。UI-SPEC:172 只给 `Sign in with GitHub` / `Use a token`，原型 15 页未画 GitHub 分类内容。建议改为失败下一步：`Need an OAuth App Client ID` + 输入 placeholder。 |
| UI:238（PAT 说明） | `Create a token at github.com/settings/tokens with repo and workflow (classic), or Contents + Workflows + Pages read and write (fine-grained). It is checked with GitHub before being stored in the Keychain.` | **漏网**：解释 + 与 ADR-0006 无关的「Keychain」承诺（这是**全局** GitHub 登录 token，ADR-0006 §5 明确维持现状，故 Keychain 不算错；但整句是教程句）。改 `Token scopes: repo, workflow`。 |
| UI:225（SSH 身份提示） | `No token yet, but the SSH key … is registered to GitHub account … publishing pushes over SSH without any token. Workflow status and setting Pages up still need a sign-in below.` | **漏网**：两句机理解释。改状态行 `SSH key detected · @login`。 |
| UI:855（通知设置） | `Banners are posted through macOS Notification Center. If none appear, allow notifications for Script Editor / HugoKit RS in System Settings.` | **漏网**：与 CMD:1413-1418 `notification_permission_status` 的 hint 重复，且属解释句。UI-SPEC:171 已改为 `Allow notifications` / `Open System Settings`，OK，但 issue 35 第 7 步未列。 |
| UI:866（更新） | `Current version …. Checks the release feed only — no identifiers are sent.` | **漏网**：解释遥测原理。改 `Version 1.0.0`（UI-SPEC:174 已是这么写）。 |
| UI:861（Git 说明） | `… — used for source versioning and publishing` | **漏网**：解释用途。删除后半句。 |
| UI:947（外部构建目的地） | `No build and no upload: HugoKit only reminds you that your external CI (e.g. Vercel) builds after the source push. Requires "Push source files to Git remote" under Source management.` | IA:62 已判；issue 35 第 7 步已列，OK。 |
| UI:937（本地目录） | `Built into an isolated folder first, then synced incrementally (only files this app synced before are touched).` | IA:61 已判；第 7 步已列，OK。 |
| UI:987（批量编辑） | `A full diff preview is written to Site › History before anything changes.` | **漏网**：解释机理解释 + **与代码矛盾**——`batch_edit_cmd` CMD:367-371 直接调 `pages::batch_edit`（pages.rs:464）经 `SnapshotStore::write_batch` 写快照（snapshot.rs:205），不产生「diff 预览」也不写 Site›History 的 diff 面板；快照本身确实存在。改 `6 pages will be changed` 之类的后果提示。 |
| UI:1019（崩溃报告） | `The last run crashed. This report stays on this Mac and was not uploaded anywhere.` | **漏网**：解释隐私原理，但属于「防止出错的约束/后果」，可保留首句、删第二句。 |
| UI:1039（发布面板空态） | `No publish destinations yet.` + `Add Destination…` | 属于第二种发起入口（3.1 第 3 点），且文案不在 UI-SPEC:202 文案表。建议并入 `Manage destinations…`。 |
| UI:1043（planning） | `Running the pre-publish check for …` | 说明句；UI-SPEC:151 只写 `⌘↩` 淡提示，原型 12/13 没有 running 态页。建议 `Checking…` 单词。 |
| UI:1044（running） | `Committing source, pushing if enabled, then publishing to …` | **说明句 + 解释发布顺序**，且 UI-SPEC/原型都没有 running 页。改 `Publishing…`。 |
| UI:1054（plan） | `The site check found blocking errors:` | 说明句；UI-SPEC:148 写 `✕ 2 errors` + `Open Check`。 |
| UI:1063（plan 目标行） | `Everything is up to date.` | IA:65 已判；原型 12 用 `up to date`，OK。 |
| UI:1091（模板预览） | `Server is stopped — start it to preview.` | 属失败下一步，可留。 |
| UI:998（QR） | `The server is listening on localhost only. Enable "Preview on this network (--bind 0.0.0.0)" in Server options, then start the server to get a LAN URL.` | **漏网**：解释 + 教程，且暴露 CLI flag。改 `Enable Preview on LAN`（可点开关）。 |
| 原型 01 / UI-SPEC:34 | `Sync destinations when the source is ready.`（Body 示例句） | **原型新引入的说明句**：01 页把它当 13/400 正文样例，违反 IA:79「文字即标签」判据；设计系统里的示例文案会被实现抄进界面。改为真实界面里会出现的 Body 文本（如页面标题或状态）。 |
| 原型 16 / UI-SPEC:177 | `Left: global. Middle: per-site workspaces. Right: sheets. Bottom: duplicates removed.`、`Navigation map — one home per job` | 非界面说明页，按 IA:48 判据可豁免，但 UI-SPEC:207 说「禁用任何以句号结尾的界面描述」未限定非界面页，需澄清以免文案守卫误扫。 |
| 原型 14 / UI-SPEC:163 | `Use the address where the site is served.` | 建议句（属于失败下一步，允许），但 UI-SPEC:205 的「失败下一步」清单未收它；补进文案表，否则守卫会对它报警。 |
| 原型 13 | `Check the password, or switch to an SSH key.` | 失败下一步，允许；同样未进 UI-SPEC:205 清单。 |
| 原型 10 | `They fall back to the build date`、`breaks sub-path sites`、`use pagination.pagerSize` | 都是 finding 的 detail（后端 `Finding.detail` health.rs:30-35 原样输出），属数据而非界面说明句；UI-SPEC:140 把它们当 12 muted detail 是正确的，但需在设计文档里明确「后端 finding 文本不受文案守卫约束」，否则 issue 35 第 7 步的「全仓 grep 清理」会误删数据。 |
| UI:740 | `Settings live in the config/ folder. Open it in Finder to edit them.` | **漏网**：解释句，`config/` 目录站点分支；UI-SPEC:118 只留 `Open in Finder` 按钮，OK，但第 7 步未列。 |
| UI:498/siteDiagHtml:502 | `Configuration check ${d.ok ? "· ready" : "· needs attention"}` | `· ready` / `· needs attention` 是重复状态（诊断区已有 ✓/✕ 行）；原型 14 用 `2 issues` 计数替代，更符合「状态就近」。 |

## 四、逐页评审（01–16）

统一说明：所有 02–11、15 页的骨架（轨 224 / 顶栏 48 / 状态栏 26 / 子导航 220）与 IA §4 导航模型一致；原型 02 的顶栏顺序是 `服务控件 → 检查芯片 → Publish`，与 UI-SPEC:91/IA:91 一致。页面命名即页序，IA §5 与原型 16 页名一一对应，无缺页。尺寸方面：UI-SPEC:82 说页面列 224→548（324 宽），UI-SPEC:87 说编辑器 548→1280；UI-SPEC:96 说 Inspector 1008→1280（272），与 03 页渲染图一致；UI-SPEC:89 自己指出「Inspector 打开时编辑列只有 424 宽，工具行仍是这四项，不换行、不折叠」——**原型 03 的工具行实际是 6 项（Write/Split/Preview + Find + Inspector + Save）挤在 424 宽内**，`Find` 在 UI-SPEC:89 被列为工具行项、UI-SPEC:93 又列为快捷键，不算矛盾但视觉上 03 页确实没有换行；实现时这行的可用宽度与 UI-SPEC:41 的按钮最小宽度（regular 高 30、水平内边距 10）会冲突，属 P1。

**01 Design system**：承担令牌/字阶/组件/行样式。与导航模型无关。与 UI-SPEC §1–2 一致（色板 12 色、圆角、字阶）。矛盾：UI-SPEC:26 圆角写「窗口/Sheet 14、卡片 10、输入/按钮/分段项 7、列表选中行 8、状态点/胶囊 999」，原型 01 底部写 `Radius 14 sheet · 10 card · 7 input/button · 8 row · 999 pill`，一致。问题：Body 样例 `Sync destinations when the source is ready.`（3.2 节）；缺 `--border-strong`、`--faint`、`--accent-ink`、各 soft 色的色板格（UI-SPEC:14,16-24 定义但 01 页只画 12 色），issue 35 第 1 步要求补齐这些令牌，设计系统页却没画，视觉真值不完整。无虚假承诺。

**02 Shell — Content**：承担 Content 主屏。与 IA:33-44 收敛一致（圆点仅状态、顶栏三工作区、轨底一个 Add site）。矛盾：UI-SPEC:82 写搜索 `236,60,214×30`，`＋ New` `458,60,78×30`，两者相加 214+78=292 且起点 236→终点 530，在 324 宽列（224→548）内内边距不等（左 12、右 18），与 UI-SPEC:27「面板内边距 24（栅格）/16（紧凑列）」不一致。漏做：页面列表的 `Sort: Date/Title/Custom order` 选择器（UI:609-613）在 02 页被压成 `Date ↓` 一个文本，UI-SPEC:84 只说 `Date ↓` 11px muted 未说明是下拉，issue 35 第 2 步说「`Date ↓` 排序（含 Title / Custom order）」——原型没画下拉形态，实现容易做成一个不可点的标签，导致 `custom_order_cmd` 及 ↑/↓ 移动按钮（UI:622,1343-1359）丢失。另 `S.checked` 批量编辑入口（UI:614,1361）在 02 页完全没画，只在 16 页的「Batch edit · from Pages」一行提及，属**实现里有但原型没有承载**。虚假承诺：状态栏 `⎇ main · 3 changes`（原型只写 `main · 3 changes`）与 `✓ Ready` 芯片在 boot 时 `S.check` 为 null（UI:41），issue 35 第 1 步说未跑过显示 `Check`，与原型不符但已在交接单处理。

**03 Editor — Inspector**：承担 Inspector。一致。矛盾：UI-SPEC:97 要求 5 字段「label 上、input 下 30 高」，原型 03 的 `Draft` 是开关行放在 Date 右侧（见渲染图），与 UI-SPEC:97「五个字段（label 上、input 下 30 高）」不符；UI-SPEC:99 又要求「一行三个等宽 ghost：Linked from 3 / Outline / Versions」，原型一致。漏做：Inspector 未承载 description/slug/url/weight/publishDate/expiryDate（第二节）、`#show-backlinks` 的 `inspector-extra` 展开区（UI:706,1152-1159）在原型里没有位置（03 页 Inspector 已被 PAGE/RESOURCES/三按钮/PAGE ACTIONS 填满），实现若照原型删掉 `#inspector-extra`，`backlinks_cmd`/`outline_cmd` 的结果无处显示——**这是最实质的漏做**：三按钮点了没反应。虚假承诺：`Linked from 3` 的计数需要 `backlinks_cmd` 预先调用才能显示，原型/规格没说何时取数。

**04 Editor — Split preview**：承担 Split。一致（UI-SPEC:103 编辑区左半 572→884、预览 884→1262；渲染图里编辑区约 790→1216、预览 1230→1736，比例一致）。矛盾：UI-SPEC:104「服务器未启动时整块显示一个 `▶ Start` 按钮（不写句子）」与 UI:676-687 现状（一句 `Start the server to see the themed preview.`）不同，属预期改动，OK。功能缺口：`previewIframeHtml` 依赖 `isRunning` 且 `pagePreviewUrl` 用 `p.url`（ui/src/preview.ts、UI:100），原型 04 的预览头地址是 `localhost:1313/posts/education-is-not-filling/`，与 `page_url_path` 的 `/posts/education-is-not-filling/` 一致，OK。无虚假承诺。

**05 Media**：承担 Media 工作区。一致（UI-SPEC:110 卡片 140×140、详情面板 1004→1280=276；渲染图一致）。矛盾：UI-SPEC:109 筛选胶囊写 `Images`、`Audio & video`、`Documents`，原型/渲染图画的是 `images`、`Video`、`Documents`，01 页又写 `Images`/`Video`；三处命名与大小写不一致，UI-SPEC §5 文案表（:194）也只收了 `All albums`，没给筛选项。漏做：`＋ Add files` 在原型里是按钮，但前端**没有对应的添加命令调用**——`add_media_cmd` 未使用，唯一添加途径是拖放（UI:1573-1588）与 `new_album_cmd`（UI:1331）；原型画了 `＋ Add files` 但没有前端实现路径（需要文件选择器 + `add_media_cmd`），属**原型画了但当前实现不支持**。同样 `USED BY` 需要 `pages_using_media`（media.rs:161，经 `trash_media`/`rename_media` 才返回），选中即显示引用页需要额外调用；`Move to Trash…` 之外 `move_media` 的「拖拽移动」也没有承载。虚假承诺：`Search media` 输入框在前端无对应状态（`S.media` 无搜索字段、无 `search_media` 命令），需明确它只是本地前端过滤。

**06 Site — Config**：承担配置编辑。一致。矛盾：UI-SPEC:116 要求「表单宽 640：字段行 label 150 + 输入 430」，渲染图里 label 约 675→755（80px）、输入 881→1538（657px，按 1780 宽画布缩放），与规格的比例不一致；Structured/Raw 分段在 UI-SPEC:115 说右上，原型一致。漏做：`preview_config` 的 diff（UI:746,384-389）在原型 06 没有画（UI-SPEC:117 说「diff 在 Raw 视图即见；Structured 下保存前弹 diff 预览 Sheet」），原型既无 Raw 视图页也无 diff Sheet 页（16 页清单里没有 diff Sheet），**原型缺一屏**；`config/` 目录站点的 `Open in Finder`（UI-SPEC:118）也没画。虚假承诺：`3 unsaved changes` 计数需要前端维护脏字段集合，现有 `previewConfig` 是 change 事件即时调后端（UI:1172-1176），不维护计数，属新增前端状态而非后端能力，规格未说明。

**07 Site — Appearance**：承担主题+模板。一致（UI-SPEC:121 左卡 476→776=300、右卡 800→1264；渲染图一致）。矛盾：UI-SPEC:122 说 `Preview with ▾`（选项为真实内容页），原型只画了按钮文字没有下拉内容；`template_preview_info` CMD:571-586 支持 `page_path`，但 UI:1702-1706 的 `showTemplatePreview` **永远传 `S.selected?.path`，不提供选择页的 UI**——原型画了 `Preview with ▾` 但后端能力到前端没有承载，且 issue 35 第 4 步只说「右 `TEMPLATES` 卡（`Preview with ▾` …）」未要求实现选择器。另 UI-SPEC:123 说「点树行后在下方（或替换右侧）显示预览」，原型 07 是在右卡内嵌预览帧；而现有实现是 `openModal("template")` 打开一个 1000×80vh 的模态（UI:1086-1093），**两种形态互斥但规格用了「或」**，开发无法从原型判断该做哪一个。漏做：`classify_preview_link` theme.rs:150（预览内链接策略）在前端无调用。

**08 Site — Server**：承担服务参数与维护。一致（IA:34「Server 页只留参数与维护」、UI-SPEC:128「本页不出现运行状态、不出现 Start/Stop/Restart」）。矛盾：UI-SPEC:126 列出**六个** Switch 行：`Include drafts`/`Include future content`/`Include expired content`/`Disable fast render`/`Preview on LAN`/`Open in browser when starting`；UI:727-731 只有五个 checkbox，`open_browser` 出现在 `ServerOptions` 默认值（UI:721）与 `server_args`（hugo/command.rs:73）里但前端无控件——原型画了第六个开关，需接 `set_server_options`。另 UI-SPEC:127 说 `Clean public/`「服务运行时禁用并给 tooltip `Stop the server first`」，现状是运行时点按 toast 提示（UI:1171），行为不同但规格明确，OK。QR 入口（UI:725,1391）按 IA:21 归 J5「顶栏服务控件 + 状态栏 Log + Site›Server」，但原型 08 没有 `LAN Preview QR` 按钮，16 页把 QR 列为 Sheet 却没说从哪打开——**QR 的发起入口在原型里消失**（`server_qr_cmd` 会被漏做）。

**09 Site — Publishing**：承担两轴管理。一致。矛盾：UI-SPEC:133 的 `⋯` 菜单含 `Set up Pages`，但只在 GitHub Pages 目的地才有 `github_prepare_target`（CMD:662-670，`data-prepare-target` UI:1607）；规格写成通用菜单项，实现需按类型条件化。UI-SPEC:134 说 Build 折叠状态「记在 site.json 的 ui 状态即可，不必持久化」——**`SiteSettings` 没有任何 `ui` 字段**（state.rs:58-69），这是自相矛盾的一句，且与 ADR-0007「site.json 是站点应用设置的唯一来源」不符；issue 35 第 4 步也没有对应动作。漏做：`Credentials…` Sheet 在原型 09 只有按钮文字，16 页把它算作 Sheet 但 16 页的 Sheets 清单里**没有 Credentials**（只有 Publish/Add site/Settings/Versions/Fix preview/Batch edit/Template preview/Port conflict/QR/Site menu/Reference），原型 14/15 也没画它；`save_source_push` 的 `useKeychain` 与 `save_target_credentials` 两条路径（ADR-0006 逐条可选钥匙串）在 UI-SPEC:132 只写「+ 逐条 `Store in Keychain` Switch」，无原型页。虚假承诺：`✓ Connected · SSH key` 需要 `diagnose_source_push` 返回 `using` 字段（CMD:763,769），原型把 `SSH key` 作为静态标签，规格没说数据来源；`Turn on` 软按钮直接切开关需要新前端逻辑，但 `sp-enabled` 是 Publishing 页内的另一个控件（IA「一个功能一个家」冲突：开关出现两次）。

**10 Site — Check**：承担检查结果。一致。矛盾：UI-SPEC:139 说元信息 `1.4 s · 65 pages · Hugo 0.146.2 · 14 builds` 与「14 根 6px 竖条」迷你趋势条；后端 `CheckReport` 确有 `trend: Vec<f64>`（health.rs:42,824-834）与 `stats`（UI:817-822 使用 `html_pages`/`asset_bytes`/`build_seconds`/`hugo_version`），**但 UI-SPEC:139 与原型 10 的 `1.4 s · 65 pages` 与现有 `renderCheckView` 的 `HTML pages/assets/build time/Hugo` 四个 stat 卡片不一致**——原型把四个 stat 换成一行元信息，是设计变更不是矛盾，但 issue 35 第 4 步说「评分卡（44/700 分数、`Ready to publish` 或 `n issues to fix`、…、14 根趋势条，命令行不再显示）」没提删除 stat 卡片，实现会不知道该删。漏做：`workflow-conflict` 的第二按钮 `Keep Actions…`（UI:827）在原型 10 的 findings 行只有一个 `Fix` soft，规格也没提第二个动作，会漏。虚假承诺：`Ready to publish` 与 `0 issues` 的语义——`compute_score` 与 `check_errors` 只把 severity==Error 视为阻断（CMD:943-945），有 2 个 WARNING 时原型仍显示 `92 / Ready to publish`，这符合现状（UI-SPEC:148 的 `2 warnings` ghost），可留。

**11 Site — History**：承担回滚。一致。矛盾：UI-SPEC:143 说「`⋯`（Undo file 在执行行内）」、IA:24 说 `Site › History + Inspector › Versions`；现状 `data-undo-file` 是逐文件内联按钮（UI:794），原型 11 把 `⋯` 画成菜单但没有画 Undo file 目标，规格自相矛盾。漏做：`Open folder` 需要 `reveal_in_finder` 带具体路径（CMD:1320-1326 支持 `path` 参数，但 UI:1180 不传 path），规格没说打开哪个目录（`<site>/.hugokit/snapshots/` vs Application Support）；`Keep 50 ▾` 对应 `set_snapshot_settings` 未接线（3.1/二节）；`Show full diff` 需要一个完整 diff 展示，现状 `Operation.changes` 只有 path 与 before/after 文件路径、无内存 diff 字符串（`diffHtml` UI:806 用于 config/fix），`unified_diff` 是 snapshot.rs 的私有函数（:55），**原型画了 `Show full diff` 但当前后端不返回 diff 文本**——虚假承诺。

**12 Publish — Review**：承担 plan 阶段。一致（Sheet 640、三行 Check/Source/Destinations）。矛盾：UI-SPEC:150 说「Paused 目的地不列出」，而 `plan_publish_cmd` 的 `selected_targets` CMD:947-955 **不检查 `paused`**，只按 id 过滤——若从「All destinations (N=未暂停数)」进入没问题，但 `Try Again` 的 ids 来自失败目标（可能已暂停），规格与后端不一致。UI-SPEC:151「`Show changes before publishing` 关闭时跳过本 Sheet 直接进入执行态」与 UI:421 一致。漏做：原型 12 的 `2 warnings` ghost 需跳 Check 的 Warnings 过滤（3.1 第 2 点，不存在）；`+2 more` ghost（UI-SPEC:149）原型 12 没画（只画 3 个文件行）；`Open Check` 错误态按钮（UI-SPEC:148）原型 12 没画（只有 `✓ Ready` 就绪态）。虚假承诺：`M`/`A`/`D` 徽标需要 `Change.action`，`gitops::source_changes` 返回的 action 是 `"Delete"`/`"Add"`/其余（UI:1050 的 changeRow），可以映射，OK。

**13 Publish — Result**：承担 done 阶段。一致。矛盾：UI-SPEC:156 的 `Committed 3 files · a1b2c3d` 需要 commit 短哈希，但 `run_publish_inner` 只返回 `commit_message`（CMD:1033-1037,1089）不含 hash，`gitops::commit_local` 返回 `(_made, commit_message)`；原型/规格的 `a1b2c3d` **当前后端不支持**。同理 `Actions run #128 completed` 需要 workflow run 编号，`prepare_and_publish_github_pages` 的 `steps: Vec<String>` 里可能有文本但 `target_result` CMD:874-879 只传 steps/message/live_ok，没有结构化 run id；规格把它当时间线文本写死，属示例数据而非真实字段。UI-SPEC:157 的 `Nothing was published` 在原型 13 没画（只有 `FAILURE — ONE DESTINATION` 变体），`Aborted` 变体缺原型页。UI-SPEC:157 说「失败步骤 ✕ + 原因 12 muted（可执行下一步）」，原型 13 的 `Check the password, or switch to an SSH key.` 是静态文字，没有可点动作。

**14 Add site**：承担三段添加与配置检测。一致（Sheet 560、就绪/需处理双态、建议配置代码块 + Copy）。矛盾：UI-SPEC:162 说 New site「只多两行：`Starter` 下拉与 `Initialise Git` Switch」，而现有 `new-site` 面板有 **Config format 下拉 + 5 个 starter 选项 + git init**（UI:891-899,1255-1268），`create_site` 也接受 `config_format`/`starter_options`（CMD:127-138）。原型 14 只画了 `Existing folder` 与 `NEEDS ATTENTION` 两种状态，**没有画 New site / From Git 的表单形态**；issue 35 第 6 步说「New site 只多 Starter + Initialise Git」，等于把 Config format 和 5 个 starter 选项删掉——这是**明确的功能丢失**（`starter_options` 与 `config_format` 仍在后端）。UI-SPEC:166 说有 error 时主按钮改 `Add anyway`，`diagnose_site_dir` 的 `ok` 由 error 决定（CMD:1219），与原型一致。漏做：`Watch a folder`（UI:878-880,1253）在 14 页与 IA:41 的三项菜单里都没有（3.1 第 5 点）。`From Git` 的 `Into folder` 与 `Repository URL`（UI:882-884）在 UI-SPEC:162 被合并成 `Repository URL` + `Save directory`，命名变了但 `import_git_site` 的 `parent` 语义是父目录（CMD:140-145，`import_from_git` domain/site.rs:284），需说明。虚假承诺：`CONFIGURATION CHECK` 的 `Test build 1.4 s` 需要 `build_isolated` 的 `duration_secs`（check/build.rs:30），`diagnose_site_dir` CMD:1209-1217 确实返回 `Test build succeeded in {:.2}s`，OK；`+3 more`（UI-SPEC:165）原型 14 没画。

**15 Settings**：承担应用级设置。一致（Sheet 820×560、五个左分类）。矛盾：UI-SPEC:171 说 Notifications 只有**两个** Switch（`Publish results`、`Server errors`），而 `NotificationSettings` 有**四个**开关（state.rs:18-24：server_started / server_stopped_unexpectedly / publish_succeeded / publish_failed），现状 UI:854 渲染全部四个。原型 15 只画了 General 分类（三个 Switch），**其余四分类的表单都没画**，UI-SPEC:170-174 用文字描述，但 ADR-0008「原型即规格」要求视觉真值在 drawio——4/5 的 Settings 内容没有原型页。漏做：Appearance 选择（UI:852，四种外观 `flat`/`warm-gradient`/`quartet`/`liquid-glass`）在 UI-SPEC:170 的 General 里没有、原型 15 也没有；`github_client_id` 的 OAuth App Client ID 输入（UI:243,1222-1224）与 `githubSectionHtml` 的 PAT 登录（UI:235-241）在 UI-SPEC:172 只写 `Sign in with GitHub` + `Use a token`，**Client ID 输入无处安放**——而 `github_start_auth` 必须靠它（CMD:1240-1248）；`notification_permission_status`、`open_notification_settings_cmd`、`copy_diagnostics_cmd`（诊断复制）在 15 页/规格里都没有入口；`check_for_update_cmd`/`download_update_cmd` 有 Updates 分类但原型没画。虚假承诺：`Dart Sass 1.32.1`（UI-SPEC:173）需 `install::has_dart_sass` 返回版本，CMD:74-78 只有 `hugo_ensure_sass` 返回路径字符串，无版本查询命令；`Re-detect` 对 Sass 无对应命令；`Version 1.0.0` 有 `env!("CARGO_PKG_VERSION")`（CMD:63,1497），OK。

**16 Navigation map**：承担导航树与入口收敛清单。一致（与 IA §2.1 的 10 条收敛一一对应）。矛盾：16 页的 Sheets 清单含 `Reference · searchable lookup`，而 IA:101 的全局面板清单也含 Reference，但 IA §4 把 Reference 放在「站点轨底部（全局入口）」——**同一个 Reference 既被列为 Sheet 又被列为轨底入口**，IA:38 说「移到站点轨底部（全局入口）」；UI-SPEC:189 文案表也是轨底 `Reference`。16 页把它算作 Sheet 会造成实现形态冲突。同样 16 页把 `Template preview` 列为 Sheet，而 UI-SPEC:123/原型 07 把它画成右卡内嵌帧（3.3 第 07 点）。漏做：16 页的「REMOVED DUPLICATES」清单没有覆盖 3.1 里发现的菜单栏 extra、URL scheme、快捷键、Try Again、QR 入口消失、Watch folder 等项；**issue 35 的 7 步是否覆盖第一节全部功能**：不覆盖。逐项核对：
- 第 1 步（骨架/令牌）覆盖 A 的站点轨与 K 的 ⌘1/2/3，但不含 A 的 `watch_folder`/`rescan_folders`、I 的 `hugo_ensure_sass` 入口、J 的 URL scheme/菜单栏/崩溃/诊断/更新弹窗（只在「不在本轮」里说沿用现状，没有验收项）。
- 第 2 步覆盖 B 大部分，但 B 的 `search_pages_cmd`（全文搜索）、taxonomy 三命令、Inspector 扩展字段、`#inspector-extra` 展开区、Custom order ↑/↓、批量编辑入口都没列。
- 第 3 步覆盖 C 的网格/详情/快捷键，但 C 的 `add_media_cmd`（`＋ Add files`）、`move_media`（拖拽移动）、`USED BY` 取数、`Search media` 过滤没有对应动作。
- 第 4 步覆盖 D/E/F/G/H 的界面外壳，但 `set_snapshot_settings`（Keep 50）、`set_server_options` 的第六个 flag、`open_browser`、`Preview with` 选择器、`classify_preview_link`、QR 入口、`Credentials…` Sheet、`Show full diff`、Check 的 `Keep Actions…` 第二按钮、`Open folder` 目标目录都无动作。
- 第 5 步覆盖 G 的统一管线，但 `cancel_publish_cmd`（`#cancel-publish` UI:1300，running 态）与 `Aborted` 变体没有原型页也没有验收项。
- 第 6 步覆盖 A 的 Add site 与 I 的 Settings 外壳，但删掉了 `config_format` 与 5 个 starter 选项、漏了 Client ID 输入、Appearance 选择、通知四开关合并为两个。
- 第 7 步是文案守卫与验收，不含任何功能回归项（除「目录检测、站点创建/Git 导入、GitHub 登录/登出、通知开关仍可用」一句）。

结论：issue 35 的 7 步以「界面外壳重排」为单位，不是以功能为单位；第一节列出的 A–K 里，有 19 个注册命令零前端调用、原型 16 页无承载，交接后会被当成「不在本轮」而永久丢失。

## 五、优先级建议

### P0（交接前必须修，否则开发做错或丢功能）
1. 在 IA 新增「K 非 GUI 入口」条款：把快捷键表（UI:1713-1754）、菜单栏 extra（platform.rs:158-182）、URL scheme（urlscheme.rs:9-13）登记为受控的第二类入口，明确「唯一归属」约束只作用于 GUI 按钮；否则 ADR-0008 的原则无法自洽。
2. 补原型 14 的 `New site`/`From Git` 两态并保留 Config format + 5 个 starter 选项，或改 UI-SPEC:162/issue 35 第 6 步，明确它们被删的理由与后端 `starter_options`/`config_format` 的去留。
3. 修 UI-SPEC:97「失焦即改但显式保存仍保留」：`save_front_matter`（CMD:304-319）无 blur 自动保存，改成「显式 Save」。
4. 修 UI-SPEC:134「记在 site.json 的 ui 状态即可，不必持久化」自相矛盾，`SiteSettings`（state.rs:58-69）无 `ui` 字段；改成前端内存状态。
5. 修 UI-SPEC:150「Paused 目的地不列出」与 `selected_targets`（CMD:947-955）不检查 paused 的冲突：要么按规格在 plan 里过滤，要么改规格。
6. 为 `server_qr_cmd`（CMD:1549-1570）在原型 08/16 补一个发起入口；当前 QR 入口在原型里消失。
7. 为 19 个注册但零前端调用的命令做一次显式裁决表（保留/接入口/删除），至少含 `set_snapshot_settings`（对应原型 11 的 `Keep 50 ▾`）、`add_media_cmd`（对应原型 05 的 `＋ Add files`）、`taxonomy_*`、`search_pages_cmd`、`copy_diagnostics_cmd`。
8. 修原型 13 的 `Committed 3 files · a1b2c3d`：后端不返回 commit hash（CMD:1089），改成 `Committed 3 files` 或新增返回字段；`Actions run #128` 同理。
9. 修原型 11 的 `Show full diff`：后端不返回 diff 文本（`unified_diff` 为 snapshot.rs:55 私有），需先定数据契约再画。
10. 把 3.2 节标「漏网」的 12 条文案补进 issue 35 第 7 步的 grep 清单与 `3l` 守卫；特别是 UI:770、UI:769、UI:987（与代码矛盾）。
11. 明确「后端 finding/detail 文本不受文案守卫约束」（health.rs:30-35 与原型 10），否则第 7 步「全仓 grep 清理」会删数据文案。
12. 修原型 03：`#inspector-extra`（UI:706,1152-1159）必须有承载位置，否则 `backlinks_cmd`/`outline_cmd` 点了没反应。
13. 修原型 16 的 Reference 归属矛盾（16 页列为 Sheet，IA:38/UI-SPEC:189 列为轨底入口），并统一 `Template preview` 形态（Sheet vs 内嵌帧，UI-SPEC:123 用了「或」）。

### P1（实现中顺手修）
14. 补原型 01 的 `--border-strong`/`--faint`/`--accent-ink`/soft 色色板格，与 UI-SPEC §1 对齐。
15. 统一媒体筛选项命名与大小写（UI-SPEC:109 `Images`/`Audio & video`/`Documents` vs 原型 `images`/`Video`/`Documents`）。
16. 修 UI-SPEC:89 的工具行宽度约束（03 页 424 宽内 6 个按钮）与 UI-SPEC:82 的列内边距（214+78 vs 324 宽）。
17. 修 UI-SPEC:97 的 `Draft` 开关形态（原型 03 是 Date 右侧开关行，规格说 label 上 input 下）。
18. 修 UI-SPEC:126 第六个 flag（`Open in browser when starting`）在 `set_server_options` 的接线，及 UI-SPEC:118 的 `config/` 目录站点单按钮分支。
19. 补原型 12 的 `+2 more`、`Open Check` 错误态，原型 13 的 `Aborted` / `Nothing was published` 变体，原型 14 的 `+3 more`。
20. 补 16 页 Sheets 清单里的 `Credentials…`（ADR-0006 逐条 Store in Keychain）并给出原型页。
21. 修 UI-SPEC:171 通知开关数量（4 个 vs 2 个）与 UI-SPEC:173 `Dart Sass 1.32.1` 无版本查询命令的问题。
22. 修 `github_client_id` 输入在 Settings › GitHub 的位置（UI-SPEC:172 只给 `Sign in with GitHub`，CMD:1240-1248 强制需要 client id）。
23. 修 UI-SPEC:143 `Open folder` 的目标目录（`<site>/.hugokit/snapshots/`，ADR-0007）与 `⋯` 里 Undo file 的形态矛盾。
24. 修原型 02 `Date ↓` 的下拉形态与 `Custom order` ↑/↓ 按钮、`Batch Edit` 入口的承载（16 页只提一句）。
25. 修原型 10 第二按钮 `Keep Actions…`（UI:827）与四个 stat 卡片的去留（issue 35 第 4 步未提）。
26. 修 UI-SPEC:148 `2 warnings` 跳「Check 的 Warnings 过滤」——后端/前端无此过滤，改成跳 Check 页并高亮 WARNING。
27. 补 UI-SPEC §5 文案表：`Check the password, or switch to an SSH key.`、`Use the address where the site is served.` 等失败下一步（UI-SPEC:205 清单不全）。
28. 修 UI-SPEC:177 非界面说明页与 UI-SPEC:207「禁用任何以句号结尾的界面描述」的边界，避免文案守卫误扫 16 页。

### P2（可延后）
29. 清理后端兼容命令 `publish_target_cmd`/`publish_all_cmd`/`plan_changes_cmd`（CMD:1099-1134）与 `plan_publish_cmd` 的重复计划路径，统一到一条管线。
30. 补齐 Inspector 的 description/slug/url/weight/publishDate/expiryDate 字段（后端 `FmValue` 已支持）与 archetype 选用（`create_page_cmd` 已有参数）。
31. 补 taxonomy 管理入口（`rename_taxonomy_cmd` 等）与 `site_overview` 的最近编辑/变更数展示。
32. 为 `watch_folder`/`rescan_folders` 找一个归属（IA:41 的三项菜单之外），或明确按 F12 现状不做。
33. 统一 `⇧⌘T` 文案（UI:788 声称有、UI:1713-1754 无实现）与 `⌘↩`（UI-SPEC:75 声称有、`onKey` 无实现）。
34. 补 `classify_preview_link`（theme.rs:150）的预览内链接策略与 `Preview with ▾` 的真实内容页选择器。
35. 补 `ui/src/styles.css` 中 `--radius: 10px` 与 UI-SPEC:26 圆角体系（14/10/7/8/999）的令牌化。

<!-- subagent: claude CLI (claude -p) / tencent/hy4 via local magpie gateway / 2026-12-31 14:46 / 独立评审 -->

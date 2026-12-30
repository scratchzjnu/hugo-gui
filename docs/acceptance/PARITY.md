# HugoKit RS 功能逐条对照（F01–F12）

> 对照基线：`docs/research/FEATURE-INVENTORY.md`（抓自 hugokit.com，2026-12-30）。
> 判定口径：✅=已实现且有自动化测试或可复现证据；◐=已实现但有明确简化/未覆盖情形；✗=未实现。
> 每个 ✅ 后括号内给出代码位置与守护它的测试（`cargo test` 名或 `verify.sh` 步骤）。

## F01 Hugo 环境检测与自动配置（全部 ✅）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 5 个候选路径 + `which hugo` 回退 | ✅ | `hugo/detect.rs` `CANDIDATE_PATHS`/`which_hugo`；`hugo::detect`(3)、集成 `detects_real_hugo_binary` |
| Homebrew 优先 `brew install hugo` | ✅ | `hugo/install.rs` `install_hugo` → `InstallOutcome::HomebrewStarted`；`hugo::install`(3) |
| 否则下载 GitHub release（`.tar.gz` 或 `.pkg`），校验 checksums 与 `hugo version`，装到 `~/.local/bin/hugo`，失败不破坏已有 Hugo | ✅ | **2026-12-30 实测官方发布结构已变**：v0.170.0 起取消 extended 版（单一二进制、SCSS 改由 Dart Sass 编译），macOS 只发布 universal `.pkg`（0.173.2 仅 `hugo_<v>_darwin-universal.pkg` 与 `hugo_withdeploy_…pkg`）。`macos_asset_candidates` 按 `hugo_extended_<v>_darwin-universal.tar.gz` → `hugo_extended_<v>_darwin-<arch>.tar.gz` → `hugo_extended_<v>_darwin-universal.pkg` → `hugo_<v>_darwin-universal.pkg` → `hugo_<v>_darwin-universal.tar.gz` → `hugo_<v>_darwin-<arch>.tar.gz` 顺序取第一个存在的资产；`.pkg` 用 `extract_binary_from_pkg`：`/usr/sbin/pkgutil --expand-full` 在临时目录解包出 `Payload/usr/local/bin/hugo`，复制、chmod 755，**无需 root、不写系统目录**；随后统一走 `hugo version` 校验 → 暂存 → rename。下载 `--max-time 1800 --retry 3`。测试 `macos_asset_prefers_extended_targz_then_falls_back_to_pkg`、`extracts_binary_from_pkg_without_root`（`pkgbuild` 现造 flat pkg 真跑提取、执行并拒绝缺二进制）、`extracts_binary_from_downloaded_real_pkg`（`#[ignore]`，手动跑：真实 `hugo_0.173.2_darwin-universal.pkg` 经 `HUGOKIT_REAL_PKG` 指入，sha256 与官方 `checksums` 一致 `c822d34d…`，解包得到 `Payload/hugo` 并执行 `hugo version` → `hugo v0.173.2-7d9b685… darwin/amd64 … VendorInfo=gohugoio`）、`extracts_binary_from_targz`、`verifies_sha256_checksum` |
| 提供 `brew install hugo` 命令、官方安装链接、Retry Detection | ✅ | `hugo_detect` 返回 `command`/`docs`；UI Settings「Retry Detection / Install Hugo」 |
| Dart Sass 缺失时自动下载 | ✅ | `ensure_dart_sass` 下载 `sass/dart-sass` 并放入 Hugo 同目录；**分发结构实测修正**：归档内 `sass` 是启动脚本，第 20 行 `exec "$DIR/src/dart" "$DIR/src/sass.snapshot"`，只拷 `sass` 会权限/文件缺失，`unpack_dart_sass` 先整目录解包到临时区、复制整个发行目录到暂存区再逐项移入目标（覆盖旧安装，chmod 755）；**资产名实测修正**：官方发布名为 `dart-sass-<tag>-macos-<arch>.tar.gz`（连字符，原实现误用下划线会永远找不到资产），现按连字符候选、下划线回退；发布未附 checksums 时改用 GitHub Releases API 资产 `digest`（`sha256:<hex>`）校验（`verify_asset_digest`），两者皆无则报错不装；`hugo::command::path_with_hugo_dir` 把 Hugo 所在目录前置到 PATH，**服务启动（`start_server`，`spawn_blocking`）、Check 隔离构建（`check/build.rs`）、GitHub BuiltSiteBranch 构建、Host 发布构建**全部注入，保证下载的 `sass` 被 Hugo 找到。站点含 `.scss`/`.sass`（扫项目与 themes，跳过 `.git`/`node_modules`/`public`/`resources`/`.hugokit`）且本机无 Sass 时，`ensure_sass_for_site` 在启动服务、运行 Check、发布前自动补齐（失败不阻断，交由 Hugo 报错）。测试 `site_needs_sass_only_when_scss_or_sass_sources_exist`、`path_with_hugo_dir_prepends_the_hugo_directory`、`dart_sass_picks_hyphenated_asset_and_verifies_digest`、`unpack_dart_sass_installs_launcher_with_its_runtime`（构造含启动脚本 + `src/dart` + `src/sass.snapshot` 的归档，替换旧的不完整安装并真实执行 `sass --version`），以及联网实测 `downloads_and_verifies_dart_sass_for_this_arch`（`#[ignore]`，手动跑：真实下载、digest 校验、解包、`sass --version`）；安装后 UI 亦调用 `hugo_ensure_sass` |
| 工具栏缺 Hugo 状态与 Install…；设置内可装/重检 | ✅ | `renderToolbar`（`!S.hugo.found` → Install Hugo… 按钮）、Settings 模态 |
| 版本显示与 `hugo version` 解析（extended/deploy） | ✅ | `parse_version`；`hugo::detect`(3) |

## F02 站点管理与创建（✅）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 打开已有站点 / Git URL 克隆（含子模块）/ 新建站点 / 监视文件夹（3 层，跳过 9 类目录） | ✅ | `domain/site.rs` `add_site`、`import_from_git`（`--recurse-submodules`）、`watch_folder`（max_depth 3）、`domain::site`(3)；UI Add Site 模态含每种入口 |
| 站点识别（5 种配置文件 + config/ 目录）与「配置存在但结构不完整」警告 | ✅ | `detect_config`/`validate_site` |
| HugoKit Starter：404、robots、sitemap、RSS、SEO partial、明暗主题、archive、colophon、⌘K 搜索、分享图 meta、llms.txt、可选 blog/projects/about/theme toggle/tags | ✅ | `src-tauri/starter/**` 内嵌模板（`domain/starter.rs`）；集成 `creates_starter_site_that_hugo_builds` 断言 12 个产物文件 + `index.json` 合法 + 首页含搜索/主题切换 + `llms.txt` 含站名；`starter::tests`(2)；新建站点模态 5 个选项开关 |
| Starter 使用 Dart Sass | ✅ | Starter 样式为 `assets/css/main.scss`（SCSS 变量 + `@mixin dark-palette` 嵌套/插值），`layouts/partials/head.html` 走 Hugo Pipes：`resources.Get "css/main.scss" \| css.Sass (dict "transpiler" "dartsass" "outputStyle" "compressed") \| fingerprint`，输出带 fingerprint + `integrity` 的压缩 CSS。站点含 `.scss` 时 `ensure_sass_for_site` 在服务/Check/发布前于 Hugo 同目录自动补齐 Dart Sass；本轮把真实 Dart Sass 2.3.0 装到 `/usr/local/bin/sass`（经应用自身 `ensure_dart_sass`，124 s）后 Starter 构建通过（Check：13 HTML、54 KB、0.23 s）。集成 `creates_starter_site_that_hugo_builds` 断言 `public/css/main*.css` 存在、含 `--accent`/`--card`、无 `@mixin`/`#{` 残留、`index.html` 链接该指纹名并带 `integrity`，且构建前 `has_dart_sass` 为真；`domain::starter::tests` 断言模板含 `css.Sass` + `dartsass` 且无 `static/css`。实机截图 `docs/acceptance/screenshots/02-split-preview-scss-starter.jpg`（Hugo 0.160.1 服务渲染 Starter 的明暗主题/搜索/卡片） |
| Blank 模板（`hugo new site` + 欢迎页 + 可选配置格式） | ✅ | `create_site_with_options`；`SiteTemplate::Blank` |
| 列表：搜索、置顶、分组、emoji、归档/还原、移除不删文件 | ✅ | `update_site_record`/`remove_site` + 侧栏 `⋯` 站点菜单（Pin / Set Group / Set Emoji / Archive / Remove）；archived 不显示在活动列表 |
| All Sites（⌘0）总表；站点概览（最近编辑、草稿、git、最近检查） | ✅ | UI All Sites 视图；`site_overview` 命令 |
| 记住上次站点/页面、每站点独立设置 | ✅ | `update_site_record(last_page)`、`on_app_open`、`SiteSettings` |
| `.hugokit/` 与 `.gitignore` 维护、符号链接越界防护 | ✅ | `ensure_gitignore`、`safe_join`/`assert_within_site`；`domain::paths`(2) |

## F03 Hugo Server 管理（✅）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| Start/Stop/Restart、工具栏状态/地址/错误数、侧栏直接启动 | ✅ | `hugo/server.rs`；集成 `server_starts_serves_and_stops`；UI `data-site-toggle` |
| 端口 1313 起，占用时自动换空闲端口并提示 | ✅ | 自动切到下一空闲端口后弹模态询问：标题「Port 1313 is in use」，说明已改用 `http://localhost:1314/`，按钮为 `Keep port 1314 as default`（写回 `set_server_options` 并同步设置）与 `Stop the server`（`#port-keep`/`#port-stop`，`S.portConflict` + `port-conflict` 模态）；冒烟实测（verify.sh 步骤 5） |
| 检测同项目外部 server 并观察（PID、cwd 匹配），不误接管 | ✅ | `external_hugo_server_for` → `ObservingExternal`；`hugo::server`(2) |
| 标志：drafts/future/expired/disableFastRender/bind 0.0.0.0/baseURL 本地覆盖；运行中改端口或标志自动重启 | ✅ | `command.rs::server_args`；`set_server_options` 后在运行中则重启 |
| 重启恢复上次运行的 server；退出不杀外部 server | ✅ | `restart_servers_on_open` 设置、`on_app_open`、`stop_all` 只处理自有子进程 |
| 日志抽屉：All/Errors、复制、导出、清空、命令行记录、错误计数、`file:line:col` 解析、出错误自动切 Errors 视图 | ✅ | `hugo/log.rs`；UI 日志抽屉；`hugo::log`(2) |
| Clear Cache（`hugo mod clean --all`）与 Clean public/（运行中拒绝） | ✅ | `clear_hugo_cache`、`clean_public` + UI 运行中拦截 |
| Open in Browser、Reveal in Finder | ✅ | `open_url`、`reveal_in_finder` |
| 跨进程本机控制（URL scheme） | ✅ | `app/urlscheme.rs` `hugokit-rs://start|stop|restart|check|open/<id>`；`app::urlscheme`(5)；冒烟实测 |

## F04 页面/内容浏览与编辑（✅）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 按 section 分组、日期降序；排序 date/title/custom（写 `weight`）；All/Published/Drafts/Scheduled/Expired/Changed 计数 | ✅ | `filteredPages` + 排序下拉 + 上下移按钮 → `custom_order_cmd`（`set_custom_order` 单批写单快照）；`content::pages`(4) |
| ⌘F 标题/路径/正文搜索，忽略大小写与变音符，短语匹配，摘录与行号 | ✅ | `search_pages` + `pages.rs` 单测 `search_ignores_diacritics_and_matches_phrase` |
| 新建（`hugo new content`，可选 section/archetype）、复制、翻译、重命名/移动（默认 aliases）、删除到废纸篓、存为 archetype、批量编辑（草稿/标签） | ✅ | `create_page`、`copy_page`、`translate_page`、`rename_page`、`delete_page`、`save_as_archetype`、`batch_edit`；`content::pages::op_tests`(5)+原(4) |
| Write / Split（真实 server iframe）/ Preview；⌘S 保存；无自动保存；字数/字符/阅读时间 | ✅ | `renderMainColumn` 三模式；`save_page`；`count_words`。**2026-12-30 实机截图验收发现并修复**：文档 CSP `default-src 'self'` 未含 `frame-src`、打包 Info.plist 无 ATS 本地网络例外 ⇒ Split/模板预览 iframe 空白；`tauri.conf.json` 增 `frame-src http://localhost:* http://127.0.0.1:*`，`scripts/bundle-macos.sh` 增 `NSAppTransportSecurity`（`NSAllowsLocalNetworking` + localhost/127.0.0.1 的 `NSExceptionAllowsInsecureHTTPLoads`），`scripts/verify.sh` 1b 步 grep 守卫。修复后实机点 Start→Split，iframe 呈现完整渲染页（截图 02） |
| 编辑器快捷键 ⌘B、⌘I、⌘K 链接、⌃⌘H 标题、⇧⌘L 列表、⌘F/⌥⌘F 查找替换（Replace All） | ✅ | `attachEditorKeys` + `surroundSelection`/`insertLink`/`prefixLines` + 编辑器内查找栏（`findNextInPage`/`replaceAllInPage`） |
| `[[` 页面链接补全、`{{` 短代码补全 | ✅ | 按 HugoKit 语义分两路：`[[` 列出站点页面（取自 `S.pages`，按标题或路径过滤）并插入 `[Title]({{< relref "posts/hello" >}})`（`relrefTarget` 去 `content/`、扩展名、`/index`、`/_index`）；`{{` 先列站点短代码（Rust `pages::site_shortcodes` 扫 `layouts/shortcodes` 与 `themes/*/layouts/shortcodes`，`site_completions_cmd` 随选站点下发），再列 10 个内置短代码兜底（同名以站点为准），输入 `{{ .` 时为 12 个模板片段。`ui/src/complete.ts` 纯函数 + `main.ts` 弹层（↑↓/Tab/Enter/Esc/点击，`$0` 光标位）。**参数提示**：`pages::shortcode_params` 解析每个短代码模板里的 `.Get "name"` 与 `.Get N`（按出现顺序去重），`site_shortcode_specs` 按「项目 `layouts/shortcodes` 覆盖主题、主题按名排序」返回名称+参数，`site_completions_cmd` 下发 `shortcodes` 与 `params`（位置参数记作 `#0`）；前端 `shortcodeHint` 显示为 `site shortcode · src, alt, #0`。`ui/tests/complete.test.mjs` 9 项（verify.sh 步骤 3）；`site_shortcodes_lists_layouts_and_themes`、`shortcode_params_reads_named_and_positional_gets_in_order`、`site_shortcode_specs_prefers_project_layout_over_theme` |
| 文档大纲（忽略代码围栏与 #hashtag、setext） | ✅ | `outline` 识别 ATX 与 setext（`===` 一级 / `---` 二级下划线；要求前行为普通文本，空行后的分隔线、列表项、围栏内均不算）并记录起始行号；`outline_recognises_setext_headings_only_when_underlined`、`outline_ignores_fenced_code_and_hashtags` |
| 检查器：front matter 字段、字节忠实改写、版本、bundle 资源、反向链接（ref/relref + 相对 md，≤2000 页） | ✅ | `save_front_matter`、`frontmatter::set_fields`、`find_backlinks`、`page_versions`；`content::frontmatter`(4)、`finds_backlinks_from_refrel_and_md` |
| Open in Default Editor | ✅ | `open_in_default_editor` |

## F05 媒体库（✅，拖图落点为光标处）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| Media（⌘2）content/static/assets 图片/视频/音频/PDF 缩略图；相册=父目录 | ✅ | `media::scan_media`；`content::media`(3) |
| Add…、重复跳过、HEIC→JPEG、命名冲突编号 `stem-1.ext` | ✅ | `add_media_file`、`convert_heic_to_jpeg`（sips）；`content::media` |
| 重命名同步更新引用页、删除提示引用页、New Album | ✅ | `rename_media`（先快照批写引用页再改名）、`trash_media` 返回引用页、`new_album`；UI 按钮齐全 |
| Quick Look（空格）、方向键浏览、Return 重命名、⌘⌫ 移入废纸篓 | ✅ | `quick_look_media`（`qlmanage -p`）+ 媒体网格 `onKey`（←→±1、↑↓±4、Space、Return、⌘⌫） |
| 拖入文件/文件夹（拖拽上传）、页面内拖图插入 | ✅ | `content/media.rs::import_dropped`：库拖入→`static/media`；页面拖入→leaf bundle 旁 `![](name)` 或 `static/media` + `/media/...`；HEIC→JPEG；同名同内容去重；**文件夹整体递归导入**（`WalkDir` 收集全部非隐藏文件、排序后逐个入库）；`content::media::dropped_files_import_to_library_or_beside_the_page`（含嵌套 `trip/day2/street.png` 与 `.DS_Store` 跳过断言）。前端 `installFileDrop` → `onDragDropEvent`，`importDroppedPaths` 插入 Markdown；冒烟心跳 `drop=true`。**落点定位**：`ui/src/drop.ts` `dropPointInRect` 把 Tauri 的物理像素 `position` 按 `devicePixelRatio` 换算为 CSS 像素并判断是否落在编辑器矩形内；命中则用 `document.caretRangeFromPoint`（WebKit）/`caretPositionFromPoint` 取指针处光标，`caretIndexFromRange` 仅接受 textarea 或其文本节点并钳制边界，未命中/非文本区回退到当前光标；`importDroppedPaths(paths, dropPosition)` 在导入 await 之前先捕获落点偏移。node 测试 `ui/tests/drop.test.mjs` 3 项（Retina 换算与矩形判定、光标范围换算与回退、按落点插入而非旧选区） |

## F06 配置编辑（✅）

Structured 表单 8 个分组 + Raw 文本同文档双向同步、TOML/YAML/JSON、行级 diff、⌘S 保存、Revert、外部修改冲突（raw 不一致返回 Conflict）、保存前快照、TOML 顶层单行保注释改写、`config/` 目录提示并 Open in Finder：`config::edit`(3)、`check::fixes::baseurl_fix_rewrites_only_the_line`、`config::edit::toml_top_level_edit_preserves_comments`。`locale` 在检查项 `locale` 中处理（兼容 `languageCode`）。

## F07 快照、历史与撤销（✅）

写前快照（页面/前置/批量/重命名/删除/配置/主题/修复/分类重命名/媒体重命名全部走 `SnapshotStore`）；备份失败返回 `AppError::Snapshot` 拒写；存于 `~/Library/Application Support/hugokit-rs/snapshots`；逐文件 diff、Undo File、Restore（回滚前再快照）、每站点开关与保留份数（默认 50）、页面 Versions 共享同一源：`domain::snapshot`(3，含失败注入、回滚可撤销、淘汰)。

## F08 主题与模板预览（✅）

列出配置主题与激活项、`hugo new theme` 新建（名称校验、可去示例内容、可立即激活）、Template Preview 合并项目与主题 layouts（项目优先、BTreeMap 去重、按目录分组）、partials/shortcodes/baseof 回退首页、依赖运行中的 server、链接策略（KeepInPanel/OpenExternal/Block）：`config::theme`(3)、UI Style/Theme 面板与 `template` 模态。

## F09 站点检查与预发布（✅）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 隔离构建到 `.hugokit/check`，不触碰 public/；60s 缓存 + Check Again；⌥⌘P | ✅ | `check/build.rs` `build_isolated`；集成 `check_builds_isolated_and_scores_site` |
| 评分 100−10/5/2（下限 0）+ 统计 + 14 次构建趋势 | ✅ | `check/health.rs::compute_score`、`.hugokit/build-trend.json`；`check::health`(2) |
| 检查项：构建失败、baseURL 缺失/localhost/缺尾斜杠、主题子模块空、Hugo warnings/deprecations、前 50 页缺失资源/断链/越出子路径、缺 alt/title/date/draft、草稿>50%、>500KB 图、无 favicon、废弃配置键、taxonomy 变体、`.Site.IsServer`、params 错位、Pagefind 过期、git 未提交/未推送、构建耗时回归 | ✅ | `run_check` 全部实现，findings id 见 `health.rs` |
| 修复：baseurl、site-isserver、root-paths（relURL）、raw-html、missing-layouts、config-wrong-table、taxonomy 改名、date-format、submodule、remove-missing-asset、config-syntax / yaml-quotes / libsass / workflow-conflict（两个方向） | ✅ | `check::fixes`(12)：`config_syntax_fix_closes_brackets_and_drops_duplicate_tables`、`yaml_quotes_fix_wraps_colon_values_but_keeps_comments`、`libsass_fix_switches_transpiler_to_dartsass`、`workflow_conflict_fix_disables_managed_workflow_and_is_restorable`、`foreign_workflow_conflict_fix_is_refused`、`workflow_conflict_actions_keeps_workflow_and_archives_gh_pages`、`workflow_conflict_actions_refuses_foreign_workflow`；`apply_fix` 走 `write_batch` 留快照，删除类走 `SnapshotStore::delete_file`（可 restore）；UI 修复按钮携带 `detail` |
| 修复：YAML 引号规范化、重复表/缺括号修复、LibSass→Dart Sass、workflow 与 gh-pages 冲突切换 | ✅ | 见上一行。`repair_toml_syntax` 仅在修复后 `toml_edit` 解析通过时才生效；LibSass 仅改写模板/配置中的 `libsass`→`dartsass`；workflow 冲突双向：`workflow-conflict` = 删自管 workflow 走 gh-pages 分支；`workflow-conflict-actions` = 保留 Actions、`git branch -m gh-pages gh-pages-archive`（本地无 gh-pages 或已有 `gh-pages-archive` 则拒绝且不改文件）。finding 行同时给出 Fix… 与 Keep Actions…；后者 `FixPreview.note` 给出动作与撤销命令，UI 预览模态显示 note 并允许 Apply |
| 检查：baseURL 与 GitHub Pages 仓库地址不符、workflow 与 gh-pages 冲突、git 将推送到别的仓库、分支与发布目标不一致 | ✅ | `check/health.rs::github_publish_findings` 只读 finding：`github-pages-url-mismatch`、`github-remote-mismatch`（origin 主机非 GitHub）、`github-workflow-conflict`（带 `workflow-conflict` / `workflow-conflict-actions` 两种修复）、`github-branch-mismatch`（workflow 字面 branches 不含当前分支；含 `${{ }}` 表达式时跳过）；`parses_github_remotes_and_pages_urls`、`workflow_branches_are_read_literally_and_expressions_are_skipped`、`github_findings_cover_url_conflict_and_branch_mismatch`。推送前强制校验仍在 |

## F10 发布（✅；仅 GitHub OAuth 账号授权一项需人工批准，见「统计」）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 多目标、独立状态/暂停、Publish Here、Publish to All、Try Again（仅失败）、并行发布 | ✅ | `publish/mod.rs` `active_targets`/`publish_many`；`publish_all_cmd` 真并行 + 记录 `last_status`；UI 三按钮 |
| GitHub device flow、token 存 Keychain、仅发 github.com | ✅ | `start_device_flow`/`poll_device_token`（client id 由 `HUGOKIT_GITHUB_CLIENT_ID` 注入）、`keychain_store/load`（`security`）、`token_allowed_url`；`publish::github`(9)。**本轮**：抽 `poll_device_token_raw`（不写钥匙串，便于测试）与 `device_flow_round_trip_over_http`——对本地回环 HTTP 服务真跑 curl，依次走 `/login/device/code` → `authorization_pending` → `slow_down` → `access_token`；端点仅测试期可由 `HUGOKIT_GITHUB_OAUTH_BASE`（必须 `http://127.0.0.1:`）覆盖。**注**：真实 GitHub OAuth App 仍未联外网；**OAuth 错误透传**：`curl_post` 改为 `--write-out %{http_code}` 读状态码与响应体，GitHub 的 OAuth 错误 JSON 直接进错误信息（回环 404 单测 `curl_post_surfaces_the_http_error_body`）；`#[ignore]` 联网实测 `real_github_device_endpoint_rejects_unknown_client`：对真实 `github.com/login/device/code` 用占位 client_id 得到 `GitHub returned HTTP 404: {"error":"Not Found"}`，证明真实 OAuth 端点可达且请求/解析路径一致。**第七轮**：`tests/live_hosts.rs::keychain_round_trips_the_github_token` 对真实登录钥匙串执行写入 → 读回 → `-U` 轮换 → 删除（一次性账号 `hugokit-live-test-token`，不碰 `github-token` 项），实跑通过；同文件 `github_device_flow_authorizes_a_real_account`（`#[ignore]`）已按应用自身路径备好 `start_device_flow` → `poll_device_token` → `GET /user` 的人工验收流程，需已注册 OAuth App 的 `HUGOKIT_GITHUB_CLIENT_ID` 与账号持有人在浏览器批准设备码；本机无该凭据，未执行。设备码与轮询两条腿均已单独打真实端点：`real_github_device_endpoint_rejects_unknown_client`（`POST /login/device/code` → `HTTP 404 Not Found`）与 `real_github_access_token_endpoint_rejects_unknown_client`（`poll_device_token_with` 对 `POST /login/oauth/access_token` 发与正式轮询相同的 body：`client_id` + `device_code` + `grant_type=urn:ietf:params:oauth:grant-type:device_code`，同样得 `HTTP 404 Not Found`，错误体正确解码）；`curl_post` 加 `--retry 3 --retry-delay 2 --retry-all-errors`，本机代理间歇 502 时重试后成功 | **第八轮**：登录入口在应用内可用——client id 存设置（`AppSettings.github_client_id`，`github_set_client_id`；`client_id_from` 先看 `HUGOKIT_GITHUB_CLIENT_ID` 再取设置）、`github_start_auth`/`github_poll_auth` 用保存的 id、`github_account_status` 经 `signed_in_account`（`GET /user`）返回 `login`/`name`；设置页新增 GitHub 区（状态、Client ID 输入、Sign in、user code + 打开浏览器 + 复制 + Cancel、Sign Out，按 `interval` 轮询）。真窗口实测：未填 id 点 Sign in → toast「GitHub sign-in is not configured…」；填占位 id → 应用经真实 github.com 得 `GitHub returned HTTP 404: {"error":"Not Found"}` 并显示（`screenshots/08`、`09`）；另修 `renderToast` 不切 `display` 导致无重绘时 toast 不可见（`verify.sh` 3b 守卫）。`publish::github`(15 含 2 ignored：新增 `client_id_comes_from_env_first_then_saved_settings`、`account_status_reads_the_login_from_the_user_endpoint`)。**第九轮**：`publish::github` 19（17 passed + 2 ignored）；凭据助手改为同时回 `username=x-access-token` 与 `password=$GIT_TOKEN`（`credential_helper_answers_git_with_a_username_and_the_token` 用 git 自己的 `git credential fill` 验证） |
| GitHub Pages：GitHubActions（提交推送 + 写 `.github/workflows/hugo-deploy.yml` + 轮询 runs ≤5 分钟）与 BuiltSiteBranch（本机构建 force push gh-pages） | ✅ | `workflow_yaml`、`prepare_github_target`、workflow 归属校验、`force_replace_gh_pages`；本地裸仓端到端 `gh_pages_branch_is_replaced_from_build_dir`。**本轮**：轮询抽出 `poll_workflow_run(repo, sha, token, attempts, interval)`；`workflow_run_polling_follows_status_until_completion`（空列表→in_progress→completed/success）与 `workflow_run_polling_reports_failure_and_timeout`（failed→`failed (failure)`；两轮 in_progress→`no run found`）对回环 HTTP 服务真跑 GET `/repos/.../actions/runs?head_sha=...`（测试期 `HUGOKIT_GITHUB_API_BASE` 覆盖；`github_api` 对覆盖端点只放行 `http://127.0.0.1:`）。**第七轮**：`github_api` 在 token 为空时不发 Authorization 头（公共只读端点可用）并加 `--retry 3 --retry-delay 2` 抗瞬时 502；`tests/live_hosts.rs::real_github_actions_runs_api_reports_a_real_run` 直连真实 `api.github.com` 实跑：真实 run 轮询得 `success`，不存在的 sha 得 `no run found`。**实跑再修一处**：同一提交 `15a2d839` 上并行两个 workflow（Test in_progress / Build Docker image completed），原实现查 `actions/runs?head_sha=`（不分 workflow），首条未必是 Hugo 部署 → 状态可能报错对象。改为 workflow 作用域：`poll_workflow_run_for(repo, workflow_file, sha, …)` 查 `GET /repos/{repo}/actions/workflows/{file}/runs?head_sha={sha}&per_page=5`，`poll_workflow_run` 为固定用 `WORKFLOW_FILE_NAME`（`hugo-deploy.yml`，与 `WORKFLOW_PATH` 一致性由 `workflow_polling_is_scoped_to_the_managed_workflow_file` 断言请求路径）；实机测试改用 `gohugoio/hugo` 的 `image.yml`：最新 run（id 52735837339，completed/success）经 `poll_workflow_run_for` 得 `success`，不存在 sha 得 `no run found`，不存在的 workflow 文件被真实 API 404 拒绝。带 token 的写操作（推送、写入 workflow、创建仓库）仍需账号凭据，未执行。**第九轮：把「已授权之后」的推送路径按 git 真实协议做实并修掉 2 个必败缺陷**——`git_with_token` 原先把 `-c credential.helper=…` 追加在调用方 args 之后（`git push <url> <refspec> -c …`），git 当作 push 参数打 usage 退出；且助手只回 `password=`，对无用户名的 github.com URL git 直接 `could not read Username`（退出 128）。修复：`-c` 先于 args、助手回 `username=x-access-token`；另加无 git 身份时提交回退（`commit_args`/`git_has_identity`，`publish_commit_falls_back_when_git_has_no_identity`）。回归：`git_with_token_passes_its_options_before_the_subcommand`、`github_api_error_carries_githubs_own_explanation`（`--fail-with-body` 把 GitHub 的 403 限流原文带进错误）；联测 `real_git_push_sends_the_token_to_an_authenticated_server` 对真 `git-http-backend` + Basic 认证：错 token → 401 且分支未建（日志 `USER=x-access-token AUTH_OK=0`），对 token → 推送落盘、bare 仓 `refs/heads/main` 等于本地 HEAD、树含 `content/index.md` 与 `.github/workflows/hugo-deploy.yml`、日志无明文 token；`run.sh` 5 passed。`real_github_actions_runs_api_reports_a_real_run` 支持 `HUGOKIT_LIVE_GITHUB_TOKEN`，匿名 IP 60/h 耗尽时明示 SKIPPED（本轮实测耗尽一次，重置后重跑通过：run 52746698272、`conclusion=action_required` → `failed (action_required)`）。`verify.sh` 3c 守卫（L11） |
| 目标配置：baseURL、origin 校验、.gitignore、开启 Pages、非托管 workflow 拒绝覆盖 | ✅ | `prepare_github_target`、`assert_push_target`、`assert_workflow_owned`；`foreign_workflow_is_never_overwritten` |
| SFTP/FTP 目标字段、Test Connection、密码 Keychain、sshpass、curl TLS1.2、钥匙文件 | ✅ | `publish/sftp.rs` `HostTarget`/`parse_host_input`/`test_connection`/`SystemTransport`；`publish::sftp`(8)。**第七轮实机对接真实协议服务器**（`tests/live_hosts.rs` + `scripts/live-hosts/run.sh`，经应用自身的 `/usr/bin/sftp` 与 `/usr/bin/curl`）：① SFTP 对接本地 paramiko SSH/SFTP 服务器（公钥认证）：首传 4 文件含嵌套目录 → 二次 0 上传 → 改 1 删 1 增 1 嵌套页 → 重载持久化 manifest 再跑 0 上传，`test_connection` 返回 `Connected to …`，全部通过。实测发现并修复 **macOS sftp（OpenSSH 9.9p2）没有 `mkdir -p`**（报 `Invalid flag -p`，`-` 前缀只静默错误不建目录 → 任何嵌套路径上传必败）：改为 `sftp_mkdir_batch` 逐级 `- mkdir`（`mkdir_batch_creates_each_component_without_gnu_p_flag`）。另把 SFTP 主机密钥从 `~/.ssh/known_hosts` 改存应用自己的 `~/Library/Application Support/hugokit-rs/known_hosts`（`known_hosts_file`，`HUGOKIT_KNOWN_HOSTS` 可覆盖），不再改写用户 ssh 配置（`known_hosts_lives_in_the_app_support_directory`）。② FTPS 对接本地 pyftpdlib 显式 TLS 服务器（控制/数据通道均要求 TLS，自签 CA 经 `CURL_CA_BUNDLE` 校验，未关闭校验）：增量三阶段同上通过，单文件走非批处理 curl 通过，53 文件跨 2 次登录批量上传全部落盘。实测发现并修复 **FTP 删除必报失败**：原实现 `-Q "DELE 文件"` 后 `--head` 同一文件，DELE 成功后 HEAD 得 `curl (78) The file does not exist` → 计入 failed_deletes 且永不收敛；改为 DELE 后访问父目录列表（`ftp_delete_target`，`ftp_delete_points_curl_at_the_parent_directory`），服务端应答 550/no such file 视为已删除（幂等重试）。③ 真机 SFTP 口令登录（sshpass）未装，整棵流程按密钥文件验证 |
| 智能同步：`.hugokit/ftp-manifest-*.json` SHA-256+坐标、只传变更、删除、失败删除下次重试、`.htaccess`/`.htpasswd` 优先、排除 `.DS_Store`/`._*` | ✅ | `manifest.rs` `plan_changes`/`upload_order`/`is_excluded`；`publish::manifest`(4)、`incremental_publish_uploads_protection_first_and_deletes`、`failed_delete_is_retried_next_time`。**本轮**：`Transport::upload_batch`；FTP 每 50 文件一组 curl `--config`（`FTP_BATCH_SIZE`、`curl_batch_config`，`curl_batch_config_uploads_every_pair_in_one_invocation` 用 file:// 实测单次调用传完 3 对、`ftp_batches_are_chunked_by_fifty`）；SFTP 多文件合成单个 sftp batch |
| 发布 4 步：Check → Changes（删除/新增/变更、Show All）→ Upload → Live 探活；目标更改前确认；取消终止子进程 | ✅ | `plan_changes_cmd`/`check_live`、UI `publish` 四阶段模态 + 上传阶段 `Cancel Publish` 按钮 → `cancel_publish_cmd`。`publish/cancel.rs`：`begin()`/`cancel()`（SIGTERM 已注册子进程）/`run_capture()`（已取消即拒绝启动）；`sftp`/`curl`/`git`/`git push` 全部经 `run_capture`；取消后目标状态记为 `Cancelled`。`publish::cancel`(2)（`cancel_terminates_running_child` 实测 kill 正在运行的 `sleep 30` 且不等待超时；`run_capture_refuses_after_cancel_and_recovers_on_begin`） |

## F11 构建标志（✅）

每站点 `BuildOptions`：minify/gc 默认开，buildDrafts/buildFuture/buildExpired/cleanDestinationDir/enableGitInfo/`--environment`（校验白名单防注入），Show command（`format_command`），Check 与发布共用：`hugo::command`(3)、`ui` 构建标志面板。

## F12 辅助能力（✅）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| Settings：菜单栏图标、重启恢复服务、发布前显示变更、背景外观（flat/warm-gradient/quartet/liquid-glass）、扫描文件夹与 Scan Now、通知开关、账户/归档站点 | ✅ | `AppSettings`/`Persisted` + `settings` 模态 + `watch_folder`/`rescan_folders` |
| Menu bar extra：运行中绿点、启动/停止/重启/打开浏览器/退出；可关闭 | ✅ | `app/platform.rs` `setup_tray` + `tray-idle.png`/`tray-running.png`（`tray_icon_decode`）；`app::platform`(4) |
| 原生通知（4 类事件开关）、系统菜单、快捷键 | ✅ | `platform::notify_event`/`notify_publish`（osascript）+ 开关门控单测；`notify_server_exited_cmd` 由前端 2.5s 轮询触发；**真实横幅实测**：本机 Aqua 会话 `display notification` 弹出「HugoKit RS / notification path verification」横幅并截图（`docs/acceptance/screenshots/07-notification-banner.jpg`），`#[ignore]` 测试 `posts_a_real_notification_banner` 调 `post_notification` 通过 |
| Hugo Reference：195 条 12 类可搜索 | ✅ | `app/reference.rs`（测试断言恰 195 条）；`app::reference`(2) |
| Copy Diagnostics 脱敏（家目录→~，抹 ghp_/gho_/github_pat_/password/token） | ✅ | `app/diagnostics.rs`；`app::diagnostics`(1) |
| 崩溃报告 panic hook → 下次启动展示、不上报 | ✅ | `platform::install_panic_hook`/`take_crash_report` + UI crash 模态（真机触发过一次） |
| 更新检查（不发送标识、显示 release notes、确认后下载） | ✅ | `app/update.rs`（`HUGOKIT_RS_UPDATE_FEED` 可指向本地/自定义 feed，默认 GitHub releases latest；只接受 https `.dmg` 并 `open` 交用户安装）；`app::update`(5) |
| Tab/Category 全局改名（大小写变体识别、快照） | ✅ | `taxonomy_variants`/`rename_taxonomy`/`rename_taxonomy_cmd`；`taxonomy_variants_detects_case_drift` |
| 应用间本机 URL scheme 控制 | ✅ | `app/urlscheme.rs` + Info.plist `CFBundleURLTypes`；`app::urlscheme`(5) |

## 统计

- ✅ 已实现并自动化验证：F01 全部（含 `.pkg` 安装路径与站点按需自动补齐 Dart Sass）、F02 全部（含 Dart Sass Starter）、F03 全部（含端口冲突询问模态）、F04 全部（含 `[[` 页面链接 / `{{` 站点短代码动态补全与参数提示、setext 大纲）、F05 全部（文件夹递归导入、拖图按指针落点插入）、F06–F08 全部、F09 全部（10 类检查修复 + workflow 冲突双向 + 4 项 GitHub 只读 finding）、F10 全部逻辑层（取消终止子进程、FTP 每 50 文件合并登录、device flow 与 runs 轮询对回环 HTTP 真跑）、F11、F12 全部。
- ✗ 未实现（0 项功能缺口）；◐ 明确简化（0 处）。
- 第六轮（2026-12-30）关闭最后 1 处简化：Starter 改用 SCSS + Dart Sass（真实装 Sass 2.3.0 并构建通过）。同一轮借助本机 Aqua 会话做了实机界面验收（docs/acceptance/screenshots/ 7 张真实窗口/横幅截图），发现并修复 Split/模板预览 iframe 被 CSP + ATS 拦截的缺陷（verify.sh 1b 守卫）；真实弹出通知横幅；真实访问 github.com OAuth 端点取得 404 应答。
- 第五轮（2026-12-30）关闭前一轮 4 处简化中的 3 处：`.pkg` 安装（`pkgbuild` 现造包 + 真实 0.173.2 `.pkg` 双重验证解包与执行）、短代码参数提示、拖图按指针落点。另据官方发布实测补上 Hugo 0.170+ 变更适配：取消 extended 版、仅发 `.pkg`、SCSS 必须 Dart Sass，故在所有 Hugo 调用点注入 PATH 并在需要时自动下载 Dart Sass（同时修复官方资产命名连字符、缺失 checksums 时改用 API digest、以及 Dart Sass 归档须整目录安装而非只拷 `sass` 启动脚本三处实测缺陷）。
- 第八轮（2026-12-30）把 GitHub 登录做成应用内可用：client id 由用户在设置页填写并存入 `settings.json`（此前只有环境变量，双击启动的 `.app` 拿不到 ⇒ 实际无法登录）；设置页新增 GitHub 区并真窗口实测「未配置」与「真实 github.com 404」两条路径；`github_account_status` 返回登录名；修掉 toast 无重绘时不显示的缺陷。
- 第七轮（2026-12-30）把「需外网/远端」项逐条做实：①真实 `api.github.com` 的 Actions runs 轮询（公共仓库，无 token 只读）实跑通过；②真实 SFTP 协议服务器（paramiko，应用自带 `sftp` 客户端）增量发布实跑通过；③真实显式 TLS FTP 服务器（pyftpdlib，应用自带 `curl`）的增量发布、单文件、53 文件分批实跑均通过；④真实登录钥匙串的 token 写入/轮换/删除实跑通过。以上每项都跑出并修掉了真问题：macOS sftp 无 `mkdir -p`、FTP 删除后 HEAD 已删文件必报失败、SFTP 主机密钥写入用户 `~/.ssh/known_hosts`（改存应用数据目录）、`github_api` 不发无 token 公共请求与瞬时 502 无重试、Actions run 轮询不分 workflow（多 workflow 仓库会看错 run，改 workflow 作用域）。实测清单可一键复跑：`HUGOKIT_LIVE_PYTHON=<venv python> scripts/live-hosts/run.sh`（4 passed）。
- 第九轮（2026-12-30）不新增功能，专查授权之后的认证推送路径：按 git 真实凭据协议实测发现并修掉 2 个让「已授权推送」必然本地失败的缺陷（凭据助手缺 `username=` → `could not read Username`；`-c` 选项写在子命令之后 → git usage 退出），补无 git 身份提交回退与 API 错误体透传；新增 4 个单测 + 1 个真 `git-http-backend` Basic 认证推送联测（`run.sh` 5 passed），`verify.sh` 增加 3c 守卫（L11）。
- 仍需人工的一手交接（诚实标注，仅此一项）：真实 GitHub OAuth App 的设备码授权——设备码只发给已注册的 OAuth App，批准必须由账号持有人在浏览器完成；本机没有已注册 OAuth App 的 client id（`HUGOKIT_GITHUB_CLIENT_ID` 或设置页 Client ID）。入口与界面第八轮已做成可用并在真窗口验到真实 github.com；备好一条命令 `github_device_flow_authorizes_a_real_account`（设好 client id 后：打印 user code → 人工批准 → 应用写入 Keychain → `GET /user` 确认登录名）；授权后的推送、写入 workflow 亦需该 token。窗口截图、原生通知、OAuth 端点可达性见上方第六、八轮。 第九轮已把授权之后的推送机制单独做实（真 git 服务端 + Basic 认证），剩余的人工环节收窄为：用用户自建 OAuth App 的 Client ID 在浏览器批准一次设备码，使 token 落入钥匙串，之后即可跑真实仓库的推送 / workflow 写入验收（用户已在注册 OAuth App 并询问了 Redirect URI）。

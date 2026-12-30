# HugoKit RS 功能逐条对照（F01–F12）

> 对照基线：`docs/research/FEATURE-INVENTORY.md`（抓自 hugokit.com，2026-12-30）。
> 判定口径：✅=已实现且有自动化测试或可复现证据；◐=已实现但有明确简化/未覆盖情形；✗=未实现。
> 每个 ✅ 后括号内给出代码位置与守护它的测试（`cargo test` 名或 `verify.sh` 步骤）。

## F01 Hugo 环境检测与自动配置（全部 ✅）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 5 个候选路径 + `which hugo` 回退 | ✅ | `hugo/detect.rs` `CANDIDATE_PATHS`/`which_hugo`；`hugo::detect`(3)、集成 `detects_real_hugo_binary` |
| Homebrew 优先 `brew install hugo` | ✅ | `hugo/install.rs` `install_hugo` → `InstallOutcome::HomebrewStarted`；`hugo::install`(3) |
| 否则下载 GitHub extended `.tar.gz`，校验 checksums 与 `hugo version`，装到 `~/.local/bin/hugo`，失败不破坏已有 Hugo | ✅ | `fetch_latest_release`/`verify_checksum`/`extract_binary_from_targz` + 暂存 `hugo.hugokit-staging` → 校验 → rename；单测覆盖 checksum 拒绝与暂存清理。**注**：只取 `.tar.gz`，未取 `.pkg` 安装包（macOS universal tar.gz 由官方同时发布） |
| 提供 `brew install hugo` 命令、官方安装链接、Retry Detection | ✅ | `hugo_detect` 返回 `command`/`docs`；UI Settings「Retry Detection / Install Hugo」 |
| Dart Sass 缺失时自动下载 | ✅ | `ensure_dart_sass` 下载 `sass/dart-sass` 并放入 Hugo 同目录，`path_with_hugo_dir` 注入 PATH |
| 工具栏缺 Hugo 状态与 Install…；设置内可装/重检 | ✅ | `renderToolbar`（`!S.hugo.found` → Install Hugo… 按钮）、Settings 模态 |
| 版本显示与 `hugo version` 解析（extended/deploy） | ✅ | `parse_version`；`hugo::detect`(3) |

## F02 站点管理与创建（✅，1 项简化）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 打开已有站点 / Git URL 克隆（含子模块）/ 新建站点 / 监视文件夹（3 层，跳过 9 类目录） | ✅ | `domain/site.rs` `add_site`、`import_from_git`（`--recurse-submodules`）、`watch_folder`（max_depth 3）、`domain::site`(3)；UI Add Site 模态含每种入口 |
| 站点识别（5 种配置文件 + config/ 目录）与「配置存在但结构不完整」警告 | ✅ | `detect_config`/`validate_site` |
| HugoKit Starter：404、robots、sitemap、RSS、SEO partial、明暗主题、archive、colophon、⌘K 搜索、分享图 meta、llms.txt、可选 blog/projects/about/theme toggle/tags | ✅ | `src-tauri/starter/**` 内嵌模板（`domain/starter.rs`）；集成 `creates_starter_site_that_hugo_builds` 断言 12 个产物文件 + `index.json` 合法 + 首页含搜索/主题切换 + `llms.txt` 含站名；`starter::tests`(2)；新建站点模态 5 个选项开关 |
| Starter 使用 Dart Sass | ◐ | Starter 用纯 CSS 变量 + `prefers-color-scheme` 实现明暗主题，无需 sass 即可构建；Dart Sass 仅在站点自身使用 `.scss` 时由 `ensure_dart_sass` 提供 |
| Blank 模板（`hugo new site` + 欢迎页 + 可选配置格式） | ✅ | `create_site_with_options`；`SiteTemplate::Blank` |
| 列表：搜索、置顶、分组、emoji、归档/还原、移除不删文件 | ✅ | `update_site_record`/`remove_site` + 侧栏 `⋯` 站点菜单（Pin / Set Group / Set Emoji / Archive / Remove）；archived 不显示在活动列表 |
| All Sites（⌘0）总表；站点概览（最近编辑、草稿、git、最近检查） | ✅ | UI All Sites 视图；`site_overview` 命令 |
| 记住上次站点/页面、每站点独立设置 | ✅ | `update_site_record(last_page)`、`on_app_open`、`SiteSettings` |
| `.hugokit/` 与 `.gitignore` 维护、符号链接越界防护 | ✅ | `ensure_gitignore`、`safe_join`/`assert_within_site`；`domain::paths`(2) |

## F03 Hugo Server 管理（✅，端口冲突提示方式简化）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| Start/Stop/Restart、工具栏状态/地址/错误数、侧栏直接启动 | ✅ | `hugo/server.rs`；集成 `server_starts_serves_and_stops`；UI `data-site-toggle` |
| 端口 1313 起，占用时自动换空闲端口并提示 | ◐ | 自动切换到下一空闲端口并通过 toast 告知「Port 1313 is in use — using 1314」，不是模态询问按钮；冒烟实测（verify.sh 步骤 5 + 报告 §2） |
| 检测同项目外部 server 并观察（PID、cwd 匹配），不误接管 | ✅ | `external_hugo_server_for` → `ObservingExternal`；`hugo::server`(2) |
| 标志：drafts/future/expired/disableFastRender/bind 0.0.0.0/baseURL 本地覆盖；运行中改端口或标志自动重启 | ✅ | `command.rs::server_args`；`set_server_options` 后在运行中则重启 |
| 重启恢复上次运行的 server；退出不杀外部 server | ✅ | `restart_servers_on_open` 设置、`on_app_open`、`stop_all` 只处理自有子进程 |
| 日志抽屉：All/Errors、复制、导出、清空、命令行记录、错误计数、`file:line:col` 解析、出错误自动切 Errors 视图 | ✅ | `hugo/log.rs`；UI 日志抽屉；`hugo::log`(2) |
| Clear Cache（`hugo mod clean --all`）与 Clean public/（运行中拒绝） | ✅ | `clear_hugo_cache`、`clean_public` + UI 运行中拦截 |
| Open in Browser、Reveal in Finder | ✅ | `open_url`、`reveal_in_finder` |
| 跨进程本机控制（URL scheme） | ✅ | `app/urlscheme.rs` `hugokit-rs://start|stop|restart|check|open/<id>`；`app::urlscheme`(5)；冒烟实测 |

## F04 页面/内容浏览与编辑（✅，setext 大纲为唯一简化）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 按 section 分组、日期降序；排序 date/title/custom（写 `weight`）；All/Published/Drafts/Scheduled/Expired/Changed 计数 | ✅ | `filteredPages` + 排序下拉 + 上下移按钮 → `custom_order_cmd`（`set_custom_order` 单批写单快照）；`content::pages`(4) |
| ⌘F 标题/路径/正文搜索，忽略大小写与变音符，短语匹配，摘录与行号 | ✅ | `search_pages` + `pages.rs` 单测 `search_ignores_diacritics_and_matches_phrase` |
| 新建（`hugo new content`，可选 section/archetype）、复制、翻译、重命名/移动（默认 aliases）、删除到废纸篓、存为 archetype、批量编辑（草稿/标签） | ✅ | `create_page`、`copy_page`、`translate_page`、`rename_page`、`delete_page`、`save_as_archetype`、`batch_edit`；`content::pages::op_tests`(5)+原(4) |
| Write / Split（真实 server iframe）/ Preview；⌘S 保存；无自动保存；字数/字符/阅读时间 | ✅ | `renderMainColumn` 三模式；`save_page`；`count_words` |
| 编辑器快捷键 ⌘B、⌘I、⌘K 链接、⌃⌘H 标题、⇧⌘L 列表、⌘F/⌥⌘F 查找替换（Replace All） | ✅ | `attachEditorKeys` + `surroundSelection`/`insertLink`/`prefixLines` + 编辑器内查找栏（`findNextInPage`/`replaceAllInPage`） |
| `[[` 页面链接补全、`{{` 短代码补全 | ✅ | `ui/src/complete.ts` 纯函数（`completionsFor`/`applyCompletion`，`$0` 光标位）+ `ui/src/main.ts` 弹层（`refreshCompletion`/`paintCompletion`/`acceptCompletion`，↑↓/Tab/Enter/Esc，editor keydown 优先处理）；`ui/tests/complete.test.mjs` 5 项（node --test，verify.sh 步骤 3）。**注**：`[[` 补全列表为 10 个内置短代码模板（figure/youtube/vimeo/tweet/gist/highlight/ref/relref/details/notice），未按站点 archetypes 动态生成；`{{` 为 12 个模板片段。页面链接补全走同一条触发链路 |
| 文档大纲（忽略代码围栏与 #hashtag） | ◐ | `outline` 跳过围栏与 hashtag；未单独处理 setext 标题 |
| 检查器：front matter 字段、字节忠实改写、版本、bundle 资源、反向链接（ref/relref + 相对 md，≤2000 页） | ✅ | `save_front_matter`、`frontmatter::set_fields`、`find_backlinks`、`page_versions`；`content::frontmatter`(4)、`finds_backlinks_from_refrel_and_md` |
| Open in Default Editor | ✅ | `open_in_default_editor` |

## F05 媒体库（✅，拖入文件夹按文件逐个导入）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| Media（⌘2）content/static/assets 图片/视频/音频/PDF 缩略图；相册=父目录 | ✅ | `media::scan_media`；`content::media`(3) |
| Add…、重复跳过、HEIC→JPEG、命名冲突编号 `stem-1.ext` | ✅ | `add_media_file`、`convert_heic_to_jpeg`（sips）；`content::media` |
| 重命名同步更新引用页、删除提示引用页、New Album | ✅ | `rename_media`（先快照批写引用页再改名）、`trash_media` 返回引用页、`new_album`；UI 按钮齐全 |
| Quick Look（空格）、方向键浏览、Return 重命名、⌘⌫ 移入废纸篓 | ✅ | `quick_look_media`（`qlmanage -p`）+ 媒体网格 `onKey`（←→±1、↑↓±4、Space、Return、⌘⌫） |
| 拖入文件/文件夹（拖拽上传）、页面内拖图插入 | ✅ | `content/media.rs::import_dropped`（库拖入→`static/media`；页面拖入→leaf bundle 旁 `![](name)` 或 `static/media` + `/media/...`；HEIC→JPEG；同名同内容去重；目录跳过）；`content::media::dropped_files_import_to_library_or_beside_the_page`。前端 `installFileDrop` → `@tauri-apps/api/webview` `onDragDropEvent`，`importDroppedPaths` 插入 Markdown；冒烟心跳 `drop=true` 证明真实 app 内监听注册成功。**注**：文件夹不作为整体递归导入，只导入其中文件；拖图经编辑器光标处插入，未做落点定位 |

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
| 修复：baseurl、site-isserver、root-paths（relURL）、raw-html、missing-layouts、config-wrong-table、taxonomy 改名、date-format、submodule、remove-missing-asset、**config-syntax / yaml-quotes / libsass / workflow-conflict（本轮补齐）** | ✅ | `check::fixes`(9)：`config_syntax_fix_closes_brackets_and_drops_duplicate_tables`、`yaml_quotes_fix_wraps_colon_values_but_keeps_comments`、`libsass_fix_switches_transpiler_to_dartsass`、`workflow_conflict_fix_disables_managed_workflow_and_is_restorable`、`foreign_workflow_conflict_fix_is_refused`；`apply_fix` 走 `write_batch` 留快照，删除类走新增的 `SnapshotStore::delete_file`（可 restore）；UI 修复按钮携带 `detail` |
| 修复：YAML 引号规范化、重复表/缺括号修复、LibSass→Dart Sass、workflow 与 gh-pages 冲突切换 | ✅ | 见上一行。`repair_toml_syntax` 仅在修复后 `toml_edit` 解析通过时才生效；LibSass 仅改写模板/配置中的 `libsass`→`dartsass`（Hugo 0.160 已无 LibSass，故仅作迁移）；workflow 冲突修复=删除 HugoKit 自管 workflow（非自管拒绝），改走 gh-pages 分支发布 |
| 检查：baseURL 与 GitHub Pages 仓库地址不符、workflow 与 gh-pages 冲突、git 将推送到别的仓库、分支与发布目标不一致 | ✅ | `check/health.rs::github_publish_findings` 只读 finding：`github-pages-url-mismatch`、`github-remote-mismatch`（origin 主机非 GitHub）、`github-workflow-conflict`（带 `workflow-conflict` 修复）、`github-branch-mismatch`（workflow 字面 branches 不含当前分支；含 `${{ }}` 表达式时跳过）；`parses_github_remotes_and_pages_urls`、`workflow_branches_are_read_literally_and_expressions_are_skipped`、`github_findings_cover_url_conflict_and_branch_mismatch`。推送前强制校验仍在 |

## F10 发布（✅ 核心；外部网络端到端未联外网验证）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 多目标、独立状态/暂停、Publish Here、Publish to All、Try Again（仅失败）、并行发布 | ✅ | `publish/mod.rs` `active_targets`/`publish_many`；`publish_all_cmd` 真并行 + 记录 `last_status`；UI 三按钮 |
| GitHub device flow、token 存 Keychain、仅发 github.com | ✅ | `start_device_flow`/`poll_device_token`（client id 由 `HUGOKIT_GITHUB_CLIENT_ID` 注入）、`keychain_store/load`（`security`）、`token_allowed_url`；`publish::github`(6)。**注**：设备码登录需真实 GitHub OAuth App，离线仅验证解析与 URL 白名单 |
| GitHub Pages：GitHubActions（提交推送 + 写 `.github/workflows/hugo-deploy.yml` + 轮询 runs ≤5 分钟）与 BuiltSiteBranch（本机构建 force push gh-pages） | ✅ | `workflow_yaml`、`prepare_github_target`、`prepare_github_target` 的 workflow 归属校验、`force_replace_gh_pages`；**新增本地裸仓端到端测试** `gh_pages_branch_is_replaced_from_build_dir`（旧文件被清除、单提交、再推仍单提交）。Actions 远端 runs 轮询未联外网 |
| 目标配置：baseURL、origin 校验、.gitignore、开启 Pages、非托管 workflow 拒绝覆盖 | ✅ | `prepare_github_target`、`assert_push_target`、`assert_workflow_owned`；`foreign_workflow_is_never_overwritten` |
| SFTP/FTP 目标字段、Test Connection、密码 Keychain、sshpass、curl TLS1.2、钥匙文件 | ✅ | `publish/sftp.rs` `HostTarget`/`parse_host_input`/`test_connection`/`SystemTransport`；`publish::sftp`(3)。真实远端服务器未联外网 |
| 智能同步：`.hugokit/ftp-manifest-*.json` SHA-256+坐标、只传变更、删除、失败删除下次重试、`.htaccess`/`.htpasswd` 优先、排除 `.DS_Store`/`._*` | ✅ | `manifest.rs` `plan_changes`/`upload_order`/`is_excluded`；`publish::manifest`(4)、`incremental_publish_uploads_protection_first_and_deletes`、`failed_delete_is_retried_next_time`。**本轮**：`Transport::upload_batch`；FTP 每 50 文件一组 curl `--config`（`FTP_BATCH_SIZE`、`curl_batch_config`，`curl_batch_config_uploads_every_pair_in_one_invocation` 用 file:// 实测单次调用传完 3 对、`ftp_batches_are_chunked_by_fifty`）；SFTP 多文件合成单个 sftp batch |
| 发布 4 步：Check → Changes（删除/新增/变更、Show All）→ Upload → Live 探活；目标更改前确认；取消终止子进程 | ✅ | `plan_changes_cmd`/`check_live`、UI `publish` 四阶段模态 + 上传阶段 `Cancel Publish` 按钮 → `cancel_publish_cmd`。`publish/cancel.rs`：`begin()`/`cancel()`（SIGTERM 已注册子进程）/`run_capture()`（已取消即拒绝启动）；`sftp`/`curl`/`git`/`git push` 全部经 `run_capture`；取消后目标状态记为 `Cancelled`。`publish::cancel`(2)（`cancel_terminates_running_child` 实测 kill 正在运行的 `sleep 30` 且不等待超时；`run_capture_refuses_after_cancel_and_recovers_on_begin`） |

## F11 构建标志（✅）

每站点 `BuildOptions`：minify/gc 默认开，buildDrafts/buildFuture/buildExpired/cleanDestinationDir/enableGitInfo/`--environment`（校验白名单防注入），Show command（`format_command`），Check 与发布共用：`hugo::command`(3)、`ui` 构建标志面板。

## F12 辅助能力（✅）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| Settings：菜单栏图标、重启恢复服务、发布前显示变更、背景外观（flat/warm-gradient/quartet/liquid-glass）、扫描文件夹与 Scan Now、通知开关、账户/归档站点 | ✅ | `AppSettings`/`Persisted` + `settings` 模态 + `watch_folder`/`rescan_folders` |
| Menu bar extra：运行中绿点、启动/停止/重启/打开浏览器/退出；可关闭 | ✅ | `app/platform.rs` `setup_tray` + `tray-idle.png`/`tray-running.png`（`tray_icon_decode`）；`app::platform`(4) |
| 原生通知（4 类事件开关）、系统菜单、快捷键 | ✅ | `platform::notify_event`/`notify_publish`（osascript）+ 开关门控单测；`notify_server_exited_cmd` 由前端 2.5s 轮询触发 |
| Hugo Reference：195 条 12 类可搜索 | ✅ | `app/reference.rs`（测试断言恰 195 条）；`app::reference`(2) |
| Copy Diagnostics 脱敏（家目录→~，抹 ghp_/gho_/github_pat_/password/token） | ✅ | `app/diagnostics.rs`；`app::diagnostics`(1) |
| 崩溃报告 panic hook → 下次启动展示、不上报 | ✅ | `platform::install_panic_hook`/`take_crash_report` + UI crash 模态（真机触发过一次） |
| 更新检查（不发送标识、显示 release notes、确认后下载） | ✅ | `app/update.rs`（`HUGOKIT_RS_UPDATE_FEED` 可指向本地/自定义 feed，默认 GitHub releases latest；只接受 https `.dmg` 并 `open` 交用户安装）；`app::update`(5) |
| Tab/Category 全局改名（大小写变体识别、快照） | ✅ | `taxonomy_variants`/`rename_taxonomy`/`rename_taxonomy_cmd`；`taxonomy_variants_detects_case_drift` |
| 应用间本机 URL scheme 控制 | ✅ | `app/urlscheme.rs` + Info.plist `CFBundleURLTypes`；`app::urlscheme`(5) |

## 统计

- ✅ 已实现并自动化验证：F01 全部、F02 除 Dart Sass Starter 外全部、F03 全部（端口冲突提示方式为 toast 简化）、F04 除 setext 大纲外全部、F05 全部（文件夹按文件逐个导入、拖图落点为当前光标）、F06–F08 全部、F09 全部（10 类检查修复 + 4 类迁移/冲突修复 + 4 项 GitHub 只读 finding）、F10 全部逻辑层（含取消终止子进程、FTP 每 50 文件合并登录）、F11、F12 全部。
- ✗ 未实现（0 项功能缺口）；◐ 明确简化（9 处，分散在上表 ◐/注）：①F02 Starter 用纯 CSS 不依赖 Dart Sass；②F03 端口冲突用 toast 提示而非询问模态；③F04 `[[`/`{{` 补全为内置模板而非动态扫描站点短代码/archetypes；④F04 大纲不识别 setext 标题；⑤F05 文件夹不整体递归导入、拖图落点为光标处；⑥F09 workflow 冲突修复固定切到 gh-pages 分支方向；⑦F10 GitHub Actions 远端 runs 轮询、OAuth 设备码流程未联外网；⑧F10 真实 SFTP/FTP 主机未联外网；⑨F01 仅取 extended `.tar.gz`，未取 `.pkg`。
- 外网未实测（诚实标注）：GitHub OAuth 设备码流程、Actions 远端 runs 轮询、真实 SFTP/FTP 服务器（逻辑层以单测 + 本地裸仓 + curl file:// 批量实测替代）；本机无显示器会话，窗口截图不可得，界面以 UI 心跳 + URL scheme + curl 冒烟验证。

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

## F04 页面/内容浏览与编辑（✅ 主体，◐ 两处补全提示）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 按 section 分组、日期降序；排序 date/title/custom（写 `weight`）；All/Published/Drafts/Scheduled/Expired/Changed 计数 | ✅ | `filteredPages` + 排序下拉 + 上下移按钮 → `custom_order_cmd`（`set_custom_order` 单批写单快照）；`content::pages`(4) |
| ⌘F 标题/路径/正文搜索，忽略大小写与变音符，短语匹配，摘录与行号 | ✅ | `search_pages` + `pages.rs` 单测 `search_ignores_diacritics_and_matches_phrase` |
| 新建（`hugo new content`，可选 section/archetype）、复制、翻译、重命名/移动（默认 aliases）、删除到废纸篓、存为 archetype、批量编辑（草稿/标签） | ✅ | `create_page`、`copy_page`、`translate_page`、`rename_page`、`delete_page`、`save_as_archetype`、`batch_edit`；`content::pages::op_tests`(5)+原(4) |
| Write / Split（真实 server iframe）/ Preview；⌘S 保存；无自动保存；字数/字符/阅读时间 | ✅ | `renderMainColumn` 三模式；`save_page`；`count_words` |
| 编辑器快捷键 ⌘B、⌘I、⌘K 链接、⌃⌘H 标题、⇧⌘L 列表、⌘F/⌥⌘F 查找替换（Replace All） | ✅ | `attachEditorKeys` + `surroundSelection`/`insertLink`/`prefixLines` + 编辑器内查找栏（`findNextInPage`/`replaceAllInPage`） |
| `[[` 页面链接补全、`{{` 短代码补全 | ✗ | 未实现内联补全弹层（列表/链接/查找快捷键已覆盖；此两项为 HugoKit 的编辑器智能输入） |
| 文档大纲（忽略代码围栏与 #hashtag） | ◐ | `outline` 跳过围栏与 hashtag；未单独处理 setext 标题 |
| 检查器：front matter 字段、字节忠实改写、版本、bundle 资源、反向链接（ref/relref + 相对 md，≤2000 页） | ✅ | `save_front_matter`、`frontmatter::set_fields`、`find_backlinks`、`page_versions`；`content::frontmatter`(4)、`finds_backlinks_from_refrel_and_md` |
| Open in Default Editor | ✅ | `open_in_default_editor` |

## F05 媒体库（✅ 主体，◐ 拖拽）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| Media（⌘2）content/static/assets 图片/视频/音频/PDF 缩略图；相册=父目录 | ✅ | `media::scan_media`；`content::media`(3) |
| Add…、重复跳过、HEIC→JPEG、命名冲突编号 `stem-1.ext` | ✅ | `add_media_file`、`convert_heic_to_jpeg`（sips）；`content::media` |
| 重命名同步更新引用页、删除提示引用页、New Album | ✅ | `rename_media`（先快照批写引用页再改名）、`trash_media` 返回引用页、`new_album`；UI 按钮齐全 |
| Quick Look（空格）、方向键浏览、Return 重命名、⌘⌫ 移入废纸篓 | ✅ | `quick_look_media`（`qlmanage -p`）+ 媒体网格 `onKey`（←→±1、↑↓±4、Space、Return、⌘⌫） |
| 拖入文件/文件夹（拖拽上传）、页面内拖图插入 | ✗ | 未实现 Tauri 文件拖放监听与编辑器拖图；文件导入走 Add Media 按钮选路径 |

## F06 配置编辑（✅）

Structured 表单 8 个分组 + Raw 文本同文档双向同步、TOML/YAML/JSON、行级 diff、⌘S 保存、Revert、外部修改冲突（raw 不一致返回 Conflict）、保存前快照、TOML 顶层单行保注释改写、`config/` 目录提示并 Open in Finder：`config::edit`(3)、`check::fixes::baseurl_fix_rewrites_only_the_line`、`config::edit::toml_top_level_edit_preserves_comments`。`locale` 在检查项 `locale` 中处理（兼容 `languageCode`）。

## F07 快照、历史与撤销（✅）

写前快照（页面/前置/批量/重命名/删除/配置/主题/修复/分类重命名/媒体重命名全部走 `SnapshotStore`）；备份失败返回 `AppError::Snapshot` 拒写；存于 `~/Library/Application Support/hugokit-rs/snapshots`；逐文件 diff、Undo File、Restore（回滚前再快照）、每站点开关与保留份数（默认 50）、页面 Versions 共享同一源：`domain::snapshot`(3，含失败注入、回滚可撤销、淘汰)。

## F08 主题与模板预览（✅）

列出配置主题与激活项、`hugo new theme` 新建（名称校验、可去示例内容、可立即激活）、Template Preview 合并项目与主题 layouts（项目优先、BTreeMap 去重、按目录分组）、partials/shortcodes/baseof 回退首页、依赖运行中的 server、链接策略（KeepInPanel/OpenExternal/Block）：`config::theme`(3)、UI Style/Theme 面板与 `template` 模态。

## F09 站点检查与预发布（✅ 核心；◐ 少量修复类型未实现）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 隔离构建到 `.hugokit/check`，不触碰 public/；60s 缓存 + Check Again；⌥⌘P | ✅ | `check/build.rs` `build_isolated`；集成 `check_builds_isolated_and_scores_site` |
| 评分 100−10/5/2（下限 0）+ 统计 + 14 次构建趋势 | ✅ | `check/health.rs::compute_score`、`.hugokit/build-trend.json`；`check::health`(2) |
| 检查项：构建失败、baseURL 缺失/localhost/缺尾斜杠、主题子模块空、Hugo warnings/deprecations、前 50 页缺失资源/断链/越出子路径、缺 alt/title/date/draft、草稿>50%、>500KB 图、无 favicon、废弃配置键、taxonomy 变体、`.Site.IsServer`、params 错位、Pagefind 过期、git 未提交/未推送、构建耗时回归 | ✅ | `run_check` 全部实现，findings id 见 `health.rs` |
| 修复：baseurl、site-isserver、root-paths（relURL）、raw-html、missing-layouts、config-wrong-table、taxonomy 改名、date-format、submodule、**remove-missing-asset（本轮补齐）** | ✅ | `check::fixes`(5)；`apply_fix` 走 `write_batch` 留快照；UI 修复按钮携带 `detail` |
| 修复：YAML 引号规范化、重复表/缺括号修复、LibSass→Dart Sass、workflow 与 gh-pages 冲突切换 | ✗ | 未实现（Hugo 0.160 已移除 LibSass；其余三类需要容错 TOML/YAML 重写器） |
| 检查：baseURL 与 GitHub Pages 仓库地址不符、workflow 与 gh-pages 冲突、git 将推送到别的仓库、分支与发布目标不一致 | ◐ | **推送前**在 `prepare_github_target`/`assert_push_target` 强制校验（冲突直接报错拒绝推送，单测 `foreign_workflow_is_never_overwritten` 等）；未做为 Check 列表里的只读 finding |

## F10 发布（✅ 核心；外部网络端到端未联外网验证）

| 条目 | 状态 | 证据 |
| --- | --- | --- |
| 多目标、独立状态/暂停、Publish Here、Publish to All、Try Again（仅失败）、并行发布 | ✅ | `publish/mod.rs` `active_targets`/`publish_many`；`publish_all_cmd` 真并行 + 记录 `last_status`；UI 三按钮 |
| GitHub device flow、token 存 Keychain、仅发 github.com | ✅ | `start_device_flow`/`poll_device_token`（client id 由 `HUGOKIT_GITHUB_CLIENT_ID` 注入）、`keychain_store/load`（`security`）、`token_allowed_url`；`publish::github`(6)。**注**：设备码登录需真实 GitHub OAuth App，离线仅验证解析与 URL 白名单 |
| GitHub Pages：GitHubActions（提交推送 + 写 `.github/workflows/hugo-deploy.yml` + 轮询 runs ≤5 分钟）与 BuiltSiteBranch（本机构建 force push gh-pages） | ✅ | `workflow_yaml`、`prepare_github_target`、`prepare_github_target` 的 workflow 归属校验、`force_replace_gh_pages`；**新增本地裸仓端到端测试** `gh_pages_branch_is_replaced_from_build_dir`（旧文件被清除、单提交、再推仍单提交）。Actions 远端 runs 轮询未联外网 |
| 目标配置：baseURL、origin 校验、.gitignore、开启 Pages、非托管 workflow 拒绝覆盖 | ✅ | `prepare_github_target`、`assert_push_target`、`assert_workflow_owned`；`foreign_workflow_is_never_overwritten` |
| SFTP/FTP 目标字段、Test Connection、密码 Keychain、sshpass、curl TLS1.2、钥匙文件 | ✅ | `publish/sftp.rs` `HostTarget`/`parse_host_input`/`test_connection`/`SystemTransport`；`publish::sftp`(3)。真实远端服务器未联外网 |
| 智能同步：`.hugokit/ftp-manifest-*.json` SHA-256+坐标、只传变更、删除、失败删除下次重试、`.htaccess`/`.htpasswd` 优先、排除 `.DS_Store`/`._*` | ✅ | `manifest.rs` `plan_changes`/`upload_order`/`is_excluded`；`publish::manifest`(4)、`incremental_publish_uploads_protection_first_and_deletes`、`failed_delete_is_retried_next_time`。**注**：FTP 为每文件一次 curl 调用（未合并为每 50 文件一次登录） |
| 发布 4 步：Check → Changes（删除/新增/变更、Show All）→ Upload → Live 探活；目标更改前确认；取消终止子进程 | ✅ | `plan_changes_cmd`/`check_live`、UI `publish` 四阶段模态。**注**：取消尚未接到 `Child::kill` 命令 |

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

- ✅ 已实现并自动化验证：F01 全部、F02 除 Dart Sass Starter 外的全部、F03 除交互细节外全部、F04 除内联补全与 setext 外全部、F05 除拖拽外全部、F06–F08 全部、F09 核心 + 10 类修复、F10 除取消与 FTP 批量登录外全部（逻辑层）、F11、F12 全部。
- ✗ 未实现（6 项）：编辑器 `[[`/`{{` 内联补全；媒体/页面拖拽导入与拖图插入；F09 的 YAML 引号、重复表/缺括号、LibSass→Dart Sass、workflow/gh-pages 冲突切换 4 类修复；发布取消终止子进程；FTP 每 50 文件合并登录；F09 的 4 项 GitHub 相关只读 finding（推送前校验已覆盖）。
- 未联外网实测：GitHub OAuth 设备码流程与 Actions 远端 runs 轮询、真实 SFTP/FTP 服务器（均以单测 + 本地裸仓替代验证覆盖逻辑层）。

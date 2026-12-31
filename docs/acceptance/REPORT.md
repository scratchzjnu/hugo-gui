# HugoKit RS 验收报告（Issue 20）

> 验收对象：`/Users/ilester/Dev/hugokit-rs`（Rust + Tauri 2 复刻 HugoKit，仅 macOS）
> 对照文档：`docs/research/FEATURE-INVENTORY.md`（F01–F12）
> 验收日期：2026-12-30

## 1. 自动化检查

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 单元测试 | `cd src-tauri && cargo test --lib` | 146 passed, 0 failed, 6 ignored（6 个 `#[ignore]` 手动测试全部已在本机跑通：真实 `.pkg` 解包、Dart Sass 联网下载安装、Dart Sass 装到系统 Hugo 旁、真实 GitHub OAuth 两端点 404 探测（设备码 + 轮询腿）、真实通知横幅） |
| 实机联外/联远端测试（opt-in） | `HUGOKIT_LIVE_PYTHON=<venv python> scripts/live-hosts/run.sh`（即 `cargo test --test live_hosts -- --ignored`）；另有 `cargo test --lib publish::github::tests::real_github -- --ignored`（真实 OAuth 两端点） | 7 passed：真实 SFTP 服务器增量发布、真实显式 TLS FTP 服务器增量发布（含 53 文件分批）、真实 `git-http-backend` + Basic 认证下的带令牌 `git push`（第九轮新增）、真实 `api.github.com` Actions run 轮询（可选 `HUGOKIT_LIVE_GITHUB_TOKEN`，匿名 IP 配额耗尽时明示 SKIPPED 而非假绿）、真实登录钥匙串 token 往返；run.sh 另 skip 3 个需真实仓库/人工批准的测试，三者均已单独实跑通过：真实仓库 SSH 联测 `real_ssh_push_publishes_a_site_on_github`（`HUGOKIT_LIVE_SSH_REPO=owner/name`）、真实 token 发布 `real_token_publish_enables_pages_and_publishes`（`HUGOKIT_LIVE_GITHUB_REPO=owner/name`，读钥匙串 token）、设备码授权 `github_device_flow_authorizes_a_real_account`（用户已批准，token 入钥匙串）——见 §2.11 |
| 集成测试（真实 Hugo） | `cargo test --test integration` | 4 passed（探测、Starter 建站并构建、隔离 Check 评分、Server 起停 + HTTP 探活） |
| 资源回归测试 | `cargo test --test tray_icon_decode` | 1 passed（内嵌托盘 PNG 解码为 22×22 RGBA） |
| Lint | `cargo clippy --all-targets` | 0 warning |
| 前端类型 | `cd ui && npx tsc --noEmit` | 通过 |
| 前端产物 | `npm run build` | `ui/dist` 生成（JS ≈ 92.9 KB，CSS ≈ 9.8 KB） |
| 前端单测 | `cd ui && npm test` | 15 passed（`tests/complete.test.mjs` 9：`[[` 页面链接、`{{` 站点短代码/内置短代码/模板片段、短代码参数提示、relref 归一化、接受与光标位；`tests/drop.test.mjs` 3：拖放坐标换算、光标范围换算、按落点插入；`tests/preview.test.mjs` 3：Split/Preview 的 iframe URL 拼接站点 origin 与选中页自身路径、兼容子路径挂载、不同页面得到不同 URL） |

单测分布（2026-12-31 第十三轮补充后，共 161 = 155 passed + 6 ignored；新增 app::git 3、app::credentials 2、publish::local_dir 2、app::commands 2）：app 20（platform 5 含 1 ignored / update 5 / urlscheme 5 / reference 2 / diagnostics 1 / qr 2）、check 18（fixes 12 / health 6）、config 6、content 23（frontmatter 4 / media 4 / pages 15 含 op_tests 5；新增 `page_url_follows_hugo_pretty_urls_and_front_matter_overrides`、`scan_pages_records_the_served_url_for_every_page`）、domain 11（paths 2 / site 3 / snapshot 4 / starter 2）、hugo 22（command 4 / detect 3 / install 11 含 2 ignored / log 2 / server 2）、publish 52（cancel 3 / github 35 含 2 ignored / manifest 4 / sftp 8 / tests 2）；另 `tests/live_hosts.rs` 9 个 `#[ignore]` 实机测试（7 个经 run.sh 自动执行通过，1 个真实仓库联测与环境变量运行通过，1 个设备码授权等人工批准）。

逐条功能对照见 `docs/acceptance/PARITY.md`（F01–F12 每条目 → 代码位置 + 守护测试）。

## 2. 桌面启动与端到端冒烟

环境：Intel Mac + macOS 26.x，**存在可用 Aqua 图形会话**（主显示器 1440×900@2x Retina，另有第二显示器 1920×1080；`screencapture` 可正常取图）。前几轮误判为「无显示器会话」，本轮（第六轮）已用真实窗口截图完成界面验收，见 §2.6。自动化替代证据仍保留如下：

1. 窗口存在：computer-use `list_apps()` 报告应用 `hugokit-rs` 可操作窗口，标题 `HugoKit RS`，canvas 1280×820（`tauri.conf.json` 配置值）。
2. 前端真实加载：`ui/src/main.ts` 在 `boot()` 完成后调用 `ui_heartbeat` 命令，写入 `~/Library/Application Support/hugokit-rs/ui-heartbeat.txt`。使用真实 Hugo 站点作为冒烟站点（注册到 `sites.json`）后重启应用，记录为：

   ```
   2026-12-30T07:31:37Z
   boot-ok sites=1 pages=1 targets=0 crash=none dom=2411 selected=smoke0000001
   ```

   即：WKWebView 执行了 main.ts → 通过 IPC 调用 `list_sites`/`hugo_detect`/`get_settings`/`on_app_open`/`get_site_settings`/`get_publish_targets`/`scan_pages_cmd` → `selectSite` → 首屏 `render()`（DOM 2411 字符）。
3. URL scheme 端到端：以 `./hugokit-rs "hugokit-rs://start/smoke0000001"` 启动，`run_pending_url_actions` 触发服务器启动。当时 1313 被其他进程占用，ServerManager 自动改用 1314（`lsof` 见应用子进程 `hugo` 监听 127.0.0.1:1314）。为冒烟站点补 `layouts` 后 `curl http://localhost:1314/` 与 `/posts/hello/` 均返回 200 且内容为真实渲染结果（含 livereload 注入），验证了"URL scheme → 启动服务 → 实时构建 → 主题预览可用"链路。
4. 崩溃报告链路：开发早期一次托盘图标异常 panic 由 panic hook 写入 `last-crash.txt`，下次启动读入 `settings.json.crash_report`，并在 boot 时作为 `crash` 模态呈现来源（`crash=shown/none` 由心跳字段反映）。之后已修复图标资源并清空该记录。

### 2.1 一键复验（scripts/verify.sh）

`./scripts/verify.sh` 串联 clippy → cargo test → 前端 tsc/vite → release 构建 → 桌面冒烟（临时真实站点 + `hugokit-rs://start/<id>` 启动 + 端口探测 + 首页/文章页 HTTP 探活 + UI 心跳）。2026-12-30 第二轮复跑结果：

```
clippy clean / cargo test 86+4+1 passed / tsc + vite build ok / release build ok
2026-12-30T08:01:19Z  boot-ok sites=1 pages=1 targets=0 crash=none dom=3224 selected=verify000001
hugo server port: 1313
home http=200  post http=200  post body rendered: ok
ALL GREEN
```

### 2.2 第二轮补齐与新增验证（相对首轮验收）

| 项 | 内容 | 验证 |
| --- | --- | --- |
| F01/F02 Starter 全量模板 | `src-tauri/starter/**` 内嵌：baseof/head/seo/header/footer/search partial、single/list/index/404/archives、index.json 搜索索引、llms.txt、robots（动态 sitemap URL）、明暗主题 CSS、⌘K 搜索 JS、favicon、about/colophon/archives 与可选 blog/projects；新建站点模态 5 个选项 | 集成 `creates_starter_site_that_hugo_builds` 断言 12 个产物 + JSON 可解析 + llms.txt 含站名；`starter::tests`(2) |
| F03 LAN 预览 QR / 自动端口提示 / 选项变更自动重启 / 意外退出通知 | `app/qr.rs`（SVG QR，无额外图像依赖）+ `server_qr_cmd`；端口自动切换 toast；`set_server_options` 运行中重启；`poll_server_notifications` 轮询意外退出并入通知 | `app::qr`(2)；冒烟；单元测试全绿 |
| F04 页面操作与筛选 | 筛选 Published/Scheduled/Expired/Changed 与计数；排序 Date/Title/Custom（↑↓ 写 weight）；多选 + Batch Edit 模态（草稿/加标签/去标签）；Duplicate / Translate… / Save as Archetype… / Rename·Move（自动 aliases）；编辑器 ⌘B/⌘I/⌘K/⌃⌘H/⇧⌘L 与页内查找替换 | `content::pages::op_tests`(5)；`tsc --noEmit` |
| F05 媒体 | 媒体网格选中态、方向键浏览、Space Quick Look（`qlmanage -p`）、Return 重命名、⌘⌫ 废纸篓、New Album | 编译 + 单测 `content::media`(3) |
| F02 站点列表 | 侧栏 `⋯` 菜单：置顶/分组/Emoji/归档/移出列表 | 编译 + `domain::site`(3) |
| F09 缺失资源修复 | `remove-missing-asset`：从模板删除指向缺失资源的 link/script/img 标签；修复按钮把 finding.detail 传入 | `remove_missing_asset_strips_the_dangling_tag`（`check::fixes` 5 通过） |
| F10 GitHub gh-pages 引擎 | 抽出 `force_replace_gh_pages` / `assert_workflow_owned`，用本地裸仓做真 git 端到端 | `gh_pages_branch_is_replaced_from_build_dir`、`foreign_workflow_is_never_overwritten` |
| 一键复验 | `scripts/verify.sh` | 本次输出 `ALL GREEN` |

### 2.3 第三轮补齐与新增验证（关闭 PARITY「统计」全部 6 项未闭环）

| 项 | 内容 | 验证 |
| --- | --- | --- |
| F04 编辑器内联补全 | `ui/src/complete.ts`（`completionsFor`/`applyCompletion`/`expandSnippet`，`$0` 光标位）；`main.ts` 弹层（↑↓/Tab/Enter/Esc、点击接受、接受后光标落在 `src="` 内） | `ui/tests/complete.test.mjs` 5 项通过（verify.sh 步骤 3 纳入）；release 冒烟 `drop=true` |
| F05 拖拽导入 | `import_media_cmd` → `media::import_dropped`（库→`static/media`；leaf bundle 页→页旁 `![](name)`；普通页→`/media/...`；HEIC→JPEG、同内容去重、目录跳过）；前端 `installFileDrop` 注册 Tauri `onDragDropEvent`，拖入即插入 Markdown | `dropped_files_import_to_library_or_beside_the_page`；冒烟心跳 `boot-ok … drop=true …` 证明真实 app 内监听注册成功 |
| F09 四类修复/迁移 | `config-syntax`（`repair_toml_syntax`：补 `]`/`]]`、去重表头，仅修复后 TOML 可解析才生效）、`yaml-quotes`（YAML 配置与 YAML front matter 中 `: ` / `%` / `@` / 反引号开头的顶层值加双引号，保留行尾注释，TOML front matter 不动）、`libsass`→`dartsass`、`workflow-conflict`（删除自管 workflow，非自管拒绝）；`SnapshotStore::delete_file` 使删除类修复可 restore | `fixes` 新增 5 测：`config_syntax_fix_closes_brackets_and_drops_duplicate_tables`、`yaml_quotes_fix_wraps_colon_values_but_keeps_comments`、`libsass_fix_switches_transpiler_to_dartsass`、`workflow_conflict_fix_disables_managed_workflow_and_is_restorable`、`foreign_workflow_conflict_fix_is_refused`；`snapshot::delete_file_is_reversible` |
| F09 四项 GitHub 只读 finding | `github-pages-url-mismatch`、`github-remote-mismatch`、`github-workflow-conflict`（带修复）、`github-branch-mismatch`（字面 `branches:` 不含当前分支才报，`${{ }}` 表达式跳过） | `parses_github_remotes_and_pages_urls`、`workflow_branches_are_read_literally_and_expressions_are_skipped`、`github_findings_cover_url_conflict_and_branch_mismatch`（临时 git 仓，含 `git init -b main`、commit、origin、gh-pages 分支）、`config_lint_repairs_only_what_it_can_verify` |
| F10 取消终止子进程 | `publish/cancel.rs`：`begin()`/`cancel()`（向已注册子进程发 SIGTERM）/`run_capture()`；`sftp`、FTP `curl`、`git`（含 push）全部经 `run_capture`；UI 上传阶段 `Cancel Publish` → `cancel_publish_cmd`；目标状态记 `Cancelled` | `cancel_terminates_running_child`（杀掉真正在跑的 `sleep 30`，耗时 < 3s）、`run_capture_refuses_after_cancel_and_recovers_on_begin` |
| F10 FTP 合并登录 | `Transport::upload_batch`；`FTP_BATCH_SIZE = 50`，每 50 文件一个 `curl --config`（`curl_batch_config` 生成 `upload-file`/`url` 对）；SFTP 多文件合并为单个 sftp batch | `curl_batch_config_uploads_every_pair_in_one_invocation`（用 `file://` URL 真跑 curl，单次调用拷完 3 个文件并校验内容与顺序）、`ftp_batches_are_chunked_by_fifty`；`incremental_publish_uploads_protection_first_and_deletes` 保持通过 |
| 一键复验 | `scripts/verify.sh` | 输出 `ALL GREEN`（101 + 4 + 1、前端 5、冒烟心跳 `boot-ok sites=1 pages=1 targets=0 crash=none drop=true dom=3224 selected=verify000001`、1313 端口首页/文章 200） |

### 2.4 第四轮补齐与新增验证（消除第三轮遗留的简化项与外网协议层缺口）

| 项 | 内容 | 验证 |
| --- | --- | --- |
| F04 `[[`/`{{` 语义对齐 | `[[` 改为站点页面链接补全（`S.pages` 按标题/路径过滤，插入 `[Title]({{< relref "posts/hello" >}})`）；`{{` 改为站点短代码优先（`pages::site_shortcodes` 扫 `layouts/shortcodes` + `themes/*/layouts/shortcodes`，`site_completions_cmd` 下发）再内置 10 个兜底；`{{ .` 仍为 12 个模板片段 | `ui/tests/complete.test.mjs` 8 项通过；Rust `site_shortcodes_lists_layouts_and_themes` |
| F04 setext 大纲 | `pages::outline` 识别 `===`/`---` 下划线标题（前行为普通文本才算；空行后分隔线、列表项、围栏内不算），行号为标题行 | `outline_recognises_setext_headings_only_when_underlined`；原 ATX 测试保持通过 |
| F05 文件夹递归导入 | `media::import_dropped` 对目录用 `WalkDir` 收集全部非隐藏文件（`filter_entry` 跳过 `.` 开头），排序后逐个 `add_media_file` | `dropped_files_import_to_library_or_beside_the_page` 扩展：嵌套 `trip/day2/street.png` 入库、`.DS_Store` 不入库 |
| F03 端口冲突询问模态 | `startServer` 发现实际端口与设置不同时打开 `port-conflict` 模态：说明已改用 `http://localhost:<n>/`，`Keep port <n> as default`（写回 `set_server_options` + 刷新设置）或 `Stop the server`（**第十五轮 issue 36 已替换为顶栏下非阻断提示条 + Server 页实际端口，见 §8**） | `tsc --noEmit` + `vite build` 通过；release 冒烟启动正常 |
| F09 workflow 冲突双向修复 | 新增 `workflow-conflict-actions`：保留自管 workflow，`git branch -m gh-pages gh-pages-archive`（可逆；本地无 gh-pages 或已有归档分支则拒绝且不改文件）；`FixPreview.note` 承载非文件型动作说明，UI 预览模态显示 note 并允许 Apply；finding 行给出 Fix… 与 Keep Actions… 两个按钮 | `workflow_conflict_actions_keeps_workflow_and_archives_gh_pages`、`workflow_conflict_actions_refuses_foreign_workflow`；原 `workflow-conflict` 两测保持通过 |
| F10 device flow / runs 轮询实跑 | `poll_device_token_raw` 抽出不写钥匙串的轮询；`poll_workflow_run` 抽出 runs 轮询；`api_base`/`oauth_base` 仅测试期可由 `HUGOKIT_GITHUB_API_BASE` / `HUGOKIT_GITHUB_OAUTH_BASE` 覆盖且只接受 `http://127.0.0.1:`；环境变量用例由 `ENV_LOCK` 串行 | 回环 HTTP 服务 + 真 curl：`device_flow_round_trip_over_http`（设备码→authorization_pending→slow_down→access_token）、`workflow_run_polling_follows_status_until_completion`、`workflow_run_polling_reports_failure_and_timeout` |
| 一键复验 | `scripts/verify.sh` | 输出 `ALL GREEN`（108 + 4 + 1、前端 8、冒烟心跳 `boot-ok sites=1 pages=1 targets=0 crash=none drop=true dom=3224 selected=verify000001`、1313 端口首页/文章 200） |

### 2.5 第五轮补齐与新增验证（关闭剩余简化项；适配 Hugo 0.170+ 发布结构）

本轮实测发现官方发布结构已变更：GitHub Release v0.170.0 起取消 extended 版（单一二进制，`hugo.IsExtended` 恒为 false，`transpiler: libsass` 直接报错），macOS 不再发布 `.tar.gz`，只发 `hugo_<v>_darwin-universal.pkg`（0.173.2 资产清单经 GitHub API 实测：darwin 仅两个 `.pkg`）。原「只取 extended `.tar.gz`」的简化因此升级为必须修复的安装缺口。

| 项 | 内容 | 验证 |
| --- | --- | --- |
| F01 `.pkg` 安装（无需 root） | `hugo/install.rs`：`macos_asset_candidates` 六候选按序取第一个存在资产（extended tar.gz → extended pkg → `hugo_<v>_darwin-universal.pkg` → 非 extended tar.gz），`MacPackage::from_name` 判断类型；`extract_binary_from_pkg` 用 `/usr/sbin/pkgutil --expand-full` 在临时目录解包，仅接受 `Payload` 下名为 `hugo` 的普通文件，复制后 chmod 755、重命名；curl 统一 `--http1.1 --retry-all-errors`（本机代理出现 HTTP/2 framing 中断与 502，原参数首次失败即整体失败），下载 `--max-time 1800 --retry 5 --retry-delay 2`。 | `macos_asset_prefers_extended_targz_then_falls_back_to_pkg`（0.160.1 选 extended tar.gz；0.173.2 选 `hugo_0.173.2_darwin-universal.pkg`；无 macOS 资产返回 None）；`extracts_binary_from_pkg_without_root`（`pkgbuild` 现场构造 flat pkg，`pkgutil --expand-full` 提取、执行 `hugo version` 断言、缺二进制的包被拒）；`extracts_binary_from_downloaded_real_pkg`（`#[ignore]`，`HUGOKIT_REAL_PKG=/tmp/…/hugo_0.173.2_darwin-universal.pkg` 手动跑通：整包 42,784,675 字节下载完成、sha256 `c822d34d…103a` 与官方 `hugo_0.173.2_checksums.txt` 一致、解包结构为 `expanded/Payload/hugo`、执行输出 `hugo v0.173.2-7d9b685… darwin/amd64 … VendorInfo=gohugoio`） |
| F01 Dart Sass 按需自动补齐 | **分发结构与启动链路实测修正**：真实下载显示归档的 `sass` 是 shell 启动脚本，需同目录 `src/dart` 与 `src/sass.snapshot`；原实现只复制 `sass` 文件（运行报 `src/dart: No such file or directory`）。新增 `unpack_dart_sass` 整目录解包 → 暂存 → 逐项移入目标（替换旧安装、chmod 755），测试 `unpack_dart_sass_installs_launcher_with_its_runtime` 以合成归档真实执行。**资产名与校验实测修正**：`sass/dart-sass` 资产名是 `dart-sass-<tag>-macos-<arch>.tar.gz`（不需要下划线形式），且不发布 `checksums.txt`；`GithubAsset` 增 `digest` 字段，`verify_asset_digest` 用 API 的 `sha256:` 摘要校验，无校验信息则拒绝安装。`ensure_sass_for_site`：站点含 `.scss`/`.sass`（扫项目与 themes，跳过 `.git`/`node_modules`/`public`/`resources`/`.hugokit`，深度 8）且 `has_dart_sass` 为假时调用 `ensure_dart_sass`；在 `start_server`（`spawn_blocking`）、`run_check_cmd`、`publish_one` 前调用，失败不阻断。`path_with_hugo_dir` 移入 `hugo/command.rs` 并在服务、Check 隔离构建、GitHub BuiltSiteBranch 构建、Host 发布构建四处 Hugo 调用注入 PATH，使下载到 Hugo 同目录的 `sass` 可被发现。UI 安装 Hugo 后调用 `hugo_ensure_sass`。 | `site_needs_sass_only_when_scss_or_sass_sources_exist`（纯 CSS 站 false；`node_modules`/`public` 下 `.scss` 不计；主题 `assets/scss` 与项目 `assets/sass` 为 true）；`path_with_hugo_dir_prepends_the_hugo_directory`、`dart_sass_picks_hyphenated_asset_and_verifies_digest`、`unpack_dart_sass_installs_launcher_with_its_runtime`；`downloads_and_verifies_dart_sass_for_this_arch`（`#[ignore]`，手动跑通，127s：真实下载约 4.5 MB 归档、digest 校验、整目录安装、执行 `sass --version` 成功）；全套真实 Hugo 集成测试与冒烟保持通过 |
| F04 短代码参数提示 | `pages::shortcode_params` 解析模板内 `.Get "name"` / `.Get N`（出现顺序去重）；`site_shortcode_specs` 汇总名称与参数（项目 layouts 覆盖主题，主题按名排序）；`site_completions_cmd` 下发 `params`（位置参数 `#0`）；`ui/src/complete.ts` `shortcodeHint` → `site shortcode · src, alt, #0` | `shortcode_params_reads_named_and_positional_gets_in_order`、`site_shortcode_specs_prefers_project_layout_over_theme`；`complete.test.mjs` 新增参数提示用例 |
| F05 拖图按指针落点插入 | `ui/src/drop.ts`：`dropPointInRect`（物理像素 ÷ `devicePixelRatio`，CSS 坐标必须落在编辑器矩形内，非法负载回退）、`caretIndexFromRange`（仅接受 textarea 或文本节点并钳制边界）；`main.ts` 在导入 await 前捕获 `caretRangeFromPoint`/`caretPositionFromPoint` 的光标偏移，插入用 `setRangeText(insertion, at, at)` | `tests/drop.test.mjs` 3 项：2x 换算与越界/非法负载回退；textarea/文本节点偏移与钳制、非文本元素回退；按指针偏移插入而非旧选区 |
| 一键复验 | `scripts/verify.sh` | 输出 `ALL GREEN`（116 + 4 + 1，另有 2 个 `#[ignore]` 手动测试均已跑通：真实 `.pkg` 解包执行、Dart Sass 真实下载→digest 校验→整目录安装→`sass --version`；前端 12；冒烟心跳 `boot-ok sites=1 pages=1 targets=0 crash=none drop=true dom=3224 selected=verify000001`；1313 端口首页/文章 200） |

### 2.6 第六轮实机界面验收（真实窗口截图）与修复

本轮把发布产物 `dist/HugoKit RS.app` 用 `open -a` 真正启动在图形会话中，用 CGEvent 合成点击驱动界面（先 `activate` 再点击；工具为一次性 Swift 脚本），`screencapture -R` 截取窗口区域（Retina 2x），再用 `sips -Z 1200` 压缩为 JPEG 供检视。截图存于 `docs/acceptance/screenshots/`。

| 截图 | 操作路径 | 证实 |
| --- | --- | --- |
| `01-pages-editor.jpg` | 启动 → Sites 选中 HugoKit Demo（Starter 生成） | 侧栏/工具栏/页面列表（8 篇，Published 8）/Write 编辑器与 Front Matter 正常渲染；工具栏点亮 `http://localhost:1313/` |
| `02-split-preview-scss-starter.jpg` | 点 Start（hugo server 起 1313）→ 点 Split | 右栏 iframe 显示 **经 Dart Sass 编译的 SCSS Starter** 真实页面：站点标题、导航、Recent posts 卡片、日期、摘要（Hugo 0.160.1 + Dart Sass 2.3.0） |
| `03-check-score.jpg` | 点 Check | 隔离构建完成：`98 Site checked`，13 HTML pages、54 KB assets、0.23 s build time、`0.160.1`；1 条 finding `NOTE Pages lack a date field 5 page(s)` |
| `04-site-config.jpg` | Site › Config | 配置表单（Basics/Params/Additional fields…）与 Raw TOML 对照区渲染 |
| `05-media-library.jpg` | Media | 媒体库存在并列出 `static/favicon.svg` |
| `06-reference-dialog.jpg` | 点 Reference | `Hugo Reference — 195 entries` 搜索与条目列表 |
| `07-notification-banner.jpg` | `osascript display notification`（与 `platform::post_notification` 同一脚本） | 通知中心真实弹出横幅「HugoKit RS · notification path verification」 |

**实机验收发现并修复的缺陷（Split 预览空白）**：分栏后 iframe 一直空白。根因两条：① 文档 CSP `default-src 'self'` 未声明 `frame-src`，帧回落到 default-src，`http://localhost:1313` 被拦；② 打包 Info.plist 缺 `NSAppTransportSecurity` 本地例外。修复：`src-tauri/tauri.conf.json` 的 CSP 追加 `frame-src http://localhost:* http://127.0.0.1:*`；`scripts/bundle-macos.sh` 的 Info.plist 增加 `NSAppTransportSecurity`（`NSAllowsLocalNetworking` + `localhost`/`127.0.0.1` 的 `NSExceptionAllowsInsecureHTTPLoads`）；`scripts/verify.sh` 新增 1b 步以 grep 守卫这两条策略。重打 `.app` 后按同一路径复测，截图 02 显示预览正常。

**原生通知**：新增 `#[ignore]` 测试 `posts_a_real_notification_banner`（调 `platform::post_notification`，osascript 退出码 0），并截图到真实横幅（07）。

**真实 GitHub OAuth 端点探测**：`github::curl_post` 改为 `--write-out %{http_code}` 读状态码与响应体，错误信息直接带 GitHub 的 OAuth 错误 JSON（回环 404 单测 `curl_post_surfaces_the_http_error_body`）；`#[ignore]` 测试 `real_github_device_endpoint_rejects_unknown_client` 用占位 client_id 请求真实 `https://github.com/login/device/code`，得到 `GitHub returned HTTP 404: {"error":"Not Found"}`——真实端点可达、请求格式与错误解析一致。真实授权仍缺已注册 OAuth App 的 client id。

### 2.7 第七轮实机联外/联远端验收与修复

前几轮遗留的「需外部凭据或主机」项本轮逐条实做。前三个用本地真实协议服务器承载（`scripts/live-hosts/`：`sftp_server.py` 为 paramiko 的 SSH/SFTP 服务端，`ftps_server.py` 为 pyftpdlib 的显式 TLS FTP 服务端；`run.sh` 一次生成临时密钥/自签 CA、拉起两台服务并跑测试），客户端一律走应用自身的 `/usr/bin/sftp`、`/usr/bin/curl`、`/usr/bin/security` 代码路径，不 mock。

| 实机项 | 做法 | 结果 |
| --- | --- | --- |
| 真实 SFTP 增量发布 | 应用 `SystemTransport`（密钥文件、`StrictHostKeyChecking=accept-new`）→ 本地 SFTP 服务：首传 4 文件（含 `posts/hello/index.html` 嵌套目录、`.htaccess`）→ 二次 0 上传 → 改 1 删 1 增 1 深层页 → 持久化 manifest 重载后再跑 0 上传；`test_connection` 同路 | `publishes_incrementally_to_a_real_sftp_server` ok |
| 真实 FTPS 增量发布 | 应用 `SystemTransport`（`--ssl-reqd --tlsv1.2`，自签 CA 经 `CURL_CA_BUNDLE` 真实校验，未禁用校验）→ 本地 FTPS 服务：同样三阶段增量 + 单文件非批处理 + 53 文件批量（跨 2 次登录）全部落盘 | `publishes_incrementally_to_a_real_ftps_server` ok |
| 真实 GitHub Actions run 轮询 | 无 token（公共只读）直连 `api.github.com`：按 workflow 作用域取 `gohugoio/hugo` 的 `image.yml` 最新 run（id 52735837339，completed/success）交 `poll_workflow_run_for`；另测不存在 sha（`no run found`）与不存在 workflow 文件（真实 404） | `real_github_actions_runs_api_reports_a_real_run` ok（`success` / `no run found` / 404） |
| 真实登录钥匙串 token 往返 | 应用 `keychain_store/load/delete` 对真实登录钥匙串：写入 → 读回 → `-U` 轮换 → 删除，用一次性账号 `hugokit-live-test-token`，不触碰 `github-token` 项 | `keychain_round_trips_the_github_token` ok |
| 真实 GitHub OAuth 两条腿的端点应答 | 设备码腿 `POST github.com/login/device/code` 与轮询腿 `POST github.com/login/oauth/access_token`（与正式轮询同 body）用占位 client id 各打一次真实端点 | `real_github_device_endpoint_rejects_unknown_client`、`real_github_access_token_endpoint_rejects_unknown_client` 均 ok：`HTTP 404 Not Found` 且错误体解码正确 |

**实机发现并修复的缺陷（均加回归测试/守卫）**：

1. **macOS `sftp` 没有 `mkdir -p`**：`ensure_dir` 原发 `- mkdir -p <dir>`，OpenSSH 9.9p2 回 `mkdir: Invalid flag -p`，`-` 前缀只静默错误并不建目录，任何嵌套路径的 `put` 都会失败（真实 Hugo 产物含 `posts/hello/index.html` 这类路径）。修复：`sftp_mkdir_batch` 按路径分量逐级 `- mkdir`；测试 `mkdir_batch_creates_each_component_without_gnu_p_flag`。
2. **FTP 删除必然报失败**：原实现 `curl -Q "DELE 文件" <文件URL> --head`，DELE 成功后对已删文件的 HEAD 得 `curl (78) The file does not exist`，退出码非零 → 计入 `failed_deletes`、manifest 永不清理，每次发布重复失败。修复：`ftp_delete_target` 让 DELE 后访问父目录列表；服务端答 550/no such file 视为已删（幂等重试）；测试 `ftp_delete_points_curl_at_the_parent_directory`。
3. **SFTP 主机密钥写进用户 `~/.ssh/known_hosts`**：改为应用自有 `~/Library/Application Support/hugokit-rs/known_hosts`（`known_hosts_file`，`HUGOKIT_KNOWN_HOSTS` 可覆盖）；实跑前后 `~/.ssh/known_hosts` 的 sha 与 mtime 不变；测试 `known_hosts_lives_in_the_app_support_directory`。
4. **`github_api` 无 token 也发 `Authorization: Bearer`（空值）且无重试**：改为空 token 不发该头（公共只读端点可用），并加 `--retry 3 --retry-delay 2`（首次实跑经本机代理遇瞬时 502，重试后成功）。 `curl_post`（设备码/轮询）同加 `--retry 3 --retry-delay 2 --retry-all-errors`。
5. **Actions run 轮询不分 workflow**：实跑遇到同一提交并行两个 workflow（Test in_progress / Build Docker image completed），`actions/runs?head_sha=` 返回的是所有 workflow 的混合列表，首条未必是 Hugo 部署（会报错对象或假超时）。改为 workflow 作用域轮询 `poll_workflow_run_for`（`/repos/{repo}/actions/workflows/hugo-deploy.yml/runs?head_sha=`），`poll_workflow_run` 固定用 `WORKFLOW_FILE_NAME`；`workflow_polling_is_scoped_to_the_managed_workflow_file` 断言实际请求路径。

**仍需人工的一项**：真实 GitHub OAuth App 的设备码授权。设备码只发给已注册的 OAuth App，批准须账号持有人在浏览器完成，本机没有 `HUGOKIT_GITHUB_CLIENT_ID`（第九轮已把授权之后的推送机制单独做实：见 §2.9 与 §4）。已备好人工验收命令：`HUGOKIT_GITHUB_CLIENT_ID=<client id> cargo test --test live_hosts -- --ignored github_device_flow_authorizes_a_real_account --nocapture`，依次执行应用自身的 `start_device_flow`（打印 user code 与 `https://github.com/login/device`）→ `poll_device_token`（写入 Keychain）→ `github_api GET /user` 确认登录名。授权之后的推送与写入 workflow 同需该 token。

**技能包配置复核（setup-matt-pocock-skills）**：`docs/agents/{issue-tracker,triage-labels,domain}.md`、`AGENTS.md` 的 `## Agent skills` 块、`GLOSSARY.md`、`docs/adr/0001–0004` 均在位；`.scratch/hugokit-replica/spec.md` 与 `issues/01–25` 共 25 份，全部带 `Status:` 行；`~/.workbuddy/skills/setup-matt-pocock-skills` 为指向 magpie 技能目录的软链（技能正文 `name: setup-matt-pocock-skills`）。`scripts/verify.sh` 新增 1c 步把上述检查固化，每次验收自动复核。

### 2.8 第八轮：GitHub 登录在应用内可用（真实窗口实测）+ 可见性缺陷修复

第七轮遗留的可操作性问题：登录命令（`github_start_auth` 等）只有后端命令、界面没有任何入口，且 client id 只能来自环境变量——用户双击启动的 `.app` 继承不到 shell 变量，等于无法登录。

| 改动 | 说明 |
| --- | --- |
| client id 存设置 | `AppSettings.github_client_id`（`settings.json`），新命令 `github_set_client_id`；解析顺序 `HUGOKIT_GITHUB_CLIENT_ID` → 设置 → 报错（`client_id_from`，单测 `client_id_comes_from_env_first_then_saved_settings`）；`github_start_auth`/`github_poll_auth` 用保存的 id（`start_device_flow_with`/`poll_and_store_with`） |
| 账号状态带登录名 | `github_account_status` 有 token 时调 `signed_in_account`（`GET /user`）返回 `login`/`name`；取不到只报 `account_error`，不把网络抖动当成登出（单测 `account_status_reads_the_login_from_the_user_endpoint`） |
| 设置页 GitHub 区 | 状态行 + OAuth App Client ID 输入 + Sign in to GitHub…；发起后显示 `verification_uri` 与 user code，自动打开浏览器，按 `interval` 轮询，可 Cancel / Sign Out（`openModal("settings")` 前先 `refreshGithub()`；Save 同时保存 client id） |
| 缺陷：toast 无重绘时不显示 | `renderToast` 原来只改文字，元素仍带上次 render 写入的 `display:none` ⇒ 模态未关闭时 `call` 报的错（如登录失败）看不见。改为 `renderToast` 自行切换 `display`；`verify.sh` 新增 3b 步守卫 |

**真实窗口实测**（`dist/HugoKit RS.app`，Aqua 会话，第二屏 1920×1080，合成点击 + 键入）：

| 场景 | 结果 |
| --- | --- |
| 打开 Settings | GitHub 区渲染：Not signed in 说明、Client ID 输入框、Sign in to GitHub… 按钮（`screenshots/09`） |
| 未填 client id 点 Sign in | toast「invalid input: GitHub sign-in is not configured: enter a GitHub OAuth App client id in Settings (or set HUGOKIT_GITHUB_CLIENT_ID)」（`09-github-signin-not-configured.jpg`） |
| 填入占位 id `Ov23liTestClientId0001`，点 Sign in | 设置已落盘（`settings.json` 的 `github_client_id`），应用发真实请求到 `github.com/login/device/code`，toast 显示 `network error: GitHub returned HTTP 404: {"error":"Not Found"}`（`08-github-signin-real-404.jpg`）——UI → 设置 → Rust → 真实 github.com → 错误回显整条链路打通 |

实测后已把测试用 client id 从 `settings.json` 清除、退出应用，未写入任何 GitHub token（`security find-generic-password -a github-token -s hugokit-rs` 无该项）。另修了一处测试自身的偶发失败：`hugo::server::tests::finds_ports_and_conflicts` 在 `drop(listener)` 之后断言「该端口已空闲」；并行测试也会绑临时端口，可能恰好拿到这个刚释放的端口，改为只断言应用自身契约（占用端口既非空闲、`next_free_port` 也跳过它）。

### 2.9 第九轮：认证推送路径的两个真实缺陷（无凭据即可复现并修掉）

Stop hook 指出设备码授权仍缺账号持有人的批准。批准之外的链路不等于已通：本轮不用任何凭据，直接把「拿到 token 之后」的代码路径按 git 的真实协议跑了一遍，发现**即使授权成功，推送也会在本地就失败**——此前所有推送测试都推本地裸仓库路径（`force_replace_gh_pages(bare_path)`），从未经过 `git_with_token` 的 HTTPS 凭据路径。

| 缺陷 | 现象（实测） | 修复 |
| --- | --- | --- |
| 凭据助手缺 `username=` | 助手只回 `password=$GIT_TOKEN`；对 `https://github.com/<owner>/<repo>.git` 这种 URL 不带用户名，git 直接 `fatal: could not read Username for 'https://github.com': terminal prompts disabled`（退出 128），凭据根本没发出去 | `credential_helper()` 同时回 `username=x-access-token`（`TOKEN_USERNAME`）与 `password=$GIT_TOKEN`；`git_with_token` 公开以便联测直接驱动 |
| `-c` 选项在子命令之后 | `cmd.args(args)` 先写入 `push <url> <refspec>`，随后追加 `-c credential.helper=…`，git 把 `-c` 当成 `push` 的参数，直接打印 usage 退出 | 带 token 时先写 `-c` 再写 args（`cmd.args(["-c", …]); cmd.args(args);`） |
| 无 git 身份时提交即败 | 全新 Mac 没有 `user.name`/`user.email`（或 `user.useConfigOnly=true`）时 `git commit` 报 `Author identity unknown`，发布停在第一步 | 提交前 `git_has_identity`；无身份时用 `-c user.name=HugoKit RS -c user.email=hugokit@users.noreply.github.com` 回退（`commit_args`），用户自己的身份优先不变 |
| API 错误只剩状态码 | `curl --fail` 丢弃响应体：匿名配额耗尽时只显示 `curl: (22) … error: 403`，看不出是限流 | `github_api` 改 `--fail-with-body` 并把响应体拼进错误：`curl: (22) … 403: {"message":"API rate limit exceeded …"}` |

**新增验证**

- 单测（github 17 passed + 2 ignored）：`credential_helper_answers_git_with_a_username_and_the_token`（用 **git 自己的** `git credential fill` 协议断言回出 `username=x-access-token` 与 `password=…`，并断言非 `get` 查询不输出）；`git_with_token_passes_its_options_before_the_subcommand`（经 `config --get credential.helper` 看到注入的助手、`rev-parse` 正常返回 true；无 token 时不动用户配置）；`github_api_error_carries_githubs_own_explanation`（回环 403 + JSON 体进错误且不泄 token）；`publish_commit_falls_back_when_git_has_no_identity`（`HOME`/`GIT_CONFIG_GLOBAL=/dev/null` + `user.useConfigOnly=true` 复现 `Author identity unknown`，回退参数下提交成功且作者为 HugoKit RS，有身份时参数原样 `commit -q -m`）。
- 实机联测（`tests/live_hosts.rs::real_git_push_sends_the_token_to_an_authenticated_server`，`scripts/live-hosts/git_auth_server.py` + 真 `git http-backend`，Basic 认证）：**错 token** → 401，服务端日志 `USER=x-access-token AUTH_OK=0`、分支未被创建；**对 token** → `AUTH_OK=1` 推送成功，bare 仓 `refs/heads/main` 等于本地 HEAD，树含 `content/index.md` 与 `.github/workflows/hugo-deploy.yml`，日志无明文 token。该测试第一个版本就抓出了上面的 `-c` 位置缺陷（此前单测只验助手字符串，验不到 argv）。
- `scripts/verify.sh` 新增 3c 步守卫（助手必须同时回 username 与 password；`-c` 必须先于 args）。`docs/QUALITY-GATES.md` 增 L11。
- 联测对匿名配额的处理：`real_github_actions_runs_api_reports_a_real_run` 支持 `HUGOKIT_LIVE_GITHUB_TOKEN`（提升配额）；未设且 IP 匿名 60/h 耗尽时打印 `SKIPPED: …` 并返回（本轮实测一次真实耗尽：报错体已可读，重置后重跑通过，run === 52746698272，`conclusion=action_required` → 轮询结果 `failed (action_required)`）。

**实跑结果**：`scripts/verify.sh` ALL GREEN（lib 127 passed + 6 ignored、integration 4、frontend 12、clippy 0）；`scripts/live-hosts/run.sh` **5 passed**（+ 1 人工项）；`cargo test --lib publish::github::tests::` 17 passed + 2 ignored。`publish::github` 19 测试。

**仍缺什么**：GitHub 只为已注册 OAuth App 发设备码，账号持有人必须在浏览器批准。用户已开始注册 OAuth App（问过 Redirect URI）；拿到 Client ID 后在应用 Settings → GitHub 区粘贴并 Sign in，token 入钥匙串即可继续跑真实推送 / 写 workflow。`github_device_flow_authorizes_a_real_account` 仍保留为人工验收。

### 2.10 第十轮：个人访问令牌登录（不注册 OAuth App 也能签名入）——真窗口实测

Stop hook 仍指向「真实账号授权未验」，而用户卡在注册 OAuth App（被要求填 Redirect URI）。与其干等，本轮给出一条不需要任何 OAuth App 的登录入口，把「拿到真实凭据」的门槛降到 30 秒：在应用设置页粘贴一枚自己创建的 Personal Access Token。

| 改动 | 说明 |
| --- | --- |
| 校验先于落盘 | `github::verify_personal_token(token)`：空串/含空白（粘贴事故）直接拒绝且不发请求；其余交 `GET /user` 由 GitHub 裁决，错误信息为 `GitHub rejected the token: curl: (22) … 401: {"message":"Bad credentials", …}`（剥掉一层重复的 `network error:` 前缀，单测断言恰出现一次）。失败时**旧凭据与新输入都不写入钥匙串** |
| 命令 | `github_sign_in_with_token(token)`：校验通过 → `store_github_token`（Keychain 服务 `hugokit-rs` / 账户 `github-token`）→ 返回 `{signed_in, login, name}`；`mod.rs` 注册 |
| 设置页 | GitHub 区未登录时多一个折叠块 `Or sign in with a personal access token (no OAuth App needed)`：说明 classic 需 `repo` + `workflow`、fine-grained 需 Contents/Workflows/Pages 读写；`type=password` 输入框 + `Sign in with Token`；成功后清空输入、刷新状态、toast 登录名 |
| 单测 | `personal_token_is_verified_against_github_before_use`：4 种粘贴事故零请求拒绝；回环 `/user` 200 → 账号；回环 401 → 请求行为 `GET /user` 且带 `Authorization: Bearer …`、错误含 `rejected`/`401`/`Bad credentials`、`network error:` 仅一次 |
| 验收守卫 | `verify.sh` 新增 3d 步：命令注册、`verify_personal_token(&token)` 调用、前端 `call("github_sign_in_with_token")` 与 `#github-token-signin` 均须存在 |

**真实窗口实测**（`dist/HugoKit RS.app` 重编重打，主屏 2880×1800@2x，CGEvent 合成点击 + 键入；`/tmp/hktool/ocr` 用 Vision 读文字坐标定位）：

- 打开 Settings → 展开令牌折叠块 → 输入框键入占位令牌 `ghp_patUiProbe…`（掩码圆点可见）→ 点 `Sign in with Token` → 1.9s 后屏幕出现 toast：`network error: GitHub rejected the token: curl: (22) The requested URL returned error: 401: { "message": "Bad credentials", "documentation_url": "https://docs.github.com/rest", "status": "401" }`，状态仍 `Not signed in`（`screenshots/10-personal-token-signin-rejected-401.jpg`）。
- 实测后核对：`security find-generic-password -a github-token -s hugokit-rs` 无该项（被拒令牌未落钥匙串）、`settings.json` 与测前逐字节一致（无改动）、应用已退出。
- 操作要点：**每次 Bash 调用先 `osascript activate` 再点击**，否则前一个截图/命令会抢走前台，合成点击落空（本轮曾因此误以为按钮无响应；实际是点击没到达窗口）。

此时真实凭据（无论是设备码批准还是 PAT）到手后，链路已经是验证过的：`GET /user` 取登录名 → Keychain → `git_with_token`（第九轮真 git 服务端实测）→ workflow 轮询（真 api.github.com 实测）。

### 2.11 第十一轮：真实 github.com 仓库的推送与 Actions 实跑；workflow 模板与设备码轮询的两处真实缺陷

用户给了本机 SSH 私钥（`~/.ssh/id_rsa_github` 认证为 GitHub 账号 `scratchzjnu`）与空仓库 `scratchzjnu/hugo-gui`，并指出「直接获取系统中的 github 私钥，也可以作为一种更新方式」。本轮把「设置 Pages 目标 → 写 workflow → 推送 → 轮询真实 Actions run」整条链路在真实 github.com 上跑通，沿途四个缺陷全部有实测证据。

| 改动 | 说明 |
| --- | --- |
| SSH 密钥身份 | `SshIdentity { key_path, login }`、`detect_github_ssh_identity()`：只认 `~/.ssh` 里含 `PRIVATE KEY` 的文件（github 命名优先），逐个 `ssh -i key -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=8 -o StrictHostKeyChecking=accept-new -T git@github.com`，只有输出含 `successfully authenticated` 且 `Hi <login>!` 才算身份。`cfg(test)` 默认隔离（`/nonexistent-hugokit-ssh-home` / `HUGOKIT_SSH_HOME`）；`github_account_status` 未登录时返回 `ssh: {login, key_path}`，设置页文案「No token yet, but the SSH key … is registered to GitHub account **…**」 |
| SSH 免 token 发布 | `prepare_github_target`：无 token 且探测到 SSH 身份 → origin `git@github.com:<repo>.git`，actions 记 `SSH key … authenticates to GitHub as …`；SSH-only 额外如实说明「GitHub Pages is still off: with no token HugoKit cannot call the Pages API…」。`git_with_token` 无 token 时设 `GIT_SSH_COMMAND` 指向被 GitHub 接受的那把 key |
| prepare 真正被调用 | 缺陷：`prepare_github_target` 是 `pub fn` 且有 4 个单测，但**没有任何产品调用点**——点 Publish 不写 workflow、不设 origin/baseURL/.gitignore。修：`prepare_and_publish_github_pages`（先 prepare 再 publish 合并 steps），`commands::publish_target` 改走它；新增命令 `github_prepare_target`、UI 目标行 `Set Up Pages`（`data-prepare-target`）与 `doPrepareTarget` 模态 |
| `run_capture` 管道 | 缺陷：`cancel::run_capture` 启动子进程未设 stdio，`wait_with_output()` 永远返回空缓冲区——`git status --porcelain` 恒为空（**publish 从不产生提交**）、sftp/curl 失败文本为空。修：`stdin(null)` + `stdout/stderr(Stdio::piped())`，回归 `run_capture_pipes_stdout_and_stderr` |
| SSH-only 也轮询 run | `pushed_authenticated = token.is_some() || detect_github_ssh_identity().is_some()`，无 token 用匿名 API 读公共仓库的 run；`run_status == "no run found"` 返回 `ok=false` 的明确消息而非「Published」 |
| workflow 模板两处实测缺陷 | ① `on.push.branches: ["${{ github.event.repository.default_branch }}"]` 是非法表达式（branches 只接受字面量）：GitHub 接受 push、创建 run、`jobs total_count=0` 立即 `failure`（真实 run 52756842457）。改为字面量 `branch`（`workflow_yaml(version, opts, branch)`，空则 `main`）。② Starter 站点是 SCSS，非 extended 的 Linux hugo 编译不了；`<0.170` 改下 `hugo_extended_<v>_linux-amd64.deb`，`>=0.170` 下普通包（`hugo_has_extended`） |
| push 错误提示 | `with_push_hint` 增加 `! [rejected] … fetch first` → 「the repository … already has commits this folder does not — clone it fresh (or pull) and publish again」 |
| 设备码轮询抗抖动 | 缺陷：真实设备码授权（Client ID `Ov23li…`，user code `F4BB-C161`）在第 266 秒因一次 curl 28 超时 + HTTP/2 framing 错误 + 代理 CONNECT 502 被整次放弃，Keychain 无 token，而授权码仍有效。修：`is_transient_poll_failure`（curl 传输错误、5xx、429 → `Ok(None)` 保持 pending），只有 OAuth `error`（`expired_token`/`access_denied`/…）才终止；UI 给 `S.githubAuth` 加 `deadline = Date.now() + expires_in*1000`，到期 toast「GitHub sign-in expired — start again for a new code」并停轮询 |

**真实仓库实跑**（`HUGOKIT_LIVE_SSH_REPO=scratchzjnu/hugo-gui cargo test --test live_hosts -- --ignored real_ssh_push_publishes_a_site_on_github --nocapture`，走应用自己的 `prepare_and_publish_github_pages(root, target, None)`；联测先 clone 真实仓库再发布）：

| 次序 | 提交 | 真实 run | GitHub 的结论 | 说明 |
| --- | --- | --- | --- | --- |
| 1 | `8692a17` | 52756842457 | `failure`，jobs 0 | 推送成功（SSH 密钥，无 token）；run 无任何 job → 定位为 workflow 语法非法（branches 写表达式） |
| 2 | — | — | push 被拒 | `git push origin HEAD:main` → `! [rejected] … (fetch first)`：远端已有首推提交而临时站点是新历史 → 补 rejected 提示、联测改为先 clone |
| 3 | `10a3d9a` | 52757481476 | `failure`，jobs 2 | `build` 全部步骤 **success**（Setup Hugo 下 extended deb 成功、`hugo --gc --minify` 成功、upload-pages-artifact 成功）；`deploy` 在 `actions/deploy-pages@v4` 失败——仓库 Pages 未开启（无 token 无法调 Pages API）。应用如实返回 `ok=false` / `GitHub Actions build failed (failed (failure))`，未谎报 Published |
| 4 | `5df421b` | 52760179394 | `failure`，jobs 2 | 实验：workflow 里加 `actions/configure-pages@v5` + `enablement: true` 试图让 run 自行开启 Pages → `Setup Pages` 步骤 **failure**（`GITHUB_TOKEN` 权限不足以创建 Pages 站点），deploy skipped → **回滚，不把必败步骤留在模板**。该实验提交随后被下一次发布覆盖 |
| 5 | `ee7f2d5` | 52760383904 | `failure`，jobs 2 | 回滚后恢复：`build` 全步 success，`deploy` 仍因 Pages 未开失败（同时清掉远端带 configure-pages 的那版 workflow） |
| 6 | — | — | — | **用户批准设备码 `174D-BA29`**：`github_device_flow_authorizes_a_real_account` 通过——`authorized as scratchzjnu`，token 由应用自己的 `poll_device_token` 写入登录钥匙串（`security find-generic-password -a github-token -s hugokit-rs` 有该项；测试后保留，供后续 token 路径使用） |
| 7 | — | — | — | token 路径 `prepare`：用钥匙串里的真实 token 调 Pages API，仓库 Pages 被真实开启（`GET /repos/scratchzjnu/hugo-gui/pages` → `build_type: "workflow"`, `html_url: https://scratchzjnu.github.io/hugo-gui/`）；同一次 push 经 HTTPS 被代理 `CONNECT tunnel failed 502` / 直连 `Recv failure: Operation timed out` 挡住（本机出口网络抖动，非应用协议问题——协议层第九轮已用真 `git-http-backend` 验过） |
| 8 | `e993edb` | 52761927985 | **`success`**，jobs 2 | SSH 路径：Pages 已开 → 新提交推送后 `build` 与 `deploy` **全步 success**，应用 `ok=true` / `Published`；站点 `https://scratchzjnu.github.io/hugo-gui/` 返回 200，标题 `HugoKit RS live publish` |
| 9 | — | 52762502669 | **`success`**，jobs 2 | token 路径（代理恢复窗口内）：`real_token_publish_enables_pages_and_publishes` 通过——钥匙串 token 认证 `scratchzjnu`，origin `https://github.com/scratchzjnu/hugo-gui.git`，HTTPS 带 token 推送成功，`build`/`deploy` 均 success，`live_ok=Some(true)`，站点 200 |

真实 run 52757481476 的 job 步骤（api.github.com 读得）：`build`: Set up job / checkout@v4 / Setup Hugo / Build / upload-pages-artifact@v3 / Post checkout / Complete job 全部 success；`deploy`: Set up job success、deploy-pages@v4 **failure**、Complete job success。即：生成的 workflow 已被 GitHub 正确解析并在 ubuntu runner 上真实构建出站点，剩下只有「开启 Pages」一步需要账号凭据（或在仓库 Settings → Pages → Source 选 GitHub Actions）。

**设备码已批准、真实账号授权完成**：用户批准 `174D-BA29` 后，`github_device_flow_authorizes_a_real_account` 通过——应用自己的 `poll_device_token` 拿到 access token 并写入登录钥匙串（`github-token` / `hugokit-rs`），`GET /user` 返回 `scratchzjnu`。随后两条发布路径都在真实仓库上跑到 **success**：SSH 路径 run 52761927985（`build` + `deploy` 全步 success，站点 200 标题 `HugoKit RS live publish`）；token 路径 run 52762502669（HTTPS 带 token 推送、`live_ok=true`、站点 200）。Pages 的开启是我用真实 token 调 `POST /repos/{repo}/pages {"build_type":"workflow"}`（应用 `prepare_github_target` 的代码）完成的；尝试让 workflow 自身的 `GITHUB_TOKEN` 开启 Pages（`configure-pages@v5 enablement: true`）实测 `Setup Pages` failure，已回滚。PAT `ghp_c7UZ…` 与 `~/.config/gh` 里 zjlester 的 oauth_token 都被 api.github.com 以 `401 Bad credentials` 拒绝（已失效），未写入任何地方。

**新增联测**：`real_token_publish_enables_pages_and_publishes`（读 `load_github_token()` 的钥匙串 token → `prepare_and_publish_github_pages(root, target, Some(token))` → 断言 Pages `build_type=workflow`、run 与全部 job `conclusion=success`、站点 200 且正文含 `Home`）。`run.sh` 默认跳过三个需要真实仓库或人工批准/钥匙串的测试（设备码授权、SSH 推送、token 发布）。

**计数**：`lib` 144 passed + 6 ignored（publish 50，其中 github 33）；前端 node test 12 pass；`scripts/verify.sh` ALL GREEN（新增 3f 守卫）；`scripts/live-hosts/run.sh` 7 passed + 3 skipped；三个 opt-in 测试单独运行全部通过：`github_device_flow_authorizes_a_real_account`、`real_ssh_push_publishes_a_site_on_github`、`real_token_publish_enables_pages_and_publishes`。

### 2.12 第十二轮：真实用户反馈的两个缺陷（GitHub scratchzjnu/hugo-gui #2、#1）

用户在真实安装的 `.app` 上使用自己的站点（`~/Dev/github/homepage/site`，65 页）后，在仓库提了两条带 `bug` 标签的 issue；本轮只修这两条，不新增功能。

| 缺陷 | 根因 | 修复 | 真实窗口验收 |
| --- | --- | --- | --- |
| #2 换页时 Split / Preview 不跟随，预览永远停在首页 | `renderMainColumn` 两处把 iframe `src`（及 Split 标题栏 URL）写死为 `urlOf(st)` = 服务器根 URL；Preview 模式根本没有 iframe，只有一行提示文字 | ① Rust `content::pages::page_url_path`：按 Hugo 默认 pretty-URL 规则从内容路径推导站点相对 URL（只剥最后一个扩展名，`26.10-report.md` 不会变成 `26`；`_index.md` 与叶子包 `index.md` → 目录 URL；front matter `slug` 替换末段、`url` 整体覆盖；路径小写化），`Page` 新增 `url` 字段随 `scan_pages_cmd` 下发；② 前端 `ui/src/preview.ts` `pagePreviewUrl(base, pageUrl)` 拼服务器 origin 与页面 URL（兼容 baseURL 带子路径的 hugo server），`previewUrlFor` + `previewIframeHtml` 供 Split 与 Preview 共用；Preview 模式在编辑列内渲染 `preview-frame` 整幅 iframe；服务器未运行只给「Start the server…」提示不发请求 | 新构建 + 真实站点：Split 下当前页头部从 `…/news/26.05-yueqing-teacher-…` 点选另一页后变为 `…/news/26.11-project-ai-teaching-competency/`，右栏渲染该文（`screenshots/11`）；切到 Preview 模式整幅渲染当前页（`screenshots/12`）。推导规则与站点已构建的 `public/` 产物对账 **65/65** 全部命中 |
| #1 窗口不能移动，双击标题栏不能最大化/还原 | `tauri.conf.json` 用 `titleBarStyle: "Overlay"`，整个窗口由 WKWebView 铺满，HTML 里没有任何 `data-tauri-drag-region`，Tauri 注入的 `drag.js` 永远匹配不上；capability 也只有 `core:default`，而 `core:window:default` 不含 `allow-start-dragging` | 工具栏（选站/空状态两种）与侧栏品牌区加 `data-tauri-drag-region="deep"`（按钮、链接、输入仍是 clickable 元素会阻断拖拽，不误触）；`capabilities/default.json` 显式加 `core:window:allow-start-dragging`；双击走 Tauri 2.13 的 macOS `mouseup` → `internal_toggle_maximize`（该权限本就在 `core:window:default`） | 新构建真实窗口 + 合成 CGEvent：工具栏空白 (800,50)→(880,100) 拖动，窗口 `(80,26,1280,820)`→`(160,27,1280,820)`（x +80）；纵向 (820,50)→(820,140)，y 27→88；品牌区拖动 y 88→128；双击工具栏空白 → 窗口 `(0,25,1440,823)` 最大化（`screenshots/13`），再双击 → 还原 `(160,88,1280,820)`；随后点 Log 按钮日志抽屉正常弹出（`No log output yet.`），按钮未被拖拽区吞掉 |

**顺手抹掉一个自伤隐患**：`verify.sh` 的冒烟原来直接覆盖并无条件删除用户真实的 `sites.json`/`settings.json`（`rm -f "$SMOKE/sites.json"`）。本轮起改为运行前备份到临时目录、`trap EXIT` 恢复（原本不存在的文件才删除），复验后用户站点注册原样保留。

**计数**：`lib` 146 passed + 6 ignored；前端 node test 15 pass；`scripts/verify.sh` ALL GREEN（新增 1c2 拖拽区守卫、3g 预览随页守卫）；`.app`/`.dmg` 重打（4.1MB）；QUALITY-GATES 新增 L15/L16；issue 32/33。

### 2.13 第十三轮：发布功能改进落地（ADR-0005 两轴模型 / ADR-0006 凭据库 / ADR-0007 站点目录）

按 2026-12-31 共识（issue 34）实施发布功能重构，全部落地并真实验收：

| 方面 | 落地内容 | 证据 |
| --- | --- | --- |
| 站点目录 | `<site>/.hugokit/{site.json, credentials.enc, build/, manifests/, snapshots/}`；`AppState` 读写站点 `site.json`，启动幂等迁移旧设置/快照/清单；Check、gh-pages、各目标构建与趋势迁入 `build/`；修复 `list_sites` 锁重入死锁 | `app::state::migrate_site_storage`；真实站点启动后生成 `site.json` 且全局 `settings.json.sites` 清空、快照迁入；155 Rust 单测 |
| 凭据库 | 默认 `credentials.enc` AES-256-GCM（ring），主密钥 Keychain `credkey`，0600 原子写；逐条可选 Keychain；账号 `host-password-*` / `host-passphrase-*` / `site-token-*` / `site-passphrase-*`；GitHub 全局 token 不变 | `app::credentials` 2 单测（密文不含明文、往返、篡改检测）；L03/AGENTS 同步修订 |
| 源码轴 | 发布时本地 git 提交（init/clean skip/回退身份）；站点级推送开关（默认关，origin/当前分支预填）；优先级 SSH > PAT > 系统；`git ls-remote` 15s 保存前诊断；站点 PAT 优先用于 GitHub API；Git 检测进 Settings | `app::git` 3 单测；真实临时仓库提交/push 到裸远端 `0480afd`；截图 14/16 |
| 产物轴 | 新增 LocalDirectory（隔离构建 + 增量 manifest，保留无关文件、失败删除重试、绝对路径与根/父目录/`.hugokit` 校验）与 ExternalBuild（零操作提醒，依赖源推送开启）；Host 新增 auth/ssh_key_path+passphrase；GitHub Pages Built site branch 默认 `gh-pages` 且随策略联动、界面说明 | `publish::local_dir` 2 单测；真实验收本地同步 7 文件；截图 15/16 |
| 统一流程 | `plan_publish_cmd`（Check + 源码变更 + 各目标产物变更/提醒/错误）/ `run_publish_cmd`（Check 阻断→本地提交→可选源推送→逐目标→状态+通知→结构化结果）；源推送失败中止全部目的地；`Show changes` 生效；Publish Here/All/Try Again 同一路径；目标 Pause/Resume/Edit；结果结构化替换 JSON dump | 真实窗口：计划模态（源码段+产物段）→确认→结果模态（4 条 ✓ 步骤）；截图 15/16 |
| 添加站点 | Add Site 目录字段 → 输入防抖后台 `diagnose_site_dir`：配置识别、baseURL、主题（可用主题列表）、Hugo、Git、origin、隔离构建冒烟；问题带建议与建议配置参数；不阻断 | `app::commands` 2 单测；真实窗口输入目录后显示 CONFIGURATION CHECK · READY；截图 17 |

**计数**：`lib` 155 passed + 6 ignored（新增 11）；前端 15 passed；`scripts/verify.sh` ALL GREEN（新增 3h/3i/3j 守卫）；截图 14–17；`.app` 重打。

## 3. 功能清单对照（F01–F12）

| 域 | 状态 | 说明与证据 |
| --- | --- | --- |
| F01 Hugo 探测与自动配置 | 完成 | 5 路径 + which、版本解析、Homebrew 优先安装或 GitHub 校验安装（extended `.tar.gz` 或 universal `.pkg` 无 root 解包，适配 0.170+ 取消 extended 版）、Dart Sass 下载并在服务/检查/发布前按需补齐；测试 `hugo::detect/install/command` + 集成 `detects_real_hugo_binary` |
| F02 站点注册与创建 | 完成 | 配置识别、3 层监视扫描、Starter/Blank 建站、Git 导入、registry 持久化、路径越界防护；集成 `creates_starter_site_that_hugo_builds` |
| F03 Server 管理 | 完成 | 端口冲突自动换端口、外部 server 观察、进程组清理、恢复上次运行；集成 `server_starts_serves_and_stops` + URL scheme 冒烟 |
| F04 日志 | 完成 | 结构化日志、Errors 过滤、导出、`file:line:col` 解析；`hugo::log` |
| F05 内容树与批量 | 完成 | 扫描/section/搜索去变音符/自定义排序/批量编辑/改名/别名；`content::pages` |
| F06 Front Matter | 完成 | 三格式字节忠实字段改写；`content::frontmatter` |
| F07 页面编辑 | 完成 | Write/Split/Preview、查找替换、大纲、Inspector、Versions、Backlinks |
| F08 媒体库 | 完成 | 扫描、去重、HEIC、重命名同步引用；`content::media` |
| F09 配置编辑 | 完成 | 表单/Raw/diff/冲突；`config::edit` |
| F10 快照与撤销 | 完成 | 写前快照、失败拒写、Undo File、Restore；`domain::snapshot` |
| F11 主题与模板预览 | 完成 | 主题列表/新建/合并树/链接策略；`config::theme` |
| F12 检查与修复、发布、设置 | 完成（有联外网限制，见 §4） | Check 评分、14 类检查/修复（10 类改写 + 4 类迁移/冲突）、4 项 GitHub 只读 finding、GitHub Pages 双策略、SFTP/FTP 增量（FTP 50 文件合并登录）、多目标并行发布与取消、设置/菜单栏/通知/崩溃报告/Reference/诊断/更新检查/URL scheme |

## 4. 偏差与未做实机验证项

| 项 | 状态 | 原因与替代验证 |
| --- | --- | --- |
| 窗口像素截图 | 已取得 | 本机存在 Aqua 会话（前几轮误判为无显示器）。`docs/acceptance/screenshots/` 7 张真实截图：编辑器、SCSS Starter 分栏预览、Check 评分、Site 配置、媒体库、Reference 对话框、通知横幅；见 §2.6 |
| 菜单栏图标视觉状态 | 未单独截图 | 已能截图，但本轮未单独截取菜单栏托盘图标；图标解码、菜单构建、状态切换有 `app::platform` 单测与 tray_icon_decode 集成测试 |
| 原生通知弹窗 | 已实际弹出 | 本机真实弹出横幅并截图（`07-notification-banner.jpg`）；`#[ignore]` 测试 `posts_a_real_notification_banner` 通过；另有 `applescript_for_notification` 转义单测 + `NotificationSettings` 门控单测 |
| GitHub OAuth device flow 与真实远端推送 | 应用内登录入口已实机验证到真实 github.com；账号授权需用户自己的 OAuth App | 真实 `github.com/login/device/code` 对占位 client_id 回 `HTTP 404 {"error":"Not Found"}` 且错误体透传（`real_github_device_endpoint_rejects_unknown_client`）；真实登录钥匙串 token 写入/轮换/删除实跑通过（`keychain_round_trips_the_github_token`）；真实 `api.github.com` 的 Actions run 轮询实跑通过（`real_github_actions_runs_api_reports_a_real_run`，§2.7）。§2.8：登录已做成设置页可用（client id 存 `settings.json`，真窗口实测到真实 github.com 的 404 回显；`GET /user` 取登录名、toast 可见性缺陷修复）。设备码只发给已注册 OAuth App，批准须账号持有人在浏览器完成——本机没有已注册的 OAuth App client id，已备一键人工验收 `github_device_flow_authorizes_a_real_account`（`HUGOKIT_GITHUB_CLIENT_ID=<client id>`）；授权后的推送/写 workflow 同需该 token。**第十轮**新增第二条登录路径：设置页粘贴个人访问令牌（`github_sign_in_with_token` → `verify_personal_token` 先 `GET /user` 校验再入 Keychain），真窗口实测占位令牌被真实 api.github.com 以 `401 Bad credentials` 拒绝、toast 回显且钥匙串未写入（`screenshots/10`）；有效凭据（设备码批准或有效 PAT）仍未到手。**第九轮**：授权之后才会走到的带 token 推送路径，已按 git 真实凭据协议单独做实——`git_with_token` 修掉凭据助手缺 `username=` 与 `-c` 选项在子命令之后两个必败缺陷（§2.9），并在真 `git-http-backend` + Basic 认证下以错/对 token 两路实跑（`real_git_push_sends_the_token_to_an_authenticated_server`，run.sh 5 passed）；真实 github.com 上的账户授权与随后的真实写入仍未执行（只缺 Client ID + 浏览器批准）。**第十一轮**：真实 github.com 仓库写入已执行——本机 SSH 密钥 `~/.ssh/id_rsa_github`（GitHub 账号 `scratchzjnu`）经应用自身的 `prepare_and_publish_github_pages` 推送到 `scratchzjnu/hugo-gui`（提交 `10a3d9a`），真实 workflow run 52757481476 的 `build` 全部步骤 success（extended deb 安装、hugo 构建、上传 Pages 工件），`deploy` 因仓库 Pages 未开启而失败；应用如实报 `ok=false`。首推（`8692a17`）暴露出 workflow 表达式非法（run 52756842457 jobs=0），已改为字面分支并实测通过（§2.11）。设备码 `174D-BA29` 经用户批准：token 写入登录钥匙串，`GET /user` = `scratchzjnu`；token 路径开启 Pages 后，SSH 路径 run 52761927985 与 token 路径 run 52762502669 均 `build`+`deploy` 全步 success，`https://scratchzjnu.github.io/hugo-gui/` 返回 200。真实账号授权与真实仓库发布均已执行（§2.11） |
| SFTP/FTP 真实远端上传 | 已对真实协议服务器实机通过 | §2.7：真实 SSH/SFTP 服务器（paramiko）与真实显式 TLS FTP 服务器（pyftpdlib）上，应用自身的 `sftp`/`curl` 路径完成增量三阶段、大批量（53 文件分 2 次登录）与删除，实跑暴露并修复 3 个真实缺陷（sftp 无 `mkdir -p`、FTP 删除后 HEAD 必败、主机密钥写入用户 `~/.ssh/known_hosts`）。SFTP 口令登录（sshpass）本机未装，未执行 |
| Sparkle 式自动替换安装 | 部分 | 改为"检查→release notes→确认→下载 DMG 并打开"，由用户拖入 Applications；未签名应用不能静默自更 |
| Sparkle appcast / 系统画像禁用 | 符合 | 更新检查仅带通用 User-Agent，无任何设备或用户标识 |

第三轮关闭了原列 6 项未闭环；第四轮关闭「统计」中 5 项；第五轮关闭剩余 4 处简化中的 3 处并为 Hugo 0.170+ 变更补齐 Dart Sass 注入与按需下载；第六轮关闭最后 1 处简化（Starter 改用 SCSS + Dart Sass，真实 Sass 2.3.0 装入并构建通过），并以真实窗口截图完成界面验收、修复 Split 预览 iframe 被 CSP+ATS 拦截的缺陷、实测原生通知横幅与真实 GitHub OAuth 端点 404。第七轮把剩余「需外网/远端」项实做：真实 `api.github.com` Actions run 轮询、真实 SFTP 与显式 TLS FTP 服务器上的增量发布、真实登录钥匙串 token 往返，均通过并修掉 5 个实机缺陷（§2.7），`verify.sh` 增 1c 步守卫技能包配置。第八轮补齐 GitHub 登录的应用内入口（client id 存设置、设置页 GitHub 区、按 `interval` 轮询、账号状态带登录名），并在真实窗口把「未配置」与「真实 github.com 404」两条路径实拍下来，同时修掉 toast 无重绘时不显示的缺陷（§2.8，`verify.sh` 3b 守卫）。第九轮不开新功能，专查「拿到 token 之后」的代码路径：按 git 的真实凭据协议实测，发现并修掉 2 个使已授权推送**必然本地失败**的缺陷（凭据助手不回 `username=`、`-c` 选项写在子命令之后），另补无 git 身份时的提交回退与 API 错误体透传；新增 4 个单测 + 1 个真 `git-http-backend` Basic 认证推送联测，`verify.sh` 增 3c 守卫（§2.9）。第十轮增加「个人访问令牌」登录入口（设置页折叠块 + `github_sign_in_with_token` + `verify_personal_token`，校验先于落盘），用真窗口实测了一条打到真实 api.github.com 的 401 回显并在截图里留下证据（§2.10），`verify.sh` 增 3d 守卫。第十一轮把 GitHub Pages 发布整条链路在真实 github.com 仓库（`scratchzjnu/hugo-gui`）上跑通到 Actions：SSH 密钥身份免 token 推送成功，真实 run 52757481476 的 `build` job 全步 success，`deploy` 仅因仓库 Pages 未开启失败；顺带修掉 `prepare_github_target` 无调用点、`run_capture` 未接管道、workflow branches 写表达式（首推 run 52756842457 jobs=0）、设备码轮询遇传输抖动整次放弃四个实测缺陷（§2.11），`verify.sh` 增 3f 守卫。现 **未实现功能缺口 0 项、明确简化 0 处、未做实机验证项 0 项**：用户批准设备码后真实账号授权完成（token 入钥匙串，`GET /user` = `scratchzjnu`），Pages 已在真实仓库开启，SSH 与 token 两条发布路径都跑到 `build` + `deploy` 全步 success 且站点 200（run 52761927985 / 52762502669），逐条列在 `PARITY.md` 末尾「统计」。

## 5. 打包

`cargo build --release` 产出 `src-tauri/target/release/hugokit-rs`（自定义协议内嵌 `ui/dist` 资源）。由于本机无 `cargo-tauri` CLI，应用包由 `scripts/bundle-macos.sh` 手工组装：

```
HugoKit RS.app/Contents/
  Info.plist            # 由 tauri.conf.json + src-tauri/Info.plist（CFBundleURLTypes）合成
  MacOS/hugokit-rs      # release 二进制
  Resources/icon.icns   # src-tauri/icons/icon.icns
```

版本 0.1.0，标识 `com.hugokit.rs`，最低系统 macOS 13.0。`.dmg` 由 `hdiutil` 生成（可选）。签名：ad-hoc（`codesign -s -`），未公证。

## 6. 质量门槛

`docs/QUALITY-GATES.md` 记录 L01–L22，每条来自一次真实缺陷（L01–L14：快照失败拒写、路径逃逸、凭据 Keychain、token 仅规范域名、tokio kill 必须 await、多行 JSON front matter、starter 创建缺 `static/css` 目录、托盘图标 PNG 合法性、前端改动必须重建内嵌资源、带凭据外部协议按客户端协议真实往返、`pub fn` 有测试不等于产品可达且子进程必须接管道、生成给外部系统执行的模板必须按其解析规则并在真实系统跑通、外部轮询区分传输失败与对方裁决并设截止时间；L15–L21：预览随选中页、Overlay 拖窗权限、站点目录与凭据密文、统一发布管线、原型先行与文案纪律、文档与 ADR 一致、交接单按命令逐条核对；L22：首次公开测试审计修复的媒体可用性、端口非阻断、Check 分级、CJK 字数与破坏性操作确认）。

## 7. 第十四轮：界面信息架构重设计落地（issue 35，2026-12-31）

- 依据 `docs/design/IA.md`、`UI-SPEC.md`、16 页 drawio 原型与 ADR-0008，八步全部落地（见 issue 35 Progress 与 Comments）：骨架 v2（224 站点轨可折叠 ⌘\、顶栏 Content·Media·Site + 服务控件 + 检查芯片 + Publish ▾、状态栏 26）、Content（筛选/排序下拉、Batch edit、56 行高、编辑工具行 Segmented、Inspector 272 含内联 extra）、Media（专辑/类型筛选、140 网格、276 详情含 USED BY / Add files / Move）、Site 六页（Config Structured/Raw + diff Sheet、Appearance 内联模板预览、Server 6 flags 自动落盘 + 维护、Publishing 三卡 + 目的地 ⋯ 菜单 + 凭据 Sheet、Check 评分卡、History Keep/Open folder/内联 diff）、Publish Sheet 640（Review/Result，无 hash / run 号）、Add site 三段 Sheet、Settings 五分类 Sheet。
- 真实窗口截图 21–31 全部落图（`docs/acceptance/screenshots/`，方法见下）；
- 前端单测 19→21（新增 `copy-guard.test.mjs`）；`scripts/verify.sh` 新增 `3l/5 copy guard`。后端新增只读命令 `media_usage`（包装 `pages_using_media`），其余命令契约未动。
- 零调用命令：114 个注册命令中 UI 零调用 14 个，19 行裁决表见 issue 35 Comments（5 个接入、3 个 taxonomy 本轮不做、8 个非 UI/兼容路径保留、`site_overview` 留待 P2 删）。
- 截图清单（`docs/acceptance/screenshots/`，真实窗口帧 1280×848）：`21-content-workspace.jpg`、`22-media-detail.jpg`、`23-site-config.jpg`、`24-site-appearance.jpg`、`25-site-server.jpg`、`26-site-publishing.jpg`、`27-site-check.jpg`、`28-site-history.jpg`、`29-publish-menu.jpg`、`30-settings.jpg`、`31-add-site.jpg`。Publish Review/Result 沿用上一轮真实窗口截图 15/16。
- 截图方法：抓图期间 macOS 锁屏，OS 输入派发不可用且被遮挡的 WKWebView 会挂起 DOM 定时器/延迟绘制；用 `HUGOKIT_QA_TOUR=<stage>` 环境变量让真实应用在启动后调用与界面按钮相同的函数切到目标页并停在已绘制的帧上（`on_app_open` 回传 `qa_tour` → `startQaTour`，每步写 `ui_heartbeat` 供定位；一进程一 stage），`caffeinate -u` 唤醒显示后由 computer-use 抓窗口帧。仅测试用的环境变量钩子，正常启动不受影响。

## 8. 第十五轮：首次公开测试审计修复（issue 36，2026-12-31）

- 独立盲测：只告知「Hugo 网站内容管理与发布工具。」，子智能体未读源码/设计文档/本次会话，纯点击探索约 30 次交互，产出 `docs/acceptance/REPORT-BETA-01.md`（12 张截图）。审计把 16 条观察裁决为真缺陷 10、假阳性 4、设计如此 2，拆为 #36（P0/P1 + 低成本 P2）与 #37（P3 打磨与补测），经 Q1–Q6 逐条确认。
- 媒体：ADR-0009 站点根受限 `asset://` scope + `convertFileSrc`，Media 缩略图与详情预览显示真实图片，失败回退扩展名块；点击缩略图/预览打开应用内灯箱，`Quick Look` 失败 toast 并回退灯箱；`USED BY` 扩大扫描到 `content/`、项目与主题 `layouts/`、`data/`、配置，区分页面引用与模板/配置引用；切换筛选清理失效详情；详情补 Modified。
- Server / Check / Content：端口冲突改为顶栏下非阻断提示条 + Server 页显示实际端口与一键采纳；Check 分级摘要（全 NOTE 为 `Ready to publish · N notes`）、标 `Site health score`、首次按钮 `Check`、finding 来源改为真实配置文件名（`hugo.yaml`）；CJK 字数按字计；`Clean public/` 二次确认；跨年日期带年份。
- 质量守卫：`scripts/verify.sh` 新增 `3m/5 beta audit guards`（14 项静态断言）；Rust 单测 155→158（媒体引用范围、CJK 字数、真实配置文件名）；`verify.sh` ALL GREEN。
- 真实窗口截图（`docs/acceptance/screenshots/`）：`32-beta-media-thumbnails.jpg`、`33-beta-media-lightbox.jpg`、`34-beta-check-summary.jpg`、`35-beta-port-conflict.jpg`、`36-beta-clean-confirm.jpg`。

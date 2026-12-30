# HugoKit 功能全量清单（调研结果）

来源：https://hugokit.com（首页、文档 27 页、changelog 0.1.0–0.6.0、隐私页），抓取日期 2026-12-30。
原文存档：`docs/research/raw/*.txt`。HugoKit v0.6.0，Anders Mortensen，SwiftUI，免费，macOS 26+，Universal。

## 产品定位
本机 Hugo 站点可视化管理工具，不拥有用户文件格式：文件留在原项目目录，应用只增加 `.hugokit/`（已加入 `.gitignore`）用于隔离构建与上传。无账号、无后端、无遥测。凭据存 macOS Keychain。

## 功能域

### F01 Hugo 环境检测与自动配置（重点）
- 按序探测 `/opt/homebrew/bin/hugo`、`/usr/local/bin/hugo`、`/usr/bin/hugo`、`/home/linuxbrew/.linuxbrew/bin/hugo`、`~/.local/bin/hugo`，回退 `which hugo`。
- 找不到时：有 Homebrew 则 `brew install hugo`；无 Homebrew 则从 GitHub 下载最新 Hugo extended（支持 `.pkg` 与 `.tar.gz`），校验 checksum 与 `hugo version`，安装到 `~/.local/bin/hugo`。失败不破坏已有 Hugo。
- 提供 `brew install hugo` 命令、官方安装链接与 Retry Detection。
- 站点需要 Dart Sass 且本机无 Sass 时，从 GitHub 下载已验证副本，供预览/构建/发布使用。
- 工具栏显示 Hugo 缺失状态与 Install… 入口；偏好设置可安装/重检。
- 版本显示、`hugo version` 解析（extended/deploy 判定）。

### F02 站点管理与创建
- 四种添加方式：打开已有站点（⌘O）、从 Git URL 克隆导入（含子模块）、创建新站点（⇧⌘N）、监视文件夹（最多 3 层，跳过 public/resources/themes/archetypes/.git/node_modules/.build/vendor）。
- 站点识别：hugo.toml/yaml/yml/json 或 config.toml/yaml/yml/json 或 config/ 目录；再检查 content/layouts/themes/archetypes/static，缺失则带"配置存在但结构不完整"警告添加。
- 两种模板：HugoKit Starter（404、robots.txt、sitemap、RSS、SEO partial、明暗主题、archive、colophon、⌘K 搜索、分享图、llms.txt、Dart Sass；可选 blog/projects/about/theme toggle/tags；TOML，Hugo≥0.146）与 Blank（`hugo new site` + 欢迎页，可选配置格式）；创建后可 git init、打开站点、启动服务。
- 站点列表：搜索、置顶、分组、emoji、归档/还原、移除不删文件。
- All Sites（⌘0）总表：server/pages/drafts/last publish，可排序。
- 站点概览：最近编辑、drafts、git changed、最近检查与构建结果。
- 记住上次站点与页面、每站点独立设置（端口、内容开关、发布目标）。
- `.hugokit/` 与 `.gitignore` 维护；符号链接越界防护。

### F03 Hugo Server 管理
- Start ⌘R / Stop ⌘. / Restart；工具栏状态、地址、错误数；侧栏直接启动其他站点。
- 端口：首个 1313，后续自动找可用端口；冲突时提供"Use 1314"；检测同项目外部 Hugo server 并观察（PID、匹配项目目录），不误接管别的项目；同站点端口冲突警告。
- 标志：--buildDrafts、--buildFuture、--buildExpired、--disableFastRender、--bind 0.0.0.0（局域网预览 + QR 码）、--baseURL 本地预览覆盖（不改真实 baseURL）；运行中改标志/端口自动重启。
- 重启时恢复上次运行中的服务器（可关闭）；退出应用不停止外部 server。
- 日志抽屉（⇧⌘Y）：All/Errors、复制、导出、清空；精确 Hugo 命令写入日志；失败自动打开仅错误视图并计数；错误中的 `file:line:col` 可点击跳转；重建成功后自动关闭；deprecation 归并。
- Clear Cache（`hugo mod clean --all`）与 Clean public/（服务运行时拒绝）。
- Open in Browser（⌥⌘R）、Reveal in Finder。
- 跨进程控制（同机其他 App 可请求启动/停止站点，本机 IPC）。

### F04 页面/内容浏览与编辑
- Pages（⌘1）：按 section 分组、默认日期降序；排序（date/title/custom order → 写 front matter `weight`）；All/Drafts/Changed 计数；筛选 Published/Scheduled/Expired/章节。
- ⌘F 全文与标题/路径搜索（忽略大小写与变音符、短语匹配、显示摘录与行号）；结合筛选。
- 页面操作：新建（⌘N，调用 `hugo new content`，可选 section/archetype/预测路径）、复制、翻译、重命名/移动（默认追加 aliases 保旧地址、提示引用页）、删除到废纸篓、另存为 archetype、批量编辑（草稿状态/标签，先看完整 diff）、多语言翻译分组、_index.* 章节页编辑、leaf bundle 作为单页。
- 编辑视图：Write / Split（真实 `hugo server` 主题预览，自动启动并含 drafts）/ Preview（无主题独立渲染）；标题同步 front matter；⌘S 保存，无自动保存；未保存内容在切换页面/站点时保留，退出前提醒；字数/字符数/阅读时间（不含 front matter）。
- 编辑器快捷键：⌘B、⌘I、⌘K 链接、⌃⌘H 标题、⇧⌘L 列表、⌘F/⌥⌘F 查找替换（区分大小写/全词、Replace All 一次撤销）、`[[` 页面链接（relref）、`{{` 短代码补全。
- 文档大纲（忽略代码块与 #hashtag、setext）。
- 检查器（⌥⌘I）：date/draft/description/tags/categories/publishDate/expiryDate/weight，标签分类建议；字节忠实改写（保留引号/列表/日期格式/注释/未知字段）；已有 lastmod 更新；Edit as Text / Hide from Text；Versions 历史版本；Resources（bundle 文件）、Linked from 反向链接（ref/relref + 相对 markdown 链接，最多 2000 页）。
- 外部编辑器协作：Open in Default Editor，外部改动冲突时提供 Reload/Compare/Save Copy，预览自动重载。

### F05 媒体库
- Media（⌘2）：content/static/assets 的图片/视频/音频/PDF 缩略图；相册=带自身文件的页面 bundle，共享文件夹，空文件夹页面。
- 添加：Add… 或拖入文件/文件夹/Photos；重复跳过；HEIC→JPEG；视频/音频/PDF 生成链接；命名冲突自动编号。
- 编辑：Space Quick Look、方向键浏览、Return 重命名（引用同步更新）、⌘⌫ 移入废纸篓、拖拽移动、New Album、Undo（媒体操作不走 History）。移动/删除被页面引用时提示页面名并确认。
- 页面内拖图：leaf bundle 存页旁，普通页存 static/media/；⌘Z 撤销插入但保留文件；媒体选择器插入引用。

### F06 配置编辑
- Site › Config：Structured 表单（Basics/Build/Author/Params/Markup/Taxonomies/Main Menu/Additional Fields）+ Raw 文本，同一文档双向同步；支持 TOML/YAML/JSON；`locale`（兼容 languageCode）。
- 保存前显示行级 diff（红/绿），⌘S 保存、Revert 撤销；未保存内容跨站点保留、退出提醒；外部修改冲突处理（Reload/Compare/Save Copy）；保存前快照。
- TOML 顶层键改写保持注释与单行 diff；其他分区/YAML/JSON 重写并在 diff 中展示。config/ 目录站点提示位置并 Open in Finder。

### F07 快照、历史与撤销
- 写前快照（页面保存/前置字段/批量/重命名/移动/删除/插图、配置保存、主题切换、Check/Publish 修复、分类重命名、媒体重命名），快照失败则拒绝写入。
- 快照存于 `~/Library/Application Support/HugoKit`（项目外），不进 git。
- Site › History：按变更列出逐文件 diff（复制完整 diff）、Undo File、Restore（整体回滚，回滚前再快照）；每站点开关与保留份数（默认 50）。
- 页面 Versions 与 History 共享同一快照源。

### F08 主题与模板预览
- Site › Theme：列出配置中主题与当前激活项；New Blank Theme（调用 `hugo new theme`，名称字母数字连字符、可去示例内容、可立即设为激活）。
- Template Preview（⇧⌘T）：项目 layouts/ 与各主题 layouts/ 合并树，项目优先；按文件夹分组；Preview with 选择真实内容页（partials/shortcodes/baseof 回退首页）；依赖运行中的 server，实时重载；预览内链接策略（localhost 内保持、外链浏览器、其他本地端口/自定义协议拦截）。

### F09 站点检查与预发布
- 隔离构建到 `.hugokit/`（用发布标志与环境），不触碰 public/；60 秒缓存、Check Again；⌥⌘P 打开。
- Errors（阻断发布）：Hugo 构建失败、主题子模块目录空、baseURL 缺失/localhost/与 GitHub Pages 仓库地址不符、页面引用缺失资源或越出子路径、Pages workflow 与 gh-pages 冲突、git 将推送到别的仓库。
- Warnings：Hugo 警告/废弃、配置键放错表、模板以 / 开头路径（子路径站点还扫 static/ JS）、分支与发布目标不一致。
- Notes：baseURL 缺尾斜杠、空表、未定义 taxonomies、未下载子模块、未提交/未推送改动。
- 额外检查：断链（前 50 个构建页）、图片缺 alt、>500KB 大图、无 favicon、废弃配置键（pygmentsStyle/pygmentsCodeFences/blackfriday/canonifyURLs/metaDataFormat）、构建耗时回归（>2× 近期均值）、缺 title/date/draft、草稿比例>50%、Pagefind 索引过期、标签分类大小写变体、deprecations。
- 评分 100 − error×10 − warning×5 − note×2（下限 0，≥80 绿、≥50 橙）；统计：Build time、Pages、Assets、Search、Last build/Hugo 版本、14 次构建趋势。
- 自动修复（Fix Preview 先展示 diff，Apply 后重检并留快照）：baseURL、YAML 引号、日期格式、重复表/缺括号、`.Site.IsServer`→`hugo.IsServer`、模板与静态 JS 根路径加 `relURL`/`__basePath`、删除不存在资源标签、raw HTML ignoreLogs、配置错表、缺布局创建模板、拉取空子模块、LibSass→Dart Sass、Pages workflow/gh-pages 切换。

### F10 发布（GitHub Pages / FTP / SFTP）
- 多目标：每站点多 target，独立状态、历史、暂停、Publish Here、Publish to All、Try Again（仅失败目标）、并行上传与独立取消。
- GitHub OAuth device flow（repo + workflow scopes），token 存 Keychain，仅发往 github.com；GitHub Pages 两种策略：GitHub Actions（提交并推送源码 + 写入 `.github/workflows/hugo-deploy.yml`、跟随 workflow 至多 5 分钟）与 Built site branch（本机构建并替换 `gh-pages`）。
- 目标配置：自动设置 baseURL、git init/remote、.gitignore 排除 public/ 与 .hugokit/、开启 Pages；仓库子路径与自定义域名处理；Token 只附加于规范 github.com HTTPS URL；非 HugoKit 管理的 workflow 拒绝覆盖。
- SFTP/FTP：host/port/user/password 或 ~/.ssh key/remote path/public URL/name；Test Connection；密码存 Keychain，SFTP 密码需 sshpass；FTP 走 curl、TLS1.2、每 50 文件登录一次；`.htaccess`/`.htpasswd` 优先传；dotfiles 上传，排除 .DS_Store 与 ._*；失败删除下次重试。
- 智能同步：`.hugokit/ftp-manifest-*.json` 记录 SHA-256 与 server/port/user/root，仅传变更文件与删除。
- 发布流程 4 步：Check → Changes（列出删除/新增/变更，Show All，位点数，等待最后点击，可关闭确认）→ Upload → Live（HTTP 探活）；目标更改前停住确认。
- 发布前 diff 计划、取消时终止子进程且不发通知、切换站点不影响进行中的发布。

### F11 构建标志
- 每站点（非每目标）：--minify(默认开)、--gc(默认开)、--buildDrafts、--buildFuture、--buildExpired、--cleanDestinationDir、--enableGitInfo、--environment（Default、config/ 下环境、Custom 校验）；Show command；检查与发布共用。

### F12 辅助能力
- Settings：General（菜单条、重启恢复服务、启动服务器、Show changes before publishing、背景外观 Flat/Warm Gradient/Quartet/Liquid Glass、扫描文件夹与 Scan Now、通知开关、账户/归档站点）、Notifications（server started/stopped unexpectedly/publish succeeded/failed + 权限提示与系统设置跳转）。
- Menu bar extra：绿点运行状态、站点启动/停止/重启/打开浏览器，可关闭。
- 原生通知、macOS 系统菜单、快捷键全表。
- Hugo Reference 独立窗口：195 条目、12 类，可搜索。
- Copy Diagnostics：脱敏诊断报告（版本、相关设置、最新日志，不含凭据与私人路径）；崩溃报告下次启动可读展示，不自动上报。
- Sparkle 风格更新检查（禁用系统画像，显示 release notes 并确认后安装）、应用内就地...
- Tab/Category 全局改名（大小写变体识别、历史快照）。
- 应用间本机 URL scheme 控制服务启停。

## 复刻范围决策
- 平台：macOS（Apple Silicon + Intel）；Rust + Tauri 2（Rust 核心领域逻辑，WKWebView 前端）。
- 功能：F01–F12 全量覆盖；不引入账号/遥测/后端；数据格式完全兼容 Hugo 项目与 `.hugokit/`。
- 差异：HugoKit 官方为 SwiftUI + Sparkle；本复刻为 Rust/Tauri，使用内置更新检查接口与 macOS 原生通知/Keychain（通过 Tauri 插件或系统命令封装）。

## 快捷键总表
⌘1 Pages · ⌘2 Media · ⌘3 Site · ⌘0 All Sites · ⌘N New Page · ⇧⌘N New Site · ⌘O Add Site · ⌘S Save · ⌘F Search/Find · ⌥⌘F Replace · ⌘R Start · ⌘. Stop · ⌥⌘R Open Browser · ⇧⌘Y Log · ⌘P Publish · ⌥⌘P Check · ⌘D Publishing · ⇧⌘T Template Preview · ⌥⌘I Inspector · ⌃⌘S Sidebar · ⌥⌘0 Hugo Reference · ⌘, Settings

# Quality Gates / Lint Rules

工程纪律：每修复一个 bug，新增一条 lint rule 或回归测试；用测试与日志/截图验收。

| # | 规则 | 来源 |
|---|---|---|
| L01 | 所有文件写入必须经 `SnapshotStore::capture`；快照失败必须中止写入（返回 Err，不得落盘）。 | ADR-0003 |
| L02 | 所有站点内路径写入必须 `canonicalize` 后仍在站点根目录内；拒绝逃逸符号链接。 | ADR-0003 / changelog 0.3.0 |
| L03 | 凭据不得明文落盘或进入版本控制：默认以密文保存在该站点自己的配置文件中（所在目录必须被 `.gitignore` 排除），逐条可选改存 macOS 钥匙串；代码、日志与测试输出中禁止出现明文 token/密码。**2026-12-31 修订**：原「仅存 macOS Keychain」被发布凭据存储决策取代（密文文件为默认，钥匙串为逐条可选项；旧版全局 `github-token` 钥匙串条目暂维持）。 | ADR-0001 / privacy；2026-12-31 发布改进 |
| L04 | GitHub token 仅可附加到规范 `https://github.com/` 开头的 URL，其他主机与重定向一律拒绝。 | changelog 0.3.0 |
| L05 | `clippy::unwrap_used` / `clippy::expect_used` 在核心库为禁止（入口与测试除外）。 | 工程质量 |
| L06 | 前端不直接做文件写入或执行 shell；所有副作用走 Tauri Rust 命令。 | ADR-0001 |
| L07 | Front Matter 解析器必须同时支持单行与多行 JSON 对象（`{...}`），并以花括号配平确定块边界；回归测试见 `content::frontmatter::tests::json_front_matter_updates`。 | 2026-12-30 首次单测暴露的解析遗漏 |
| L08 | `tokio::process::Child::kill()` 返回 Future，必须 `.await`；漏 await 会挂起 `stop` 与测试。回归测试：`tests/integration.rs::server_starts_serves_and_stops`。同时 Starter 站点创建必须 `create_dir_all(static/css)` 后再写文件（2026-12-30 集成测试暴露）。 | 2026-12-30 |
| L09 | 内嵌二进制图像资源（托盘、窗口图标）必须为合法 PNG 且被 `tauri::image::Image::from_bytes` 解码通过；`tests/tray_icon_decode.rs` 守护。手写 PNG 时每行前必须带 filter type 字节，`image` crate 与 `sips` 的容错不同——不能只靠 `sips` 肉眼检查。 | 2026-12-30 托盘图标 128×128 非法 PNG 导致 setup panic（已由 panic hook 记录） |
| L10 | 前端改动后必须 `npm run build` 再 `cargo build`：`generate_context!` 把 `ui/dist` 嵌入二进制，仅重编 Rust 不会刷新资源。用 `ui-heartbeat.txt` 冒烟字段（sites/pages/dom 长度）确认新界面已加载。 | 2026-12-30 调试版显示旧占位页（纯黑）的排查 |
| L11 | 凡带凭据调用外部协议客户端，必须按该客户端**自己的协议**做一次真实往返测试：git 的凭据助手必须用 `git credential fill` 口径回 `username=` 与 `password=`，且 `-c` 选项必须在子命令之前（`git_with_token`，联测 `real_git_push_sends_the_token_to_an_authenticated_server`）；错误信息必须带服务端响应体（`github_api --fail-with-body`）。只断言字符串或只推本地裸仓库路径验不到 argv 与协议细节。 | 2026-12-30 第九轮：`git_with_token` 的两个缺陷使已授权推送在本地必败（助手只回 `password=` → `could not read Username`；`-c` 追加在 `push <url> <refspec>` 之后 → git usage 退出） |
| L12 | `pub fn` 有单测不等于产品可达：每个「完成」的能力必须有产品内调用链（Rust 命令注册 + 前端 `call(...)` + 可见入口），且子进程包装必须显式设置 `stdin(null)`/`stdout(Stdio::piped())`/`stderr(Stdio::piped())`，否则 `wait_with_output()` 读到的永远是空缓冲区（`git status --porcelain` 恒为空 → 从不提交；sftp/curl 错误文本丢失）。守卫：`verify.sh` 3e；回归 `run_capture_pipes_stdout_and_stderr`。 | 2026-12-30 第十一轮：`prepare_github_target` 从无调用点（Publish 不写 workflow、不设 origin）；`run_capture` 未接管道 |
| L13 | 生成给外部系统执行的模板（GitHub Actions workflow、配置片段）必须按对方的解析规则取证，并在真实系统上至少跑一次：`on.push.branches` 只接受字面量（写 `${{ }}` 表达式会得到 0 job 的瞬时 failure，真实 run 52756842457）；starter 是 SCSS，`<0.170` 必须装 extended 版 hugo 才能构建（真实 run 52757481476 `build` job success 验证）。守卫：`verify.sh` 3f；联测 `real_ssh_push_publishes_a_site_on_github`、`real_token_publish_enables_pages_and_publishes`。`actions/configure-pages@v5 enablement: true` 实测也无法用 `GITHUB_TOKEN` 开 Pages（Setup Pages failure，run 52760179394），说明里不承诺做不到的事。 | 2026-12-30 第十一轮真实仓库实跑暴露 |
| L14 | 对外部服务的轮询（OAuth device flow 等）必须区分「传输层失败」与「对方给出的裁决」：curl 超时 / 代理 5xx / 429 保持 pending 继续轮询，只有 OAuth `error` 才终止；同时轮询方必须设 `expires_in` 截止时间，避免永久 pending。守卫：`verify.sh` 3f；回归 `a_dropped_poll_keeps_the_device_code_pending_instead_of_ending_sign_in`。 | 2026-12-30 第十一轮：真实设备码授权在第 266 秒因一次 curl 28 被整次放弃 |
| L15 | 预览 iframe 必须绑定到「被查看对象」自己的 URL，而不是服务器根；凡是前端用来请求本地 Hugo server 的页面 URL，必须由同一份被测规则从内容路径推导（`content::pages::page_url_path`：只剥最后扩展名、`_index`/叶子包取目录、`slug`/`url` front matter 覆盖、小写化），并与真实站点的构建产物 `public/` 对账。守卫：`verify.sh` 3g（禁止再出现 `iframe src="${esc(urlOf(st))}"`）；回归 `page_url_follows_hugo_pretty_urls_and_front_matter_overrides`、`ui/tests/preview.test.mjs`；真实站点 65/65 页对账。 | 2026-12-31 第十二轮 GitHub #2：Split 预览一直停在首页（iframe 写死服务器根），Preview 模式没有 iframe |
| L16 | `titleBarStyle: Overlay` 下窗口内容全部归 WKWebView，任何可拖拽区域必须在 HTML 显式声明 `data-tauri-drag-region`（大面积容器用 `="deep"`，按钮/链接仍为 clickable 不拦），且 capability 必须显式授予 `core:window:allow-start-dragging`（`core:window:default` 只有 `allow-internal-toggle-maximize`）。验收必须用真实窗口几何前后对比（`CGWindowList` 的 X/Y/W/H），只查 DOM 属性验不到权限拒绝对拖拽的静默失败。守卫：`verify.sh` 1c2；真实窗口证据 `screenshots/13`。 | 2026-12-31 第十二轮 GitHub #1：`.app` 窗体不能移动、双击标题栏不最大化 |
| L17 | 站点级应用数据只允许落在 `<site>/.hugokit/`（`site.json`、`credentials.enc`、`build/`、`manifests/`、`snapshots/`）；全局目录只留全局设置与站点注册表。凭据明文不得进入密文文件之外的任何落盘位置、日志或命令输出；密文库必须 AES-256-GCM、0600 原子写、主密钥仅存钥匙串；读取站点设置时不得持注册表锁再重入（`list_sites` 死锁教训）。守卫：`verify.sh` 3h；单测 `app::credentials::tests::*`。 | 2026-12-31 第十三轮：ADR-0006/0007 落地，重构中暴露 `list_sites` 锁重入死锁 |
| L18 | 发布必须且只能走统一管线：Check → Changes（源码段 + 各目的地产物段）→ 一次确认 → 本地提交 →（开关开）源推送 → 各目的地；源推送失败中止全部产物动作；`Show changes before publishing` 设置必须真实生效；结果必须结构化展示而非原始 JSON。每个目的地都必须有产品可达路径（Rust 命令 + 前端调用 + 可操作入口）与至少一个回归测试。守卫：`verify.sh` 3i/3j；`publish::local_dir::tests::*`、`app::git::tests::*`。 | 2026-12-31 第十三轮：两轴发布重构 |

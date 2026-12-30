# Quality Gates / Lint Rules

工程纪律：每修复一个 bug，新增一条 lint rule 或回归测试；用测试与日志/截图验收。

| # | 规则 | 来源 |
|---|---|---|
| L01 | 所有文件写入必须经 `SnapshotStore::capture`；快照失败必须中止写入（返回 Err，不得落盘）。 | ADR-0003 |
| L02 | 所有站点内路径写入必须 `canonicalize` 后仍在站点根目录内；拒绝逃逸符号链接。 | ADR-0003 / changelog 0.3.0 |
| L03 | 凭据仅存 macOS Keychain；代码与测试中禁止将 token/密码写入项目文件或日志。 | ADR-0001 / privacy |
| L04 | GitHub token 仅可附加到规范 `https://github.com/` 开头的 URL，其他主机与重定向一律拒绝。 | changelog 0.3.0 |
| L05 | `clippy::unwrap_used` / `clippy::expect_used` 在核心库为禁止（入口与测试除外）。 | 工程质量 |
| L06 | 前端不直接做文件写入或执行 shell；所有副作用走 Tauri Rust 命令。 | ADR-0001 |
| L07 | Front Matter 解析器必须同时支持单行与多行 JSON 对象（`{...}`），并以花括号配平确定块边界；回归测试见 `content::frontmatter::tests::json_front_matter_updates`。 | 2026-12-30 首次单测暴露的解析遗漏 |
| L08 | `tokio::process::Child::kill()` 返回 Future，必须 `.await`；漏 await 会挂起 `stop` 与测试。回归测试：`tests/integration.rs::server_starts_serves_and_stops`。同时 Starter 站点创建必须 `create_dir_all(static/css)` 后再写文件（2026-12-30 集成测试暴露）。 | 2026-12-30 |
| L09 | 内嵌二进制图像资源（托盘、窗口图标）必须为合法 PNG 且被 `tauri::image::Image::from_bytes` 解码通过；`tests/tray_icon_decode.rs` 守护。手写 PNG 时每行前必须带 filter type 字节，`image` crate 与 `sips` 的容错不同——不能只靠 `sips` 肉眼检查。 | 2026-12-30 托盘图标 128×128 非法 PNG 导致 setup panic（已由 panic hook 记录） |
| L10 | 前端改动后必须 `npm run build` 再 `cargo build`：`generate_context!` 把 `ui/dist` 嵌入二进制，仅重编 Rust 不会刷新资源。用 `ui-heartbeat.txt` 冒烟字段（sites/pages/dom 长度）确认新界面已加载。 | 2026-12-30 调试版显示旧占位页（纯黑）的排查 |
| L11 | 凡带凭据调用外部协议客户端，必须按该客户端**自己的协议**做一次真实往返测试：git 的凭据助手必须用 `git credential fill` 口径回 `username=` 与 `password=`，且 `-c` 选项必须在子命令之前（`git_with_token`，联测 `real_git_push_sends_the_token_to_an_authenticated_server`）；错误信息必须带服务端响应体（`github_api --fail-with-body`）。只断言字符串或只推本地裸仓库路径验不到 argv 与协议细节。 | 2026-12-30 第九轮：`git_with_token` 的两个缺陷使已授权推送在本地必败（助手只回 `password=` → `could not read Username`；`-c` 追加在 `push <url> <refspec>` 之后 → git usage 退出） |

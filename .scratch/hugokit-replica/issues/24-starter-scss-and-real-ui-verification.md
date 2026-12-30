# 24: 关闭最后的简化（Starter 改用 SCSS + Dart Sass）并以真实窗口截图做界面验收

Status: done
Owner: Dev + QA
Feature: F02 / F04 / F10 / F12

## Goal
1. 关闭 PARITY 最后一个明确简化：HugoKit Starter 改回使用 Dart Sass（`assets/css/main.scss` + Hugo Pipes `css.Sass`）。
2. Stop hook 指出前几轮「无显示器会话、窗口截图不可得」的判断有误——本机实为 Aqua 图形会话；用真实窗口截图完成界面验收，修正 REPORT §2/§4。
3. 在真实会话里实测原生通知横幅；对真实 github.com OAuth 设备码端点做可达性探测；不让需凭据的外网项伪装成已测。

## Acceptance / DoD
- Starter 模板用 SCSS，构建需要 Dart Sass；集成测试在真实 Hugo 上构建通过并断言编译产物（指纹 CSS、压缩、无 SCSS 残留、`integrity`）。
- 真实 Dart Sass 经应用自身 `ensure_dart_sass` 装入系统 Hugo 旁并通过 `sass --version`。
- 用发布 `.app` 启动、合成点击操作界面，截图存 `docs/acceptance/screenshots/`，截图反映真实状态且无空白面板。
- `scripts/verify.sh` 输出 `ALL GREEN`，PARITY/REPORT 同步；真实验收发现的问题必须修掉并加守卫。

## Result
- Starter SCSS：删除 `starter/static/css/style.css`，新增 `starter/assets/css/main.scss`（调色板 SCSS 变量 + `@mixin dark-palette` 嵌套，供 `[data-theme=auto|dark]` 复用）；`layouts/partials/head.html`：`resources.Get "css/main.scss" | css.Sass (dict "transpiler" "dartsass" "outputStyle" "compressed") | fingerprint` 输出 `href` + `integrity`；`domain/starter.rs` FILES 换为 `assets/css/main.scss`，`starter_files_cover_every_feature_area` 断言模板含 `css.Sass` + `dartsass` 且无 `static/css`。
- 真实 Dart Sass：新增 `#[ignore]` 测试 `installs_dart_sass_next_to_the_system_hugo`（调 `ensure_dart_sass(Some(hugo))`），实测把 Dart Sass 2.3.0 装到 `/usr/local/bin/sass`（首次因代理 502×5 失败 → curl 重试放宽为 `--retry 12 --retry-delay 3 --retry-max-time 1500`，`curl_bytes` 6 次，重跑 124 s 成功，`sass --version` → `2.3.0`）。`/usr/local/bin` 下的 hugo (0.160.1 extended) 与 sass 同目录，`has_dart_sass` 为真。
- 集成 `creates_starter_site_that_hugo_builds`：断言 `has_dart_sass`、构建为 hugo + `PATH=path_with_hugo_dir(hugo)`；断言 `public/css/main*.css`（指纹名）存在、含 `--accent`/`--card`、无 `@mixin`/`#{` 残留、`index.html` 含 `css/<指纹名>` 且带 `integrity`。
- 真实界面验收（Aqua 会话）：`open -a "dist/HugoKit RS.app" "hugokit-rs://start/demo000001"`，Swift 脚本 CGEvent 合成点击（`click2.swift`，需先 `osascript -e 'tell application "HugoKit RS" to activate'`，否则首击只激活窗口），`screencapture -x -R…` 截窗口后 `sips -Z 1200` 压缩成 JPEG 检视。截图 7 张存 `docs/acceptance/screenshots/`：01 编辑器、02 Split 预览、03 Check 评分、04 Site 配置、05 媒体库、06 Reference 195 条、07 通知横幅。
- **实机发现并修复的缺陷**：Split 预览 iframe 空白。根因：CSP `default-src 'self'` 未含 `frame-src`（iframe 回落到 default-src，localhost:1313 被拦）+ 打包 Info.plist 无 ATS 本地例外。修复：`tauri.conf.json` CSP 增 `frame-src http://localhost:* http://127.0.0.1:*`；`bundle-macos.sh` Info.plist 增 `NSAppTransportSecurity`（`NSAllowsLocalNetworking` + localhost/127.0.0.1 `NSExceptionAllowsInsecureHTTPLoads`）；`verify.sh` 新增 1b 步 grep 守卫。重打包后按同路径复测，iframe 渲染出 SCSS Starter 页面（第 02 张截图）。
- 真实通知：`#[ignore]` 测试 `posts_a_real_notification_banner`（`platform::post_notification`）通过；用同一 `display notification` 脚本触发的横幅出现在通知中心并被截图（第 07 张）。
- 真实 GitHub OAuth 端点：`github::curl_post` 改 `--write-out '\n%{http_code}'` 读状态码 + 响应体，非 2xx 报 `GitHub returned HTTP <code>: <body>`；单测 `curl_post_surfaces_the_http_error_body`（回环 404 JSON）；`#[ignore]` 实测 `real_github_device_endpoint_rejects_unknown_client` 对真实 `https://github.com/login/device/code` 用占位 client_id 得 `HTTP 404 {"error":"Not Found"}`。
- 复验：clippy 0；`cargo test` lib 117 passed + 5 ignored（5 个 ignored 全部手动跑通）+ integration 4 + tray_icon_decode 1；前端 tsc + vite + 12 单测；`scripts/verify.sh` `ALL GREEN`（含 1b 策略守卫）；`.app`/`.dmg` 重打包。
- 诚实边界：真实 GitHub OAuth 授权/Actions runs 与真实 SFTP/FTP 主机需外部凭据与主机，仍未联；PARITY 简化数归 0。

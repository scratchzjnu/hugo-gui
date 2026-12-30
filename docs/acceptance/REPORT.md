# HugoKit RS 验收报告（Issue 20）

> 验收对象：`/Users/ilester/Dev/hugokit-rs`（Rust + Tauri 2 复刻 HugoKit，仅 macOS）
> 对照文档：`docs/research/FEATURE-INVENTORY.md`（F01–F12）
> 验收日期：2026-12-30

## 1. 自动化检查

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 单元测试 | `cd src-tauri && cargo test --lib` | 74 passed, 0 failed |
| 集成测试（真实 Hugo） | `cargo test --test integration` | 4 passed（探测、Starter 建站并构建、隔离 Check 评分、Server 起停 + HTTP 探活） |
| 资源回归测试 | `cargo test --test tray_icon_decode` | 1 passed（内嵌托盘 PNG 解码为 22×22 RGBA） |
| Lint | `cargo clippy --all-targets` | 0 warning |
| 前端类型 | `cd ui && npx tsc --noEmit` | 通过 |
| 前端产物 | `npm run build` | `ui/dist` 生成（JS ≈ 49.7 KB，CSS ≈ 8.4 KB） |

单测分布：app 17（platform 4 / update 5 / urlscheme 5 / reference 2 / diagnostics 1）、check 6（fixes 4 / health 2）、config 6（edit 3 / theme 3）、content 11（frontmatter 4 / media 3 / pages 4）、domain 8（paths 2 / site 3 / snapshot 3）、hugo 13（command 3 / detect 3 / install 3 / log 2 / server 2）、publish 13（github 4 / manifest 4 / sftp 3 / tests 2）。

## 2. 桌面启动与端到端冒烟

环境：Intel Mac + macOS 26.x，无显示器会话（`list_screens()` 为空，`screencapture` 返回 `could not create image from display`），因此**窗口像素截图不可得**，改用可验证的替代证据：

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

`./scripts/verify.sh` 串联 clippy → cargo test → 前端 tsc/vite → release 构建 → 桌面冒烟（临时真实站点 + `hugokit-rs://start/<id>` 启动 + 端口探测 + 首页/文章页 HTTP 探活 + UI 心跳）。2026-12-30 复跑结果：

```
clippy clean / cargo test 74+4+1 passed / tsc + vite build ok / release build ok
2026-12-30T07:47:14Z  boot-ok sites=1 pages=1 targets=0 crash=none dom=2413 selected=verify000001
hugo server port: 1313
home http=200  post http=200  home lists post: ok  post body rendered: ok
```

## 3. 功能清单对照（F01–F12）

| 域 | 状态 | 说明与证据 |
| --- | --- | --- |
| F01 Hugo 探测与自动配置 | 完成 | 5 路径 + which、版本解析、Homebrew 优先安装或 GitHub extended 校验安装、Dart Sass；测试 `hugo::detect/install` + 集成 `detects_real_hugo_binary` |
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
| F12 检查与修复、发布、设置 | 完成（有联外网限制，见 §4） | Check 评分、9 类 Fix（diff 预览+快照）、GitHub Pages 双策略、SFTP/FTP 增量、多目标并行发布、设置/菜单栏/通知/崩溃报告/Reference/诊断/更新检查/URL scheme |

## 4. 偏差与未做实机验证项

| 项 | 状态 | 原因与替代验证 |
| --- | --- | --- |
| 窗口像素截图 | 未取得 | 会话无显示器（非应用缺陷）。以窗口枚举 + UI 心跳 + HTTP 探活替代；见 §2 |
| 菜单栏图标视觉状态 | 未截图 | 同上；图标解码、菜单构建、状态切换代码经编译与 `app::platform` 单测 |
| 原生通知弹窗 | 未实际弹出 | 以 `applescript_for_notification` 转义单测 + `NotificationSettings` 门控单测覆盖；系统层面依赖 osascript，失败仅静默降级 |
| GitHub OAuth device flow 与真实远端推送 | 未联外网 | 需真实 GitHub Client ID 与账号授权（`HUGOKIT_GITHUB_CLIENT_ID`）。已覆盖 workflow 生成、URL/token 白名单、脱敏等纯逻辑单测 |
| SFTP/FTP 真实远端上传 | 未做实机 | 需要目标主机与 sshpass。已覆盖 manifest 差异、上传顺序、删除重试、协议解析单测；命令层实现完整 |
| Sparkle 式自动替换安装 | 部分 | 改为"检查→release notes→确认→下载 DMG 并打开"，由用户拖入 Applications；未签名应用不能静默自更 |
| Sparkle appcast / 系统画像禁用 | 符合 | 更新检查仅带通用 User-Agent，无任何设备或用户标识 |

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

`docs/QUALITY-GATES.md` 记录 L01–L08，每条来自一次真实缺陷（快照失败拒写、路径逃逸、凭据 Keychain、token 仅规范域名、tokio kill 必须 await、多行 JSON front matter、starter 创建缺 `static/css` 目录、托盘图标 PNG 合法性）。

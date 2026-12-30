# 23: 适配 Hugo 0.170+ 发布结构（.pkg 安装、Dart Sass 注入）并关闭剩余简化项

Status: done
Owner: Dev + QA
Feature: F01 / F02 / F04 / F05

## Goal
1. 修复安装器对当前 Hugo 发布的失效：v0.170.0 起官方取消 extended 版，macOS 只发布 universal `.pkg`，不再发布 `.tar.gz`；超过 HTTP/2 代理抖动时 300s 下载超时也不够。
2. 让 Dart Sass 真正可供服务 / Check / 发布构建使用（下载到 Hugo 同目录后此前只有 server 注入 PATH，且从不在需要时自动下载）。
3. 关闭 `docs/acceptance/PARITY.md`「统计」余下简化中可做的三项：`.pkg` 安装、短代码参数提示、拖图按指针落点插入。

## Acceptance / DoD
- 资产选择覆盖旧版 extended `.tar.gz` 与新版 `.pkg`；`.pkg` 无 root 解包且有自动化测试（`pkgbuild` 现造包真跑）。
- 所有 Hugo 调用点走同一 PATH 注入；站点含 SCSS/Sass 时启动服务、Check、发布前自动补齐 Dart Sass，失败不阻断。
- 短代码补全显示模板 `.Get` 参数；拖图插入在指针处光标而非旧选区；均有 Rust 或 node 测试。
- `scripts/verify.sh` 输出 `ALL GREEN`；PARITY.md 与 REPORT.md §2.5 同步。

## Result
- `hugo/install.rs`：`macos_asset_candidates` 六候选（extended tar.gz → extended pkg → `hugo_<v>_darwin-universal.pkg` → 普通 tar.gz）、`pick_macos_asset`、`MacPackage`；`extract_binary_from_pkg` 用 `/usr/sbin/pkgutil --expand-full` 于临时目录解包，仅取 `Payload` 下名为 `hugo` 的普通文件，chmod 755 后暂存校验再 rename；`curl_download` 超时 1800s、`--retry 3 --retry-delay 2`。测试 +2（`macos_asset_prefers_extended_targz_then_falls_back_to_pkg`、`extracts_binary_from_pkg_without_root`）。
- Dart Sass：`site_needs_sass`（项目 + themes 下 `.scss`/`.sass`，跳过 `.git`/`node_modules`/`public`/`resources`/`.hugokit`，深度 8）、`ensure_sass_for_site`；`start_server`（`spawn_blocking`）、`run_check_cmd`、`publish_one` 调用；`path_with_hugo_dir` 移入 `hugo/command.rs`，服务 / 隔离 Check / GitHub BuiltSiteBranch / Host 发布四处注入；UI 安装后调用 `hugo_ensure_sass`，版本行仅在 extended 时显示标记。测试 +2。
- 短代码参数提示：`pages::shortcode_params`（`.Get "name"` / `.Get N`，顺序去重）、`site_shortcode_specs`（项目覆盖主题、主题按名排序）、`site_completions_cmd` 返回 `params`；TS `shortcodeHint` → `site shortcode · src, alt, #0`。测试 +2 Rust、+1 node。
- 拖图落点：`ui/src/drop.ts` `dropPointInRect`（物理像素 ÷ dpr、矩形判定、非法负载回退）、`caretIndexFromRange`（仅 textarea 或文本节点，钳制边界）；`main.ts` 在导入 await 前用 `caretRangeFromPoint`/`caretPositionFromPoint` 捕获偏移并按该位置 `setRangeText`。node 测试 +3（`ui/tests/drop.test.mjs`）。
- Dart Sass 分发结构：联网实跑发现归档里的 `sass` 是启动脚本（`exec "$DIR/src/dart" "$DIR/src/sass.snapshot"`），原实现只复制 `sass` 导致运行失败；改由 `unpack_dart_sass` 整目录解包到临时区 → 复制到目标目录暂存 → 逐项移入（替换旧安装），测试 `unpack_dart_sass_installs_launcher_with_its_runtime`（合成归档真实执行）。
- Dart Sass 资产名/校验：实测 `sass/dart-sass` 资产为 `dart-sass-<tag>-macos-<arch>.tar.gz`（原名用下划线，永远匹配不到）且无 `checksums.txt`；改为连字符优先/下划线回退，`GithubAsset.digest` + `verify_asset_digest`（`sha256:` 摘要）校验，二者皆无则拒绝；新增 `dart_sass_picks_hyphenated_asset_and_verifies_digest` 与 `#[ignore]` 联网测试 `downloads_and_verifies_dart_sass_for_this_arch`（真实下载→校验→解包→`sass --version`，已手动跑通）。
- 真实 `.pkg` 实测：完整下载 `hugo_0.173.2_darwin-universal.pkg`（42,784,675 字节，sha256 `c822d34d…103a` 与官方 checksums 一致），`HUGOKIT_REAL_PKG=… cargo test --lib extracts_binary_from_downloaded_real_pkg -- --ignored` 通过：解包结构 `expanded/Payload/hugo`，执行输出 `hugo v0.173.2-7d9b685… darwin/amd64 … VendorInfo=gohugoio`。
- curl：`--http1.1 --retry-all-errors`（代理 HTTP/2 framing 中断与 502 实测），下载重试 5 次、超时 1800s。
- 复验：clippy 0；`cargo test` lib 116 + 2 ignored（`extracts_binary_from_downloaded_real_pkg` 与 `downloads_and_verifies_dart_sass_for_this_arch` 均手动跑通）+ integration 4 + tray_icon_decode 1；前端 tsc + vite + 12 项单测；`scripts/verify.sh` `ALL GREEN`（心跳 `boot-ok sites=1 pages=1 targets=0 crash=none drop=true dom=3224`，1313 首页/文章 200）；`.app`/`.dmg` 重打包。
- 剩余诚实标注：真实外网凭据类（GitHub OAuth App、Actions runs、SFTP/FTP 主机）仍未联（见 REPORT §4）；唯一保留的简化是 Starter 纯 CSS 不依赖 Sass。

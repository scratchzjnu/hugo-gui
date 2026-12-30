# 21: 关闭 F01–F12 对照表中最后一轮未闭环项

Status: done
Owner: Dev + QA
Feature: F04 / F05 / F09 / F10

## Goal
把 `docs/acceptance/PARITY.md`「统计」里列出的 6 项未闭环逐一实现并加回归测试：编辑器 `[[`/`{{` 内联补全；拖拽导入与拖图插入；F09 的 YAML 引号、重复表/缺括号、LibSass→Dart Sass、workflow/gh-pages 冲突切换 4 类修复；发布取消终止子进程；FTP 每 50 文件合并登录；4 项 GitHub 只读 finding。

## Acceptance / DoD
每项均有自动化测试守护；`scripts/verify.sh` 输出 `ALL GREEN`；PARITY.md 与 REPORT.md 同步更新；未联外网部分如实标注。

## Result
- F04 补全：`ui/src/complete.ts` 纯函数 + `main.ts` 弹层（↑↓/Tab/Enter/Esc/点击）；`ui/tests/complete.test.mjs` 5 项通过，已纳入 `npm test` 与 verify.sh 步骤 3。
- F05 拖拽：`media::import_dropped` + `import_media_cmd` + 前端 `installFileDrop`（Tauri `onDragDropEvent`）；测试 `dropped_files_import_to_library_or_beside_the_page`；冒烟心跳 `drop=true`。
- F09 修复：`config-syntax`、`yaml-quotes`、`libsass`、`workflow-conflict`；新增 `SnapshotStore::delete_file`（可 restore）；5 个 fixes 测试 + `delete_file_is_reversible`。
- F09 只读 finding：`github-pages-url-mismatch`、`github-remote-mismatch`、`github-workflow-conflict`、`github-branch-mismatch`；3 个 health 测试 + `config_lint_repairs_only_what_it_can_verify`。
- F10 取消：`publish/cancel.rs`（SIGTERM 子进程、取消后拒启新子进程）；sftp/curl/git 全走 `run_capture`；UI `Cancel Publish`；测试 2 项。
- F10 FTP 批量：`Transport::upload_batch` + `FTP_BATCH_SIZE=50` + `curl_batch_config`；测试以 `file://` 真跑 curl 验证单次调用多上传，另有分块计数测试。
- 复验：clippy 0 警告；cargo test lib 101 + integration 4 + tray_icon_decode 1；前端 tsc + vite + 5 项单测；release 构建；冒烟 `ALL GREEN`。
- 未联外网：GitHub OAuth 设备码流程、Actions 远端 runs 轮询、真实 SFTP/FTP 主机（仍以单测 + 本地裸仓 + curl file:// 替代验证）。

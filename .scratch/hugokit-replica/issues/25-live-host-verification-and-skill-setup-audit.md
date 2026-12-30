# 25: 把剩余「需外网/远端」项实机做实（真实 SFTP / FTPS / api.github.com / 钥匙串），并复核技能包配置

Status: done
Owner: Dev + QA
Feature: F10 / F12

## Goal
1. Stop hook 指出第六轮报告仍把真实 SFTP/FTP、真实 Actions runs、真实 GitHub 设备码授权列为未实测——逐项用真实协议服务器或真实公网端点实做，找出并修掉只在真机上才暴露的缺陷。
2. 复核 `setup-matt-pocock-skills` 配置产物并加守卫，使之可随 `verify.sh` 重复验证。

## Acceptance / DoD
- `scripts/live-hosts/run.sh` 一条命令拉起本地真实 SFTP（paramiko）与显式 TLS FTP（pyftpdlib）服务器，跑 `tests/live_hosts.rs` 的 `#[ignore]` 实机测试；客户端只走应用自身代码路径（`/usr/bin/sftp`、`/usr/bin/curl`、`/usr/bin/security`）。
- 实机暴露的缺陷逐个修复并带回归测试或脚本守卫。
- 不修改用户 `~/.ssh` 下任何文件。
- `scripts/verify.sh` 输出 `ALL GREEN`（含新增 1c 技能包配置检查）。

## Result
- 新增 `scripts/live-hosts/{sftp_server.py,ftps_server.py,run.sh}` 与 `src-tauri/tests/live_hosts.rs`：`publishes_incrementally_to_a_real_sftp_server`、`publishes_incrementally_to_a_real_ftps_server`（含 53 文件跨 2 次登录批量）、`real_github_actions_runs_api_reports_a_real_run`、`keychain_round_trips_the_github_token` 均通过；`github_device_flow_authorizes_a_real_account` 需已注册 OAuth App 与人工批准，留作人工验收。
- 修复：`sftp_mkdir_batch`（macOS sftp 无 `mkdir -p`）；`ftp_delete_target`（DELE 后 HEAD 已删文件必报 (78)；550/no such file 视为已删）；`known_hosts_file`（主机密钥改存应用数据目录，不写用户 `~/.ssh/known_hosts`）；`github_api` 空 token 不发 Authorization 并 `--retry 3 --retry-delay 2`。
- `scripts/verify.sh` 增 1c 步：`docs/agents/*`、`AGENTS.md` 块、`GLOSSARY.md`、ADR ≥4、`.scratch/hugokit-replica/issues/NN-*.md` ≥24 且全部带 `Status:`、技能软链存在。
- 证据写入 `docs/acceptance/REPORT.md` §2.7 与 §4、`docs/acceptance/PARITY.md` F10 行与「统计」。

# 16: SFTP/FTP 增量发布

Status: done
Owner: RELEASE
Feature: F16

## Goal
目标字段（协议、host、port、user、password/SSH key、remote path、public URL、name）；Test Connection；密码存 Keychain、SFTP 密码需 sshpass；FTP 走 curl（TLS1.2、每 50 文件登录一次）；智能同步 manifest（SHA-256+目标坐标）；.htaccess/.htpasswd 优先、dotfiles 上传、排除 .DS_Store 与 ._*；失败删除下次重试；Live HTTP 探活；多目标并行/暂停/Publish Here/Try Again。

## Acceptance / DoD
以本地 mock/测试服务器验证 diff 清单、manifest、上传顺序、删除重试与凭据隔离。

## Comments

## Result
- 已实现：`publish/manifest.rs`（`TargetCoordinates`、`SyncManifest` 文件→sha256、坐标变化全量重发、`plan_changes`、`upload_order` .htaccess/.htpasswd 优先、`is_excluded` .DS_Store/._*、failed_deletes 重试）；`publish/sftp.rs`（Protocol/SFTP 走 sshpass/sftp 批处理、FTP 走 curl `--ssl-reqd --tlsv1.2`、`test_connection`、`publish_with_transport` 增量上传+删除、`persist_manifest` `.hugokit/ftp-manifest-*.json`）；`publish/mod.rs`（`active_targets` 跳过暂停目标、`publish_many` 并行互不阻塞）。
- 测试：`publish::manifest`(4)、`publish::sftp`(3)、`publish::tests`(2)。命令层 `publish_target_cmd`/`publish_all_cmd` 已接通（并行，按目标记录 last_status/last_published_at 并触发通知），UI 提供 Publish Here / Publish to All / Try Again(failed)。

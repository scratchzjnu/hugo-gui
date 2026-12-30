# 10: 快照、历史与两级撤销

Status: done
Owner: ARCH
Feature: F10

## Goal
写前快照统一 API（快照失败拒绝写入）；Application Support 目录按站点存储，不进仓库；每次操作记录操作名、逐文件原内容、diff；History 列表、Copy Diff、Undo File、Restore（回滚前再快照）；每站点开关与保留份数（默认 50，仅当所有文件都有更新副本时淘汰）；页面 Versions 复用快照源。

## Acceptance / DoD
快照失败注入测试、Undo File 与整体 Restore 可撤销、淘汰策略单测。

## Comments

## Result
- 已实现：`domain/snapshot.rs`（`SnapshotStore` 存 `~/Library/Application Support/hugokit-rs/snapshots`，`write_file`/`write_batch` 先备份后写、备份失败返回 `AppError::Snapshot` 拒绝写入、`Operation{id,label,created_at,changes}`、`undo_file`、`restore`（回滚前再快照）、`list_operations` 时间倒序、`prune` 保留份数）；页面保存/配置保存/主题切换/修复/分类重命名/媒体重命名等均走该层；UI Site›History 支持 Copy Diff、Undo File、Restore、页面 Versions。
- 测试：`domain::snapshot`(3，含失败注入、回滚可撤销、淘汰策略)。

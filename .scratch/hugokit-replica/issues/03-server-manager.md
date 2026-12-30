# 03: Hugo Server 进程与端口管理

Status: done
Owner: RUNTIME
Feature: F03

## Goal
按站点启动/停止/重启 hugo server；首个 1313 后续自动寻空闲端口；冲突提示下一个可用端口；外部同项目 Hugo server 检测与观察（PID、不误停）；内容标志（--buildDrafts/--buildFuture/--buildExpired/--disableFastRender/--bind 0.0.0.0）与本地 --baseURL 覆盖；运行中改配置自动重启；退出恢复上次运行服务（可关闭）；Clear Cache 与 Clean public/（服务运行时拒绝）；Open in Browser；本机 IPC 启停。

## Acceptance / DoD
真实启动/停止/重启 hugo server 并 HTTP 探活；端口冲突与外部 server 识别单测；进程退出不残留孤儿。

## Comments

## Result
- 已实现：`hugo/server.rs`（ServerManager、`port_is_free`/`next_free_port`、外部同项目 server 观察 `ObservingExternal`、端口冲突返回 `Conflict`、冲突自动换下一个空闲端口并 Warn、tokio 进程保护 `kill_on_drop`、`stop()` await kill+wait、`stop_all`、意外退出入队供通知）、`hugo/command.rs` 的 server 参数（`--baseURL http://localhost:{port}/`、drafts/future/expired/disableFastRender/bind）。
- 测试：`hugo::server`(2)、`cargo test --test integration server_starts_serves_and_stops`（真实起停 + HTTP 探活）。
- 冒烟：以 `hugokit-rs://start/smoke0000001` 启动应用并占用 1313 时，服务器自动改用 1314（`lsof` 证实），`curl http://localhost:1314/` 与 `/posts/hello/` 均 200 且内容正确（实时重建生效）。

# 30: 设备码轮询遇到传输层抖动不再丢弃仍然有效的授权码，前端按 expires_in 截止

Status: done
Owner: Dev + QA
Feature: F12

## Goal
真实设备码授权联测（Client ID `Ov23li…`，user code `F4BB-C161`）跑到 266 秒时，在一次 curl 28 超时 + HTTP/2 framing 错误 + 代理 CONNECT 502 上 panic 退出，Keychain 无 token。当时授权码仍在有效期内。根因不在网络，而在「一次轮询失败 = 整次登录失败」：`poll_device_token_with` 把传输错误当 OAuth 裁决抛出，前端 catch 到错误就清掉 `S.githubAuth` 停止轮询。

## Acceptance / DoD
- 传输层失败（curl 无法完成请求、GitHub/代理 5xx、429）在一次轮询中视为 pending，不抛错。
- 真正的 OAuth 裁决（`expired_token` / `access_denied` / `unauthorized_client` …）仍报错且文案可执行。
- 前端不得无限轮询：超过 `expires_in` 自动停止并提示重新发起。
- 新增单测与 `verify.sh` 守卫。

## Result
- `publish::github::is_transient_poll_failure(&AppError)`：`GitHub request failed:`（curl 传输错误）或 `GitHub returned HTTP 5xx/429` → true；`poll_device_token_with` 命中时返回 `Ok(None)`（保持 pending）。
- UI `startGithubSignIn`：`S.githubAuth = { ...device, deadline: Date.now() + (expires_in || 900) * 1000 }`；`scheduleGithubPoll` 每次 tick 先判 `Date.now() > device.deadline` → 清 `S.githubAuth`、toast `GitHub sign-in expired — start again for a new code`、`render()`。
- 单测 `a_dropped_poll_keeps_the_device_code_pending_instead_of_ending_sign_in`：502 → pending；200 `authorization_pending` → pending 且两次请求都真实发出；连接被拒的端口 → pending，不抛错。原有 `terminal_poll_errors_say_what_happened` 仍断言 expired/denied/unknown 报错。
- `verify.sh` 3f 守卫两处（`is_transient_poll_failure(&e) => return Ok(None)`、`GitHub sign-in expired`、deadline 计算式）。
- 真实设备码联测在修正后重新发起；用户批准 `174D-BA29` 后测试通过：`authorized as scratchzjnu`，token 写入登录钥匙串（had_token_before=false）。
- 复验：lib 144 passed + 6 ignored；`verify.sh` ALL GREEN。

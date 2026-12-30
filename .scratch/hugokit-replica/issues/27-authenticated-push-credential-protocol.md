# 27: 按 git 真实协议验证「已授权之后」的推送路径（凭据助手 + -c 位置 + 提交身份 + API 错误体）

Status: done
Owner: Dev + QA
Feature: F10

## Goal
Stop hook 指出真实 GitHub OAuth 设备码授权仍缺账号持有人的浏览器批准。批准之前可以先回答一个更硬的问题：**假设 token 已经拿到，推送、写入 workflow、轮询 Actions 这条代码路径真能跑通吗？** 此前所有推送测试都推本地裸仓库路径，从未经过 `git_with_token` 的 HTTPS 凭据路径。

## Acceptance / DoD
- 按 git 自己的凭据协议验证助手输出与 argv 顺序，不再只断言字符串。
- 带 token 的 `git push` 对一个**要求 Basic 认证的真实 git smart-HTTP 服务端**（真 `git-http-backend`）跑通；错 token 必须被服务端 401 拒绝且分支不被创建；日志不得出现明文 token。
- 无 git 身份（全新 Mac）时提交不得停在 `Author identity unknown`。
- `scripts/verify.sh` ALL GREEN；`scripts/live-hosts/run.sh` 全绿；文档记录。

## Result
- 缺陷 1：`git_with_token` 的凭据助手只回 `password=$GIT_TOKEN`。对无用户名的 `https://github.com/<owner>/<repo>.git`，git 直接 `fatal: could not read Username for 'https://github.com': terminal prompts disabled`（128），凭据从未发出。修：`credential_helper()` 同时回 `username=x-access-token`（`TOKEN_USERNAME`）与 `password=$GIT_TOKEN`，`git_with_token` 公开。
- 缺陷 2：`cmd.args(args)` 之后才追加 `-c credential.helper=…`，实际 argv 为 `git push <url> <refspec> -c …`，git 按 `push` 参数解析并打印 usage 退出。修：带 token 时先写 `-c` 再写 args。
- 缺陷 3：无 git 身份时 `git commit` 报 `Author identity unknown`（`user.useConfigOnly=true` 即可复现）。修：`git_has_identity` + `commit_args` 回退 `-c user.name=HugoKit RS -c user.email=hugokit@users.noreply.github.com`，用户身份优先。
- 缺陷 4：`github_api` 的 `--fail` 丢弃响应体，匿名配额耗尽只剩 `error: 403`。改 `--fail-with-body` 并把响应体拼进错误（`github_api_error_carries_githubs_own_explanation`）。
- 单测：`credential_helper_answers_git_with_a_username_and_the_token`（git 自己的 `git credential fill`）、`git_with_token_passes_its_options_before_the_subcommand`、`github_api_error_carries_githubs_own_explanation`、`publish_commit_falls_back_when_git_has_no_identity`；`publish::github` 19（17 passed + 2 ignored）；lib 127 passed + 6 ignored。
- 联测：`scripts/live-hosts/git_auth_server.py`（真 `git-http-backend` + Basic 认证 + 请求日志）与 `tests/live_hosts.rs::real_git_push_sends_the_token_to_an_authenticated_server`：错 token → `AUTH_OK=0`、分支未建；对 token → `AUTH_OK=1`、`refs/heads/main` == 本地 HEAD、树含 workflow；日志无明文 token。`run.sh` 5 passed。
- Actions 联测支持 `HUGOKIT_LIVE_GITHUB_TOKEN`；匿名 IP 60/h 耗尽时打印 SKIPPED 并返回（实测耗尽一次，重置后重跑通过：run 52746698272，`action_required` → `failed (action_required)`）。
- `verify.sh` 新增 3c 步守卫；`docs/QUALITY-GATES.md` 增 L11；REPORT §2.9、§4 与 PARITY F10/统计已更新。
- 仍未执行：真实 GitHub 账户的设备码批准（需用户 OAuth App 的 Client ID + 浏览器 Approve）及随后对真实仓库的推送 / workflow 写入。

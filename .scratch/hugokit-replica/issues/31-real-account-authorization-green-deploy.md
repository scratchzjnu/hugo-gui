# 31: 真实账号授权闭环——设备码获批、token 开启 Pages、两条发布路径都跑到绿色部署

Status: done
Owner: Dev + QA
Feature: F12

## Goal
issue 29 把发布推到「build job success、deploy 因 Pages 未开启失败」，只剩需要账号凭据的一步。用户批准设备码后，用真实 token 把 Pages 开启，并让 SSH 与 token 两条发布路径都在真实仓库上以 `build` + `deploy` 全步 success 结束、线上站点可访问。

## Acceptance / DoD
- 真实设备码批准后：token 进入登录钥匙串（`github-token`/`hugokit-rs`），`GET /user` 返回账号。
- 用应用自身代码（`prepare_github_target` 的 Pages API 调用）在真实仓库开启 Pages，`build_type=workflow`。
- 真实仓库上存在绿色 run（两个 job 都 success），应用判定 `ok=true` / `Published`，线上 URL 返回 200 且是本应用生成的页面。
- 新增可复跑联测；`verify.sh` ALL GREEN；文档/质量门槛/记忆更新并提交。

## Result
- 设备码：`github_device_flow_authorizes_a_real_account`（Client ID 用户的 `Ov23li…`，user code `174D-BA29`）经用户批准后通过：`authorized as scratchzjnu`，token 由应用的 `poll_device_token` 写入钥匙串（`security find-generic-password -a github-token -s hugokit-rs` 有项）。`GET /user` 用钥匙串 token 返回 `scratchzjnu`。
- Pages：token 路径 `prepare` 调 `GET /repos/scratchzjnu/hugo-gui/pages` 404 → `POST` `{"build_type":"workflow"}` 201；随后 `GET …/pages` 返回 `build_type: "workflow"`, `html_url: "https://scratchzjnu.github.io/hugo-gui/"`。
- 负向实验（已回滚）：workflow 加 `actions/configure-pages@v5` + `enablement: true` 让 `GITHUB_TOKEN` 自行开启 Pages → run 52760179394 `Setup Pages` failure、deploy skipped；说明 `GITHUB_TOKEN` 权限不足以创建 Pages，模板不保留该步骤。
- 真实 run：
  - SSH 路径（Pages 已开后推 `e993edb`）：run **52761927985** `success`，`build` 与 `deploy` 全步 success；应用 `ok=true` `Published`；`https://scratchzjnu.github.io/hugo-gui/` → 200，`<title>HugoKit RS live publish</title>`。
  - token 路径（代理恢复窗口内）：run **52762502669** `success`，`build` + `deploy` 全步 success，`live_ok=Some(true)`，站点 200。
- 新联测 `real_token_publish_enables_pages_and_publishes`（`HUGOKIT_LIVE_GITHUB_REPO=scratchzjnu/hugo-gui`，token 取自 `load_github_token()` 钥匙串）：先 SSH 克隆历史（HTTPS clone 首次遇代理 `CONNECT 502`），再 `prepare_and_publish_github_pages(root, target, Some(token))`；断言 `Pushed to main`、`ok=true`、`message == "Published"`、Pages `build_type == workflow`、run `conclusion == success`、每个 job `conclusion == success`、站点 200 且含 `Home`。
- 联测可重复性：内容写时间戳保证每次都有新提交（否则 `Nothing new to commit` 不会触发新 run）；「Pages 无 token 检查不了」的 prepare 文案改为不撒谎的措辞（`verify.sh` 3f 同步）。`run.sh` 默认 skip 三个需真实仓库/人工批准的测试 → 7 passed + 3 skipped（三者单独跑均通过）。
- 网络注记：本机出口对 github.com 的 HTTPS 偶发 `CONNECT tunnel failed 502`（代理）与 `Recv failure: Operation timed out`（直连），token 路径的 HTTPS 推送重试后在恢复窗口内成功；协议层已由 `git-http-backend` 联测独立验证。
- `scripts/verify.sh` ALL GREEN（144 lib passed + 6 ignored，30 → 31 issues）；`.app`/`.dmg` 重打；REPORT §1/§2.11/§4/§6、PARITY 第十一轮、QUALITY-GATES L13 更新。

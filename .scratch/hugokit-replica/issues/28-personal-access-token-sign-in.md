# 28: 个人访问令牌登录——不注册 OAuth App 也能凭真实 token 登录，真窗口实测 401 回显

Status: done
Owner: Dev + QA
Feature: F10

## Goal
Stop hook 仍指真实 GitHub 授权未验，而用户在注册 OAuth App 时被 Redirect URI 卡住。与其等，不如给出第二条不依赖 OAuth App 的登录路径：粘贴一枚有效的 Personal Access Token。有效凭据一旦到手，后续链路（`GET /user` → Keychain → `git_with_token` → workflow 轮询）前几轮都已逐段做实。

## Acceptance / DoD
- 令牌先校验、后落盘：格式事故零请求拒绝；其余交真实 `GET /user` 裁决；被拒时钥匙串与设置不变。
- 设置页可见入口 + 输入掩码 + 成功后刷新状态与登录名。
- 真窗口实测对真实 api.github.com 至少一条拒绝回显，并留下截图。
- `scripts/verify.sh` ALL GREEN（新增 3d 守卫）；`run.sh` 5 passed。

## Result
- `publish::github::verify_personal_token(token)`：trim；空串 → `Paste a GitHub token first`；含白空格 → `A GitHub token never contains spaces or line breaks…`；否则 `signed_in_account`，错误 `GitHub rejected the token: <去掉一层 network error: 的原因>`。
- 命令 `github_sign_in_with_token(token)`：校验通过 → `store_github_token(token.trim())` → `{signed_in, login, name}`；`mod.rs` 注册。
- UI：`githubSectionHtml` 未登录时渲染 `<details id="gh-pat">`（classic `repo`+`workflow` / fine-grained Contents+Workflows+Pages 读写说明、`#set-gh-token` type=password、`#github-token-signin`）；`signInWithGithubToken()` 成功后清空输入、`refreshGithub()`、toast 登录名、`render()`。
- 单测 `personal_token_is_verified_against_github_before_use`（4 种粘贴事故零请求；回环 200 账号；回环 401 请求为 `GET /user` 且带 `Authorization: Bearer …`，错误含 `rejected`/`401`/`Bad credentials`，`network error:` 恰一次）。
- 真窗口（重编重打 `.app`，主屏 @2x，CGEvent + Vision OCR 定位）：Settings → 展开折叠块 → 键入占位令牌（掩码）→ 点击 `Sign in with Token` → toast `network error: GitHub rejected the token: curl: (22) The requested URL returned error: 401: { "message": "Bad credentials", "documentation_url": "https://docs.github.com/rest", "status": "401" }`；状态仍 Not signed in。证据 `docs/acceptance/screenshots/10-personal-token-signin-rejected-401.jpg`。
- 测后核对：钥匙串无 `github-token` 项；`settings.json` 与 `/tmp/hktool/settings.before-pat.json` diff 一致；应用已退出。踩坑记录：每次合成点击前必须重新 `osascript activate`，否则前一条命令的截图/终端抢前台，点击落空。
- `verify.sh` 3d 守卫（mod.rs 注册、commands 函数、`verify_personal_token(&token)` 调用、前端 `call("github_sign_in_with_token")` 与 `#github-token-signin`）。
- 计数：lib 128 passed + 6 ignored（publish 36 / github 20）；live run.sh 5 passed。
- 未执行：有效凭据（OAuth App Client ID 批准设备码 或 有效 PAT）下的真实账号状态、真实仓库推送与 workflow 写入。

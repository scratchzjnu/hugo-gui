# 26: GitHub 登录做成应用内可用（client id 存设置 + 设置页 GitHub 区），真窗口实测并修 toast 可见性

Status: done
Owner: Dev + QA
Feature: F10

## Goal
1. 第七轮后登录命令只有后端、界面无入口，client id 只能取环境变量——双击启动的 `.app` 继承不到，实际无法登录。补齐可用入口并在真实窗口验证。
2. Stop hook 要求的真实 GitHub 设备码授权缺两样外部条件：已注册 OAuth App 的 client id 与账号持有人在浏览器批准。本轮把缺凭据时的一切路径做实、报错可见，并把人工验收缩到只差一次批准。

## Acceptance / DoD
- 用户在 Settings 粘贴自己的 OAuth App Client ID 即可发起设备码登录；设置落盘 `settings.json`。
- 登录状态显示 GitHub 登录名（`GET /user`）；网络失败不误报登出。
- 错误在模态未关闭时也可见（toast 缺陷修复有守卫）。
- `scripts/verify.sh` 输出 `ALL GREEN`；真窗口截图入 `docs/acceptance/screenshots/`。

## Result
- `AppSettings.github_client_id` + `github_set_client_id`；`github::client_id_from`（env → 设置 → 报错）；`start_device_flow_with` / `poll_and_store_with` 公开；`signed_in_account`（`GET /user` → `login`/`name`）；`github_start_auth` / `github_poll_auth` / `github_account_status` 改为接 `State`。
- UI：设置页 GitHub 区（状态、Client ID 输入、Sign in、user code + 打开浏览器 + 复制 + Cancel、Sign Out，按 `interval` 顺序轮询）；`renderToast` 自行切 `display`（原缺陷：无重绘时 toast 不可见）；`verify.sh` 新增 3b 步守卫。
- 真窗口实测（`dist/HugoKit RS.app`，第二屏）：未填 id → toast「GitHub sign-in is not configured…」（`09-github-signin-not-configured.jpg`）；填占位 id → 设置落盘、应用经真实 `github.com/login/device/code` 得 `HTTP 404 {"error":"Not Found"}` 并显示（`08-github-signin-real-404.jpg`）；测后清掉占位 id，未写入 token。
- 顺手修一处测试偶发失败：`finds_ports_and_conflicts` 不再断言 drop 后端口仍空闲（并行测试会抢到该临时端口）。
- 单测 `client_id_comes_from_env_first_then_saved_settings`、`account_status_reads_the_login_from_the_user_endpoint`；lib 123 passed + 6 ignored。
- 证据写入 `docs/acceptance/REPORT.md` §2.8 与 §4、`docs/acceptance/PARITY.md` F10 行与「统计」。

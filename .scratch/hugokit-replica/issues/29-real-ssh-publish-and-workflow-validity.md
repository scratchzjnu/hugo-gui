# 29: 真实 GitHub 仓库发布闭环——SSH 密钥身份、prepare 真正被调用、run_capture 管道、workflow 模板被真实校验

Status: done
Owner: Dev + QA
Feature: F12

## Goal
Stop hook 指出：没有任何一次真实仓库（github.com）的推送 / workflow 写入被验证。用户已提供本机 SSH 私钥即身份（`~/.ssh/id_rsa_github` → GitHub 账号 `scratchzjnu`）与一个空仓库 `scratchzjnu/hugo-gui`。本轮把「设置 GitHub Pages 目标 → 生成并推送 workflow → 轮询真实 Actions run」整条链路在真实 github.com 上跑通，并把沿途暴露的三个真实缺陷修掉。

## Acceptance / DoD
- 无 token、仅 SSH 密钥时，发布会把 origin 设为 `git@github.com:<repo>.git` 并在推送后仍轮询 Actions run；拿不到 run 结论时不得谎报 `Published`。
- 点 Publish 必须真的先 prepare（写 workflow / baseURL / .gitignore / origin），否则 Actions 策略推的和空仓库没有区别。
- `run_capture` 必须接到子进程 stdout/stderr，否则 `git status --porcelain` 恒为空（什么都不提交）、sftp/curl 错误文本丢失。
- 生成的 `hugo-deploy.yml` 必须能被 GitHub 接受并真正跑出 job 结论。
- 新增 `scripts/live-hosts` 体系外的真实仓库联测 `real_ssh_push_publishes_a_site_on_github`（需 `HUGOKIT_LIVE_SSH_REPO`），可一键复跑。
- `scripts/verify.sh` ALL GREEN。

## Result
- `publish::github`：
  - `SshIdentity { key_path, login }`、`detect_github_ssh_identity()`：只读 `~/.ssh` 里含 `PRIVATE KEY` 的文件（github 名优先），逐个 `ssh -i key -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=8 -o StrictHostKeyChecking=accept-new -T git@github.com`，仅当输出含 `successfully authenticated` 且 `Hi <login>!` 才算身份。单测经 `HUGOKIT_SSH_HOME` 指向 fixture；`cfg(test)` 默认不碰真实 `~/.ssh`。
  - `prepare_github_target`：无 token 且探测到 SSH 身份 → origin 用 `git@github.com:<repo>.git`，actions 记 `SSH key <path> authenticates to GitHub as <login>`；SSH-only 时记一条如实说明：Pages 仍需手动开（Pages API 要 token）。
  - `prepare_and_publish_github_pages`：先 prepare 再 publish 并合并 steps；`commands::publish_target` 改走它，新增命令 `github_prepare_target`（UI 目标行 `Set Up Pages` 按钮，`data-prepare-target`）。
  - `publish_github_pages`：`pushed_authenticated = token.is_some() || detect_github_ssh_identity().is_some()`，SSH-only 也用匿名 API 轮询真实 run；`run_status == "no run found"` 返回 `ok=false` 的明确消息。
  - `with_push_hint`：`Repository not found` / `no origin` / `! [rejected] … fetch first` 追加可执行提示。
  - `workflow_yaml(version, opts, branch)`：**两处实测缺陷**——① `on.push.branches` 里放 `${{ github.event.repository.default_branch }}` 是非法表达式，GitHub 接受 push 后创建 run 但 0 个 job 立即 `failure`（真实 run 52756842457）；改为字面量 branch（该应用自己的 health check 也早已说明 branches 只读字面量）。② 0.169 及以前有 extended 版，Starter 站点的 SCSS 只有 extended 的 hugo 能编译，改为 `<0.170` 下 `hugo_extended_<v>_linux-amd64.deb`，`>=0.170` 下 `hugo_<v>_linux-amd64.deb`。
- `publish::cancel::run_capture`：`stdin(null)` + `stdout/stderr(Stdio::piped())`，回归单测 `run_capture_pipes_stdout_and_stderr`。
- 单测新增：`ssh_greeting_names_the_account_only_when_authenticated`、`ssh_detection_finds_the_key_github_accepts`、`ssh_detection_tries_every_key_and_reports_none_when_all_are_rejected`、`prepare_prefers_the_ssh_remote_when_there_is_no_token_but_a_key_is_accepted`、`prepare_github_target_sets_up_origin_ignore_baseurl_workflow_and_pages`、`prepare_github_target_is_idempotent_and_leaves_enabled_pages_alone`、`prepare_legacy_strategy_names_the_branch_and_writes_no_workflow`、`prepare_reports_a_refused_pages_enable_instead_of_claiming_success`、`prepare_and_publish_runs_setup_before_the_push_lands`、`push_errors_get_actionable_hints`（含 rejected）；`workflow_embeds_version_and_flags` 扩为断言字面 branch、extended/非 extended 资产名。
- 真实联测 `real_ssh_push_publishes_a_site_on_github`（`HUGOKIT_LIVE_SSH_REPO=scratchzjnu/hugo-gui`）：从真实仓库 clone → prepare → commit → 经本机 SSH 密钥推送 → 匿名读真实 Actions run，并断言「应用结论 == GitHub conclusion」。三次实跑：
  1. 首推 `8692a17` 到 `scratchzjnu/hugo-gui`：推送成功；run 52756842457 conclusion=`failure`，jobs total=0 → 定位为 workflow 语法非法（branches 表达式）。
  2. 修正后二次推送被 `! [rejected] … fetch first` 拒（远端已有首推提交，本机临时站点无历史）→ 补 `with_push_hint` rejected 提示，联测改为先 clone。
  3. 再推 `10a3d9a`：run 52757481476，`build` job 全部步骤 success（Setup Hugo 下载 extended deb 成功、Build 成功、upload-pages-artifact 成功），`deploy` job 在 `actions/deploy-pages` 失败——因为仓库的 Pages 尚未开启（无 token 无法调 Pages API）。应用如实给出 `ok=false` / `GitHub Actions build failed (failed (failure))`。
- `scripts/verify.sh`：3e（prepare 被调用 + 管道 + workflow build_type）→ 新增 3f（transient poll 保持 pending、UI 截止时间、SSH-only 也轮询、Pages 未开说明）。
- 计数：lib 见 verify 日志；live run.sh 见 REPORT。
- 收尾（issue 31）：设备码获批后 Pages 由真实 token 开启，SSH 路径 run 52761927985、token 路径 run 52762502669 均 `build`+`deploy` 全步 success，站点 200；`configure-pages enablement` 实验失败已回滚（run 52760179394）。

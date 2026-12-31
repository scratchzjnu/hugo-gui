# ADR-0005: 发布的两个轴——源码管理与构建产物发布

- 状态：Accepted（2026-12-31；替代同名旧稿的「单一发布类型」模型；站点统一目录布局见后续 ADR）
- 日期：2026-12-31

## 上下文
原实现只有两种 Target（`Host` 与 `GitHubPages`），GitHub Pages 下藏两个策略；用户真实站点（`scratchzjnu/scratchzjnu.github.io`，`vercel.json` + `build.sh`）是「push 源码、Vercel 构建」，现有两种 GitHub Pages 策略都会强制改 baseURL、写托管 workflow 或 force 推 `gh-pages`，这条路径用不了。`BuiltSiteBranch` 的 `branch` 语义自相矛盾（推写死的 `gh-pages`、Pages 源却读 `branch`）；Host 密码既不存也不传；`Show changes before publishing` 从不生效；术语表里的 `Publishing Setup` 没有实现。更根本的是：把「源文件怎么保存、推不推」与「构建产物怎么发」混在了一个 Target 类型里。

## 决策

### 轴一 · 源码管理（MD 等源文件怎么保存、推不推）
1. 本地保存沿用现有的写前快照 / History；**每次执行发布时**对站点做一次本地 git 提交（站点没有 `.git` 且需要版本管理时先 `git init`；工作区干净则跳过；无提交身份沿用 HugoKit 回退身份）。不改成「每次保存页面就 commit」。
2. 「推送源文件到 Git 远端」是**站点级开关**，与产物发布方式无关，默认关闭；开启时字段为「仓库」（默认预填站点 `origin`）与「分支」（默认当前分支或 `main`）。
3. 凭据先用系统已有的：应用钥匙串里的 GitHub token 优先，其次系统 SSH 密钥。**保存前诊断**：`git ls-remote <仓库>`（超时 15 秒），显示连通结果与原因；**不阻断保存**，失败时提示可为该站点单独配置 PAT（密码框）或 SSH 私钥文件（路径 + 可选 passphrase）。优先级：站点 SSH 私钥 > 站点 PAT > 系统已有凭据；站点 PAT 同时优先用于该站点的 GitHub API 调用（开启 Pages、轮询 run）。
4. 开启后，无论产物方式是 FTP/SFTP、本地目录还是外部构建，每次发布都执行同一次源码推送；GitHub Pages 的 Actions 策略本身就推源码，不重复推。

### 轴二 · 构建产物发布（三种方式）
1. **上传构建产物**：目的地可选 FTP/SFTP（多个）或**本地目录**（多个）。本地目录与 FTP 同一套 Sync Manifest 语义：先构建到隔离目录，再按 manifest 增量复制同步（只复制新增/变更，删除产物中已不存在的文件、删除失败下次重试，排除 `.DS_Store`/`._*`，只动自己上次同步过的文件；目标为绝对路径、不存在则创建，拒绝站点根目录本身或其父目录）。Public URL 可选，仅用于探活。GitHub Pages 至多一个。一个站点可并存多个上传目的地，可逐个发也可全发。
2. **外部构建**：零操作提醒项——不构建、不上传、不改任何文件；发布时只提示「源码推送后由外部 CI 自动构建，HugoKit 无需其他操作」。前提是轴一的源文件推送已开启，未开启则发布前拦住并引导；可选填 Public URL 做发布后探活。不计入上传目的地。
3. **GitHub Pages**：由 HugoKit 配置 Pages 服务。保留两个策略：GitHub Actions（`branch` = 推送源码并触发 workflow 的分支，默认 `main`）与 Built site branch（本机构建，`branch` = 发布分支，默认 `gh-pages`，force push 也推到 `target.branch`，不再写死）；切换策略时 Branch 默认值联动并给出说明。

### 流程与界面
- 一次发布：`Check → Changes → 一次确认 → 本地 git 提交 →（开关开）推送源文件 → 各产物目的地`。Changes 分两段：**源码变更**（将被提交/推送的源文件）与**产物变更**（各目的地相对 manifest 的增删改）。源推送失败即中止本次发布的所有产物动作。
- `Show changes before publishing` 真正生效：开启时 Publish Here 与 Publish to All 都走完整流程（Publish to All 一次确认、逐目标列变更）；关闭才直接发。
- 发布结果结构化（步骤 ✓/✗、Actions 结论、live 可达性、可执行的失败提示、保留 Try Again）；目标支持 Pause/Resume 与编辑（复用 `update_target`）。
- 站点设置 Publishing 页：上方「源码管理」（开关、仓库、分支、诊断结果、Test、站点单独凭据），下方「产物目的地」列表（FTP/SFTP、本地目录、GitHub Pages、外部构建提醒项）。全局 Settings 新增 Git 检测区（路径、版本）；缺失时依赖 git 的操作在添加目标与发布前被拦下并提示 `xcode-select --install`。
- 旧数据不迁移不改写：`Host`、`GitHubPages` 结构不变；旧的 Built site branch 目标若 `branch` 仍为 `main`，只在编辑/发布前提示。术语 `Publishing Setup` 从术语表删除。

## 理由
- 用户真实部署是外部 CI：源码推送与产物发布解耦后，外部构建只是一个提醒，不再被迫改写 baseURL 或写 workflow。
- 源码推送做成站点级开关，避免每个产物目的地重复询问「是否推源码」。
- 本地目录与 FTP 共用 manifest，三处上传/同步行为一致；统一确认与结构化结果消除三处体验断层。

## 后果
- 新增 `ExternalBuild` 提醒项与本地目录目的地；`BuiltSiteBranch` 默认分支与推送目标修正。
- 设置页新增 Git 区与 `git_detect` 命令；发布入口与结果模态重写为统一流程。
- 凭据存储另立 ADR-0006（默认以密文保存在该站点自己的配置文件中，逐条可选钥匙串）；L03 与 `AGENTS.md` 同步修订。
- 站点目录布局（配置文件、源码仓库、本地发布构建物是否收进每站点一个目录）在下一轮确认后另立 ADR 并入。

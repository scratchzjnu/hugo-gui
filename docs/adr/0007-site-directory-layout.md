# ADR-0007: 站点目录——添加时选择的保存目录即站点容器，应用数据统一收进 `.hugokit/`

- 状态：Accepted
- 日期：2026-12-31

## 上下文
应用侧数据原本分散：全局 `~/Library/Application Support/hugokit-rs/`（`settings.json`、`sites.json`、`snapshots/`）与站点内 `.hugokit/`（Check 构建、`build-<target>/`、`build-trend.json`、`ftp-manifest-*.json`）。用户要求：每个站点有一个单独的目录，统一管理配置文件、源码仓库与本地发布构建物；添加站点时选择站点的保存目录，选择后后台立即检测站点配置。

## 决策
1. **站点目录 = 添加站点表单里的「保存目录」**：用户选择/新建的那个目录就是该站点的容器（Hugo 项目根）。Add Existing Site 与 Create New Site 均直接填写最终保存目录（新建站点的名称取目录名，仍保留模板、配置格式、是否初始化 Git 等选项）；Import from Git URL 的 Into folder 为克隆进该目录。
2. **选择目录后立即后台检测**：不是等提交表单，而是目录一旦选定就在后台开始配置检测，结果实时显示在表单里；检测**不阻断**添加，可稍后在站点内重跑。
   检测内容：是否识别到 Hugo 配置文件（`hugo.toml/yaml/yml/json`、`config.*` 或 `config/` 目录）及摘要、`baseURL` 是否合法、主题是否存在、Hugo 探测（路径/版本）、Git 检测（是否仓库、有无远端）、一次隔离构建冒烟。发现的问题逐条列出，提醒用户修改，并**给出修复建议与建议的配置参数值**（例如 baseURL 缺失时给 `baseURL = "https://example.com/"`、主题缺失时给 `theme = "<目录名>"`、Git 缺失时给 `xcode-select --install`）。
3. **应用侧属于站点的一切收进 `<站点>/.hugokit/`**：
   - `site.json`——该站点的应用设置：源码推送开关/仓库/分支、产物目的地（FTP/SFTP、本地目录、GitHub Pages、外部构建提醒）、诊断记录；
   - `credentials.enc`——加密凭据库（ADR-0006）；
   - `build/`——所有隔离构建与本地发布构建物（取代现在的 `check/` 与 `build-<target>/`）；
   - `manifests/`——Sync Manifest（取代散落在根的 `ftp-manifest-*.json`）；
   - `snapshots/`——写前快照随站点走。
   `.hugokit/` 由应用确保在站点 `.gitignore` 中。
4. **源码仓库取项目根的 `.git`**：不另复制一份源码；项目没有 `.git` 且需要版本管理时 `git init`。
5. **全局只留全局的东西**：`~/Library/Application Support/hugokit-rs/` 仅保留全局 `settings.json`（含 GitHub 登录、Git 检测等）与站点注册表 `sites.json`；不再存放站点级配置、快照或构建物。
6. **迁移**：已有站点的旧位置数据一次性迁入新布局（旧 `.hugokit/` 构建与清单、Application Support 下属于该站点的快照）；迁移幂等、失败不破坏原数据。

## 理由
- 一个站点 = 一个目录，备份、迁移、删除都只涉及这一个目录；用户项目里所有应用产物都在 `.hugokit/`，项目根保持整洁。
- 目录选定即检测把「添加后才发现配置不对」提前到添加前，并给出可直接照抄的配置参数。

## 后果
- 站点相关路径全部改为相对 `<站点>/.hugokit/`；截图/日志/诊断中涉及的旧路径需同步更新。
- 首次升级需运行一次迁移；旧版 `.hugokit/` 散落文件不再产生。
- 凭据密文随站点目录走（见 ADR-0006 后果）。

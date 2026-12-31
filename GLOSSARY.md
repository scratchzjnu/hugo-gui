# GLOSSARY — hugokit-rs

本项目的领域词汇。issue、代码标识符、测试名统一使用下列术语，避免同义漂移。

| 术语 | 定义 |
|---|---|
| Site（站点） | 磁盘上一个含 Hugo 配置文件的目录；是 HugoKit 管理的最小单位。配置可为 `hugo.toml/yaml/yml/json`、`config.toml/yaml/yml/json` 或 `config/` 目录。 |
| Site Directory（站点目录） | 添加站点时表单中选择的保存目录，即该站点的容器（Hugo 项目根）；应用侧数据统一收在其下的 `.hugokit/`（site.json、credentials.enc、build/、manifests/、snapshots/）。 |
| Source Push（源码推送） | 站点级开关，默认关；开启后每次发布在本地 git 提交之后把源文件推送到指定仓库与分支。 |
| Hugo Binary | 实际执行的 `hugo` 可执行文件；可为 homebrew、系统路径或 HugoKit 安装的 extended 版本。 |
| Hugo Extended | 支持内置 LibSass 编译 SCSS 的 Hugo 发行版，HugoKit 自动安装的目标版本。 |
| Dart Sass | 外部 Sass 编译器；站点需要且本机缺失时由 HugoKit 下载验证副本并置于 Hugo 同目录。 |
| Server（开发服务器） | `hugo server` 子进程，按站点独立运行、独立端口，启用 LiveReload。 |
| Effective Port（实际端口） | `hugo server` 真正监听的端口；期望端口被占用而自动改端口时，实际端口与站点配置中的期望端口不同。 |
| Site Health Score（站点健康分） | Check 报告的 0–100 评分，按 finding 级别扣分，用于表示站点当前健康度。 |
| Media Usage（媒体引用） | 媒体文件在站点内容、主题/项目模板、数据或配置中被引用的位置集合；分为页面引用与模板/配置引用。 |
| External Hugo Server | 在 HugoKit 之外启动、但项目目录与已添加站点匹配的 `hugo server` 进程；只能观察，不能被误停。 |
| Page（页面） | `content/` 下的一个 Markdown/HTML 内容文件；leaf bundle 的 `index.md` 连同同目录资源视为一个页面。 |
| Section Landing Page | `_index.*` 章节页；在页面列表中带章节标签，可编辑但不属于 Custom order 子行。 |
| Leaf Bundle | 含 `index.md` 与资源文件的目录，Hugo 将其作为一个页面与一个媒体相册。 |
| Front Matter | 页面顶部的 TOML/YAML/JSON 元数据块；改写必须字节忠实（保留注释、引号、日期与列表风格）。 |
| Snapshot（快照） | HugoKit 写文件前在应用专属目录保存的原文件内容；写前快照失败则拒绝写入。 |
| History | 按"一次操作"组织的快照集合，支持 Undo File 与整体 Restore；Restore 本身也产生快照。 |
| Check（站点检查） | 在 `.hugokit/` 隔离构建并对产物、配置与内容做静态/链接/资源检查，产生分级 finding 与评分。 |
| Preflight（发布前检查） | 发布流程的第一步，等价于以目标环境执行的 Check；Error 阻断发布。 |
| Finding | 一条检查结果，级别为 `error` / `warning` / `note`。 |
| Fix Preview | 自动修复前展示的逐文件行级 diff，用户 Apply 后才写入。 |
| Target（发布目标） | 一个站点的构建产物发布目的地：FTP/SFTP、本地目录或 GitHub Pages；上传目的地可有多个（GitHub Pages 至多一个），外部构建是提醒项、不是上传目的地。 |
| GitHub Actions Strategy | 提交源码并由 GitHub Actions 构建发布的策略。 |
| Built Site Branch Strategy | 本机构建并将结果推送到 `gh-pages` 分支的策略。 |
| Publish Type（发布类型） | 「源码管理 × 产物发布」两轴中的产物轴，三种方式：上传构建产物（FTP/SFTP、本地目录）、外部构建（仅提醒）、GitHub Pages（配置 Pages 服务）。 |
| Credential Store（凭据存储） | 凭据的落盘方式：默认以密文保存在该站点自己的配置文件中，逐条可选择改存 macOS 钥匙串；明文不得进入受版本控制的文件或日志。 |
| External Build（外部构建） | 构建产物发布方式之一：HugoKit 不构建也不上传，只提醒用户——源码推送后由外部 CI（如 Vercel）自行构建部署；不改写站点 baseURL、不生成 workflow。 |
| Git Client（Git 客户端） | 系统安装的 `git` 可执行文件；HugoKit 调它做源码版本管理与推送，设置中探测其路径与版本。 |
| Sync Manifest | `.hugokit/manifests/<targetId>.json`，记录上次发往某 FTP/SFTP 或本地目录目标的文件 SHA-256 与目标坐标，用于增量同步。 |
| Template Preview | 以项目 `layouts/` 与主题 `layouts/` 合并树选择模板，用真实页面渲染的预览面板。 |
| Inspector | 页面编辑器旁的元数据/版本/资源/反向链接检查器。 |
| Backlinks（反向链接） | 指向当前页面的其他页面及其行号，来源限于 `ref`/`relref` 短代码与指向内容文件的相对 Markdown 链接。 |
| Workspace（工作区） | 顶栏的三个一级区域：Content（页面与编辑）、Media（媒体）、Site（站点配置与发布）；是站点内导航的第二层。 |
| Sheet（面板） | 居中于遮罩之上的模态浮层（Publish、Add site、Settings、Fix preview 等），Esc 关闭、⌘↩ 触发主按钮。 |
| Status bar（状态栏） | 窗口底部 26px 条：左为 Git 分支与变更数，右为问题数与日志开关。 |
| Prototype（高保真原型） | `docs/design/prototype/hugokit-rs-ui-prototype.drawio` 的多页界面原型；界面改动的视觉真值，先于代码更新，规范见 `docs/design/UI-SPEC.md`。 |
| Application Support | `~/Library/Application Support/HugoKit`（复刻为 `~/Library/Application Support/hugokit-rs`），只放全局设置（settings.json）与站点注册表（sites.json）；站点级数据在 `<site>/.hugokit/`（ADR-0007）。 |

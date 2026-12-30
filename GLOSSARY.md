# GLOSSARY — hugokit-rs

本项目的领域词汇。issue、代码标识符、测试名统一使用下列术语，避免同义漂移。

| 术语 | 定义 |
|---|---|
| Site（站点） | 磁盘上一个含 Hugo 配置文件的目录；是 HugoKit 管理的最小单位。配置可为 `hugo.toml/yaml/yml/json`、`config.toml/yaml/yml/json` 或 `config/` 目录。 |
| Hugo Binary | 实际执行的 `hugo` 可执行文件；可为 homebrew、系统路径或 HugoKit 安装的 extended 版本。 |
| Hugo Extended | 支持内置 LibSass 编译 SCSS 的 Hugo 发行版，HugoKit 自动安装的目标版本。 |
| Dart Sass | 外部 Sass 编译器；站点需要且本机缺失时由 HugoKit 下载验证副本并置于 Hugo 同目录。 |
| Server（开发服务器） | `hugo server` 子进程，按站点独立运行、独立端口，启用 LiveReload。 |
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
| Target（发布目标） | 一个站点的发布目的地：GitHub Pages 或 FTP/SFTP；一个站点可有多个 Target。 |
| GitHub Actions Strategy | 提交源码并由 GitHub Actions 构建发布的策略。 |
| Built Site Branch Strategy | 本机构建并将结果推送到 `gh-pages` 分支的策略。 |
| Sync Manifest | `.hugokit/ftp-manifest-*.json`，记录上次发往某 FTP/SFTP 目标的文件 SHA-256 与目标坐标，用于增量同步。 |
| Publishing Setup | 为尚无 Target 的站点配置首个 Target 的向导。 |
| Template Preview | 以项目 `layouts/` 与主题 `layouts/` 合并树选择模板，用真实页面渲染的预览面板。 |
| Inspector | 页面编辑器旁的元数据/版本/资源/反向链接检查器。 |
| Backlinks（反向链接） | 指向当前页面的其他页面及其行号，来源限于 `ref`/`relref` 短代码与指向内容文件的相对 Markdown 链接。 |
| Application Support | `~/Library/Application Support/HugoKit`（复刻为 `~/Library/Application Support/hugokit-rs`），存放快照与本地设置，绝不写入项目仓库。 |

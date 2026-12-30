# HugoKit RS

[HugoKit](https://hugokit.com) 的 Rust 复刻：面向 macOS 的 Hugo 可视化客户端。领域逻辑全部用 Rust，桌面壳是 Tauri 2，前端是裸 TypeScript + Vite。它直接读写你已有的 Hugo 项目文件，不引入账号体系、后端服务或遥测。

- 复刻范围：HugoKit 的 F01–F12 全部功能域，见 [`docs/research/FEATURE-INVENTORY.md`](docs/research/FEATURE-INVENTORY.md)
- 验收状态：`docs/acceptance/REPORT.md`、`docs/acceptance/PARITY.md`
- 工程质量门槛：`docs/QUALITY-GATES.md`（L01–L14，每条都来自一次真实缺陷）

## 功能

| 域 | 能力 |
| --- | --- |
| F01 | Hugo 环境检测、版本管理、一键安装/升级，Dart Sass 检测与安装 |
| F02 | 站点注册表、新建站点（含 Starter 模板）、项目切换 |
| F03 | `hugo server` 启停、端口/构建参数、实时日志抽屉 |
| F04 | 内容树浏览、新建/重命名/删除、字节忠实编辑 Front Matter 与正文 |
| F05 | 媒体库：导入、替换、路径绑定、Front Matter 引用更新 |
| F06 | `hugo.toml/yaml/json` 表单化编辑，乐观并发，未知键保留 |
| F07 | 写前快照、历史浏览、差异对比与撤销 |
| F08 | 主题管理、模板/短代码浏览与 Split 预览 |
| F09 | 站点检查（链接、图片、Front Matter 等）与自动修复、预发布构建 |
| F10 | 发布：GitHub Pages（OAuth 设备码 / PAT / 本机 SSH 密钥）、SFTP、FTP/FTPS 增量同步，Actions run 轮询 |
| F11 | 构建标志（minify、gc 等）与站点级构建配置 |
| F12 | 二维码预览、参考手册、诊断、更新检查、崩溃报告、托盘菜单 |

## 技术栈与目录

- Rust 单 crate `hugokit-rs`（lib + binary），领域/系统逻辑都在 `src-tauri/src/`
  - `app/`：Tauri 命令、平台集成、托盘、更新、诊断
  - `hugo/`：Hugo/Dart Sass 探测、安装、server、日志
  - `content/`：内容树、Front Matter、媒体
  - `config/`、`domain/`：配置模型、站点/路径/快照/Starter
  - `check/`：站点检查与修复
  - `publish/`：GitHub Pages（`github.rs`）、SFTP/FTP（`sftp.rs`）、增量清单（`manifest.rs`）、可取消进程（`cancel.rs`）
- `ui/`：裸 TypeScript + Vite 前端（`src/main.ts`），无框架
- `scripts/`：`verify.sh`（质量门槛总入口）、`bundle-macos.sh`（.app/.dmg 打包）、`live-hosts/`（真实外部服务联测）
- `docs/`：调研、ADR、验收报告、对照表、质量门槛、团队约定
- `.scratch/hugokit-replica/`：本地 issue tracker（规范见 `docs/agents/issue-tracker.md`）

## 环境要求

- macOS（当前唯一目标平台）
- Rust stable、Node.js 22+、`cargo-tauri`（CLI）
- Hugo（应用可自行检测安装，开发机建议有 `hugo` 在 PATH）
- 可选：`python3` + 一个带 `pyftpdlib`/`paramiko` 的虚拟环境，用于 live-hosts 联测

## 构建与运行

```bash
npm --prefix ui install
npm --prefix ui run build          # 前端产物到 ui/dist
cargo tauri dev                    # 桌面开发
cargo build --release              # 仅原生二进制
./scripts/bundle-macos.sh --dmg    # 打包 .app 与 dist/HugoKit-RS-0.1.0.dmg
```

## 测试与验收

```bash
./scripts/verify.sh                                        # 全量质量门槛：lint、单测、前端测试、守卫步骤
cd src-tauri && cargo test --lib                           # Rust 单元测试
npm --prefix ui test                                       # 前端 node --test
HUGOKIT_LIVE_PYTHON=<venv python> ./scripts/live-hosts/run.sh   # 真实 SFTP/FTPS/git-http-backend/api.github.com/Keychain 联测
```

live-hosts 默认跳过 3 个需要真实 GitHub 仓库或人工批准、读取登录钥匙串的测试，它们单独以环境变量运行（见 `src-tauri/tests/live_hosts.rs` 注释）：

- `real_ssh_push_publishes_a_site_on_github`（`HUGOKIT_LIVE_SSH_REPO=owner/name`）
- `real_token_publish_enables_pages_and_publishes`（`HUGOKIT_LIVE_GITHUB_REPO=owner/name`）
- `github_device_flow_authorizes_a_real_account`（`HUGOKIT_GITHUB_CLIENT_ID`，需浏览器批准）

## 文档索引

| 文档 | 内容 |
| --- | --- |
| [`docs/acceptance/REPORT.md`](docs/acceptance/REPORT.md) | 验收报告：自动化检查、逐轮实机验证与真实缺陷记录 |
| [`docs/acceptance/PARITY.md`](docs/acceptance/PARITY.md) | 与 HugoKit 的逐项功能对照及差异说明 |
| [`docs/QUALITY-GATES.md`](docs/QUALITY-GATES.md) | L01–L14 质量门槛与对应守卫 |
| [`docs/research/FEATURE-INVENTORY.md`](docs/research/FEATURE-INVENTORY.md) | HugoKit 功能盘点与复刻范围决策 |
| [`docs/adr/`](docs/adr/) | 架构决策记录（Rust+Tauri、Hugo 探测与自动配置、字节忠实写入与快照、隔离构建与发布） |
| [`docs/team/TEAM.md`](docs/team/TEAM.md) | 产品/工程团队角色与协作约定 |
| [`AGENTS.md`](AGENTS.md)、[`GLOSSARY.md`](GLOSSARY.md) | 工程纪律、术语表 |

## 维护约定

- 每个缺陷都要落成一条 lint/回归测试或一条质量门槛（`docs/QUALITY-GATES.md`），并用测试、截图或日志验收。
- issue 与 spec 以本地 markdown 形式放在 `.scratch/hugokit-replica/`，编号递增，完成后在文内记录验证结论。
- 所有写文件操作先快照，快照失败即拒绝写入；路径解析符号链接后必须限制在站点根目录内。
- 凭据（GitHub token 等）只进 macOS Keychain，绝不写入项目文件或日志。

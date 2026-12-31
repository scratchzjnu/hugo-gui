# Spec: HugoKit Rust 复刻

## 目标
在 macOS 上用 Rust（Tauri 2 桌面壳）复刻 HugoKit v0.6.0 的全部功能，内置 Hugo 环境检测与自动配置，不引入账号、后端或遥测，直接读写用户现有的 Hugo 项目文件。

## 依据
- 官方功能调研：`docs/research/FEATURE-INVENTORY.md` + `docs/research/raw/`（40 页原文）。
- 架构决策：`docs/adr/0001`–`0004`。
- 词汇表：`GLOSSARY.md`。
- 团队与分工：`docs/team/TEAM.md`。
- 界面信息架构、规格与原型：`docs/design/IA.md`、`docs/design/UI-SPEC.md`、`docs/design/prototype/hugokit-rs-ui-prototype.drawio`（ADR-0008）。
- Issue：`.scratch/hugokit-replica/issues/01..20-*.md`（本地 markdown tracker）。

## 方案对比
| 方案 | 优点 | 缺点 | 决策 |
|---|---|---|---|
| Rust + Tauri 2 | Rust 承担全部领域与系统逻辑；UI 开发效率高；macOS WKWebView 原生；crates 已缓存 | 前端为 TS/JS | **采用** |
| 纯 Rust GUI（iced/gpui） | 全栈 Rust | 密集 UI 实现成本极高，macOS 原生能力弱 | 否决 |
| SwiftUI 复刻 | 与原版一致 | 违反 Rust 技术栈要求 | 否决 |

## 关键风险
1. Hugo 自动安装依赖 GitHub 下载与校验，需可测试且失败不破坏现有环境。
2. 字节忠实 front matter 改写是"敢用"的底线，必须有充分回归测试。
3. 快照失败必须中止写入，任何路径不得越出站点根目录。
4. GitHub Pages / SFTP 涉及外部服务，本地验收需用模拟远端与可注入传输层。
5. 全量功能规模大，按 F01→F12 顺序推进，每个 issue 独立验收。

## 下一步
按 `01` → `20` 顺序开工；每个 issue 先改 `Status: in-progress`，通过后改 `done` 并登记测试结果。

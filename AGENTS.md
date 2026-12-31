# hugokit-rs

HugoKit 的 Rust 复刻：面向 macOS 的 Hugo 站点本机可视化客户端。Rust 核心领域逻辑 + Tauri 2 桌面壳，直接读写用户已有的 Hugo 项目文件，不引入账号、后端或遥测。

## Commands

```bash
cargo test --workspace            # 全部 Rust 单测与集成测试
cargo clippy --workspace --all-targets
cargo build --release             # 原生二进制
npm --prefix ui install && npm --prefix ui run build
cargo tauri dev                   # 桌面开发
cargo tauri build                 # macOS .app / .dmg
```

## Agent skills

### Issue tracker

Issues and specs live as markdown under `.scratch/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role triage vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` at the root, ADRs in `docs/adr/`. See `docs/agents/domain.md`.

## Engineering discipline

- 每修复一个 bug，必须新增一条 lint rule 或回归测试，并用测试与截图/日志验收。
- 所有文件写入前必须快照；快照失败则拒绝写入。
- 所有路径操作必须解析符号链接并限制在站点根目录内。
- 界面改动先改原型与规格再写代码：`docs/design/IA.md`（唯一归属）、`docs/design/UI-SPEC.md`（组件/尺寸/文案）、`docs/design/prototype/hugokit-rs-ui-prototype.drawio`（视觉真值）；一个功能一个入口，不写解释句（QUALITY-GATES L19）。
- 凭据不得明文落盘或写入受版本控制的文件：默认以密文保存在该站点自己的配置文件中（所在目录必须被 `.gitignore` 排除），逐条可选择改存 macOS 钥匙串；解密主密钥由钥匙串托管。

# 36: 首次公开测试审计修复——媒体可用性、端口冲突、Check 语义与低成本打磨

Status: done
Owner: UI + Rust + QA
Feature: Media / Server / Check / Content（公开测试审计）

## 输入与裁决

- 原始盲测报告与 12 张截图：`docs/acceptance/REPORT-BETA-01.md`（只告知「Hugo 网站内容管理与发布工具。」，未读源码/文档/会话）。
- 决策记录：`docs/adr/0009-media-thumbnail-asset-scope.md`；术语见 `GLOSSARY.md`（Effective Port / Site Health Score / Media Usage）。
- 设计真值：`docs/design/UI-SPEC.md` §05、§06、§09、§11 与 §6；`docs/design/prototype/hugokit-rs-ui-prototype.drawio`。本单对 §05/§09/§11 的实现偏差已回写 §6。
- 用户 2026-12-31 确认 Q1–Q6「全部同意」：本单为 #36 范围，P3 打磨与补测归 #37。

### 审计结论（真缺陷 / 假阳性 / 设计如此）

| 报告条目 | 裁决 | 依据 |
|---|---|---|
| Media 无缩略图、详情只有扩展名块 | 真缺陷 P0 | UI-SPEC §05 要求 140×96 缩略图与 236×160 预览；`main.ts` 只输出 `extOf(m.name)`，无 `convertFileSrc` |
| Quick Look 点击无反应 | 真缺陷 P1 | `commands::quick_look_media` 以 `qlmanage -p` 后台 spawn 且吞 stderr/out，失败无反馈 |
| USED BY 恒为「—」 | 真缺陷 P1 | `pages_using_media` 仅扫 `content/`；真实站点 `logo.png` 被 `themes/my-theme/layouts/partials/site_logo.html`、`header.html`、`hugo.yaml` 引用 |
| 端口冲突弹层阻断且 Server 页仍显示 1313 | 真缺陷 P1 | `startServer()` 弹出模态，仅「Keep 1314 as default / Stop server」；Esc 关闭不清 `S.portConflict` |
| Check 3 条 NOTE 写成「3 issues to fix」 | 真缺陷 P1 | `renderCheckView` 用 `findings.length` 计 issues，不区分 severity |
| Check 来源标注 `hugo.toml` 而 Config 为 `hugo.yaml` | 真缺陷 P1 | `src-tauri/src/check/health.rs` 四处硬编码 `hugo.toml`；站点实际为 `hugo.yaml` |
| 中文文章「7 words」 | 真缺陷 P2 | `content/pages.rs::count_words` 用 `split_whitespace()` |
| `Clean public/` 无二次确认且与清晰操作并排 | 真缺陷 P2 | `main.ts` 直接 `call("clean_public")`，仅 `btn danger` 样式 |
| 切筛选后详情仍显示被筛掉的素材 | 真缺陷 P2 | `[data-media-kind]` 只改 `S.mediaKind`，未校正 `S.selectedMedia` |
| 列表日期无年份 | 真缺陷 P2 | `fmtDay` 只返回 `Mon DD` |
| History 两条相同 Save、第二条无 diff | 假阳性 | 快照元数据为相隔 5 秒的两次真实保存，均有 diff；仅首行默认展开 |
| 「All sections」与「NEWS · 31」冲突 | 假阳性 | 分组列表标题；筛选未生效时按 section 分组是正确的 |
| 文本读出内联 JS 源码 | 工具假阳性 | `drive.py text` 抓到 `ui/index.html` 的 `<script>`，不影响读屏/真实用户 |
| Preview 空白只有 ▶ Start / `✓ Ready` 替代 Check 按钮 / 模板只读 | 设计如此 | issue 35 §1/§4 与 QUALITY-GATES L19；`#open-check` 芯片可点进 Check |

## 实施顺序与验收

每修一条必须新增/扩展一条 `scripts/verify.sh` 守卫或 Rust/前端回归测试，并用真实窗口截图验收（AGENTS.md Engineering discipline）。

### 1. Media 缩略图与灯箱（ADR-0009，原型 05）
- `src-tauri/tauri.conf.json` 启用 `app.security.assetProtocol`（scope 由运行时受限添加，不写 `$HOME/**`）；在 Rust 启动/站点加载路径调用 `asset_protocol_scope().allow(site_root)` 逐站点授权；若该 Tauri 版本 API 不可用，回退到 Rust 缩放 + base64 data URI 命令（并在 Comments 记录回退）。
- `renderMediaPane()`：卡片 `.thumb` 与详情 `.md-preview` 渲染 `<img src=convertFileSrc(fullPath) loading="lazy" alt=...>`；读取失败回退扩展名占位；详情属性按 UI-SPEC §05 补 Dimensions / Modified（有数据时）。
- 点击缩略图或详情预览区打开应用内灯箱（Esc 关闭、显示文件名与路径）；`Quick Look` 仍调 `quick_look_media`，失败时 toast 报错并自动回退灯箱；`quick_look_media` 不再静默吞掉 spawn 错误。
- 验收：三个真实素材（feature.jpg / logo.png / wechat_offiicial_1.png）缩略图与详情预览可见；灯箱与 Quick Look 均有可见反馈；截图对照 05；守卫断言 `convertFileSrc` 与 `asset_protocol_scope` 存在且无 `$HOME/**`。

### 2. Media Usage 扩大扫描与筛选同步（原型 05）
- `content/media.rs::pages_using_media` 扩展为扫描 `content/`、项目 `layouts/`、当前主题 `layouts/`、`data/` 与配置文件（hugo.yaml/toml/json、config.*）；返回引用位置与类别（page / template / config），不重复。
- `renderMediaPane()` 的 `USED BY`：页面引用显示标题并可点跳 Content；模板/配置引用显示相对路径（不可跳页面）。
- `[data-media-kind]` 与 `[data-album]` 变更时，若 `S.selectedMedia` 不在过滤结果中则清空 `S.selectedMedia` 与 `S.mediaUsage`。
- 验收：选中 `logo.png` 的 USED BY 至少列出 `themes/my-theme/layouts/partials/site_logo.html` 与 `hugo.yaml`；切到 Video 后详情区不残留图片；加 Rust 单测覆盖模板/配置引用；守卫断言扫描目录集合。

### 3. 端口冲突非阻断化（Server，原型 08）
- `startServer()` 端口冲突时不再设置阻断 `S.modal`；改为非阻断提示条（顶栏下方），动作 `Set 1314 as default` / `Stop server`，下一次交互或点击关闭即收起并清空 `S.portConflict`。
- Server 页在 `PORT` 区显示实际端口：`Running on 1314 (1313 in use)` + `Use 1314` 快捷动作；停止服务后回到期望端口显示。
- 验收：真实 1313 被占用状态下点 Start，服务跑在 1314、界面仍可点击其他按钮、Server 页显示实际端口；截图；守卫断言 `S.modal = { kind: "port-conflict"` 已移除且有实际端口展示分支。

### 4. Check 语义、配置文件名与空态（原型 10）
- `renderCheckView()`：状态行改为分级摘要——`error`/`warning` 计为 `issues to fix`，`note` 单独显示 `N notes`；全为 NOTE 时不写「issues to fix」。评分数字旁标注 `Site health score`，趋势条带构建耗时 tooltip。
- 首次未跑过时按钮文案为 `Check`，跑过后为 `Check again`；空态保留原型极简风格，不写解释句（L19）。
- `src-tauri/src/check/health.rs` 四处硬编码 `hugo.toml` 改为通过站点真实配置文件解析函数（复用 `check/fixes.rs` 已有的候选文件名查找）返回相对路径；无配置文件时留 `None`。
- 验收：真实站点（hugo.yaml）Check 报告显示「0 issues · 3 notes」且来源为 `hugo.yaml`；守卫断言 health.rs 无 `Some("hugo.toml".into())`，并有 `notes` 分级；Rust 单测覆盖 hugo.yaml 配置文件标注。

### 5. 低成本打磨（Content / Server）
- `content/pages.rs::count_words`：CJK 字符按字计词（连续汉字/日文/韩文字符各计 1，英文仍按空白切词），阅读时间按 300 CJK 字/分钟或 200 英文词/分钟估算；加单测（纯中文、中英混排、纯英文）。
- `#clean-public` 点击后弹二次确认 Sheet（`Cancel` / `Clean public/` danger）；与 `Clear cache`、`LAN QR` 视觉区隔；守卫断言确认弹层存在。
- `fmtDay` 跨年显示年份：非当前年份显示 `YYYY Mon DD`（或列表按年分组时省略，二选一在 Comments 记录）；加前端单测/守卫。
- 验收：中文文章字数从「7 words」变为合理值；Clean public 无确认不执行；跨年列表日期可辨年份；截图。

### 6. 文档回写与最终验收
- `docs/design/UI-SPEC.md` §6 回写本单全部实现偏差（灯箱、非阻断端口条、Check 分级摘要、CJK 字数、确认弹层）；不新增原型页（视觉改动限于已有组件的增量）。
- `scripts/verify.sh` ALL GREEN；真实窗口截图（Media 缩略图/灯箱、端口冲突、Check、Clean public 确认）落到 `docs/acceptance/screenshots/` 并在 `docs/acceptance/REPORT.md` 追加一轮。
- 提交回 `main` 并推送。

## 不进入本单

- Check finding 明细钻取与一键修复、Appearance `Preview with…` 搜索与徽标清理、未验证流程补测与第二轮盲测：归 #37。
- 模板编辑、界面语言选项、Preview 空态说明句、History「重复 Save」与「All sections」假阳性：不做（设计如此 / 假阳性，见上表）。

## Result

- `Status: done`，`Owner: UI + Rust + QA`；提交 `957d021` 已推 `origin/main`。
- 验收命令：`cargo test --lib`（158 passed）、`bash scripts/verify.sh`（ALL GREEN，含新增 3m/5 14 项守卫）、`npm --prefix ui run build`、`cargo build --release`；真实窗口截图 32–36 落 `docs/acceptance/screenshots/` 并对照原型 05/08/10 页（`REPORT.md` §8）。
- 质量门禁：`docs/QUALITY-GATES.md` L22；`docs/adr/0009-media-thumbnail-asset-scope.md`；`GLOSSARY.md` 新增 Effective Port / Site Health Score / Media Usage；`docs/design/UI-SPEC.md` §3/§4/§5/§6 与 `docs/design/IA.md` §4/§5/§6/§7 已同步，原型 05/08/10 页与对应 `renders/` 已回写。
- 已知遗留（不属本单）：P3 打磨、Check 明细钻取、未验证流程补测与第二轮盲测归 issue 37（`Status: needs-triage`）。

## Comments

- 2026-12-31 用户 Q1–Q6「全部同意」：#36 范围、ADR-0009 站点根受限 asset scope（回退方案为 base64 命令）、应用内灯箱 + qlmanage 失败回退、USED BY 扩大四类来源、端口冲突非阻断化、Check 分级摘要与真实配置文件名。P3 与补测归 #37。
- 实现偏差回写 `docs/design/UI-SPEC.md` §6；新增术语 Effective Port / Site Health Score / Media Usage 到 `GLOSSARY.md`；原始报告归档 `docs/acceptance/REPORT-BETA-01.md`。
- 验收：`cargo test --lib` 158 passed；`scripts/verify.sh` 新增 `3m/5` 14 项守卫并 ALL GREEN；真实窗口截图 32–36（缩略图、灯箱、Check 摘要、端口冲突、Clean public 确认）落 `docs/acceptance/screenshots/`。
- 中途发现真实缺陷并当场修掉：顶栏 `■` 停服不清 `S.portConflict`，导致端口冲突提示条在服务停止后残留；现 `stopServer()` 同步清空。

# ADR-0008: 界面信息架构与原型先行

- 状态：Accepted
- 日期：2026-12-31
- 相关：`docs/design/IA.md`、`docs/design/UI-SPEC.md`、`docs/design/prototype/hugokit-rs-ui-prototype.drawio`、issue 35

## 背景

功能面（F01–F12）已基本铺满，但入口是逐个功能叠上去的：同一件事有 2–3 个入口（检查在顶栏和 Site›Check、模板在顶栏和 Site›Theme、启停服务在顶栏、侧栏圆点和 Server 页），「Site」里塞了六个性质不同的分区，多个页面还留着解释功能原理的整段文字，其中 History 页的说明已随 ADR-0007 过时。用户要的是「符合 Hugo 内容管理直觉、不重复、不啰嗦」的界面。继续按 issue 改页面只会越叠越乱，必须先定信息架构与高保真原型，再让实现对齐。

## 决策

1. **三层骨架**：站点轨（全局：站点、Add site、Settings、Reference）→ 顶栏三工作区（Content · Media · Site）+ 三个执行位（服务控件、检查芯片、Publish ▾）→ 详情（编辑器 / 设置页 / Sheet）。工作区内的 Site 用左侧子导航：SITE（Config · Appearance · Server）、PUBLISH（Check · Publishing）、DATA（History）。
2. **一个功能只有一个家（GUI 内）**：同一件事只允许一个 GUI 发起入口，其他位置最多只读显示结果；快捷键、菜单栏图标、URL scheme 是系统级入口，登记在 `IA.md §2.3`，只转调同一动作、不算第二个家（2026-12-31 独立评审后修订）。具体处置见 `IA.md §2.1`：删除 Site›General；工具栏的 Check/Templates/Log/Reference 分别归并到检查芯片、Appearance、状态栏、站点轨；目的地行不再放 Publish 按钮；轨底只留一个 `＋ Add site ▾` 菜单；侧栏圆点只表示运行状态。
3. **文字即标签**：界面文字只允许三种——控件标签、防错约束、失败后的下一步。禁止解释功能原理的句子与重复状态的句子；判据与逐条处置见 `IA.md §2.2`，实现直接照 `UI-SPEC.md §5 文案表`。
4. **视觉语言延续**：不换皮。沿用现有暖色令牌（`--bg #F6F5F3`、`--accent #E4572E` 等），补齐 green/amber/red/info 的 soft 底、圆角、字阶与组件规格（`UI-SPEC.md §1–2`）。新增的只是组件规范化（Segmented、Switch、Pill、Status chip、Sheet、Inspector 列表）。
5. **原型即规格（prototype-first）**：任何可见的界面变化，先改原型并在 `UI-SPEC.md` 记规格，再写实现。原型是单个多页 drawio 文件 `docs/design/prototype/hugokit-rs-ui-prototype.drawio`（16 页，01 设计系统 → 16 导航图），渲染图 `renders/NN-*.jpg` 随仓库提交；用 drawio MCP（`@next-ai-drawio/mcp-server`）生成与维护，不手改 XML。
6. **开发流程接入**：`QUALITY-GATES.md` 新增 L19（界面改动必须挂原型页 + 设计系统组件 + 文案合规），`scripts/verify.sh` 新增 3k 守卫设计交付物；交接单为 issue 35（`Status: ready-for-agent`，Owner: UI + QA），按「骨架与令牌 → Content/Media → Site 六页与目的地 → 发布面板 → Add site/Settings → 文案清扫」顺序落地，每步用真实窗口截图对原型页验收。

## 后果

- 现有 `ui/src/main.ts` 的 `render()` 骨架、`renderToolbar`、`renderListColumn`、`renderSiteSection`、`renderModal`（publish/settings/add-site）、`renderCheckView` 都要按原型重排；后端命令基本不动，只新增/改名少数前端调用的参数（如 Publish 面板的整页结果字段已具备）。
- Inspector 承担 `Open in editor`，编辑工具行不再有它；站点子导航取代 `Site` 标签下的 section 胶囊。
- 原型文件与渲染图进版本库（约 2.6 MB），以后每次界面变更都要更新对应页与渲染图，diff 可直接审。
- 新增界面必须先在导航图（第 16 页）找到唯一归属；找不到归属就说明架构要改，而不是加按钮。

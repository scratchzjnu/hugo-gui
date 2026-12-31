# 33: 窗口可拖动、双击标题栏最大化/还原

Status: done
Owner: Dev + QA
Feature: F03
GitHub: scratchzjnu/hugo-gui#1

## Goal
用户在真实安装的 `.app` 上反馈：启动后窗体不能移动，双击标题栏不能最大化、再双击也不能还原。`tauri.conf.json` 用了 `titleBarStyle: "Overlay"`，整个窗口内容由 WKWebView 铺满，HTML 里没有任何 `data-tauri-drag-region`，Tauri 注入的拖拽脚本因此永远匹配不上；同时 capability 里也没有 `core:window:allow-start-dragging`。

## Acceptance / DoD
- 工具栏空白处、侧栏品牌区按住可拖动窗口；按钮、链接、输入框照常可点。
- 同一区域双击最大化，再次双击还原原始大小与位置。
- capability 显式授予 `core:window:allow-start-dragging`；`verify.sh` 守卫。
- 真实窗口用合成鼠标事件验收（窗口位置/尺寸前后对比），并留截图。

## Result
- 根因：`titleBarStyle: "Overlay"` 下窗口内容全由 WKWebView 铺满，HTML 无任何 `data-tauri-drag-region`，Tauri 注入的 `drag.js` 永不匹配；capability 仅 `core:default`，其中 `core:window:default` 含 `allow-internal-toggle-maximize` 但不含 `allow-start-dragging`。
- 修复：`renderToolbar()` 两种分支与 `renderSidebar()` 的 `.brand` 加 `data-tauri-drag-region="deep"`（按钮/链接/输入是 clickable 元素会阻断拖拽，保持可点）；`src-tauri/capabilities/default.json` 增加 `core:window:allow-start-dragging`。双击由 Tauri 2.13 `drag.js` 在 macOS 的 `mouseup` 上调 `plugin:window|internal_toggle_maximize`。
- 真实窗口验收（新构建 `.app`，`/tmp/hktool` 合成 CGEvent 点击/拖拽 + `CGWindowList` 读窗口矩形）：
  - 工具栏空白 (800,50)→(880,100) 拖动：窗口 `(80,26,1280,820)` → `(160,27,1280,820)`（x +80）；
  - 纵向 (820,50)→(820,140)：y 27 → 88；
  - 侧栏品牌区拖动：y 88 → 128（+40）；
  - 双击工具栏空白 → `(0,25,1440,823)` 最大化（截图 `docs/acceptance/screenshots/13-window-maximized-by-titlebar-double-click.jpg`）；再双击 → 还原 `(160,88,1280,820)`；
  - 点击工具栏 `Log` 按钮日志抽屉正常弹出（`No log output yet.`），证明 `deep` 拖拽区未吞掉按钮点击；点选页面列表照常切页。
- `verify.sh` 新增 1c2 守卫（两处 `data-tauri-drag-region="deep"`、capability 的 `core:window:allow-start-dragging`、`"titleBarStyle": "Overlay"`）；ALL GREEN。
- 注：合成拖拽时单次路径里只观察到主方向位移（先横向那次 y 仅 +1、纵向/品牌区那次 x 不变），多方向分别实测均生效；真实鼠标不受此限。

# 32: 预览跟随选中页——Split / Preview 显示当前页面而不是站点首页

Status: done
Owner: Dev + QA
Feature: F07
GitHub: scratchzjnu/hugo-gui#2

## Goal
用户在真实站点（`~/Dev/github/homepage/site`，65 个页面）上反馈：在页面列表里换一页时，预览窗口不跟着更新，始终停在站点首页。`renderMainColumn` 里的预览 iframe `src` 写死为 `urlOf(st)`（服务器根 URL），Preview 模式更是只有一行提示文字、根本没有 iframe。

## Acceptance / DoD
- 选中某一页后，Split 与 Preview 两种模式都加载**该页**在本地 Hugo server 上的 URL（如 `http://localhost:1313/news/26.10-yueqing-teacher-training-phase2/`），切页即换。
- 页面 URL 由后端按 Hugo 默认 pretty-URL 规则从内容路径推导：`content/<dir>/<name>.md → /<dir>/<name>/`；`_index.md` / 叶子包 `index.md` → 目录 URL；front matter 的 `slug`、`url` 覆盖生效。
- 服务器未运行时给出可执行提示，不发请求。
- Rust 单测 + 前端单测 + `verify.sh` 守卫；真实窗口截图佐证。

## Result
- 根因：`renderMainColumn` 的 Split 预览把 iframe `src` 与标题栏 URL 都写死为 `urlOf(st)`（服务器根），Preview 模式只有一行提示文字、没有 iframe。
- Rust：`content::pages::page_url_path(rel_path, text)` 按 Hugo 默认 pretty-URL 推导站点相对 URL——只剥最后一个扩展名（`content/news/26.10-report.md` → `/news/26.10-report/`，不是 `/news/26/`）；`_index.md`、叶子包 `index.md` → 目录 URL；根 `content/_index.md` → `/`；front matter `slug` 替换末段、`url` 整体覆盖（`.html` 等文件型结尾不再补斜杠）；路径小写化。`Page` 新增 `pub url: String`，由 `page_from_file` 填充、随 `scan_pages_cmd` 下发。
- 前端：`ui/src/preview.ts` `pagePreviewUrl(base, pageUrl)` 拼接服务器 origin 与页面 URL（`base` 去尾斜杠，兼容 baseURL 带子路径挂载）；`main.ts` `previewUrlFor(st, p)`、`previewIframeHtml(url, running)`；Split 标题栏与 iframe 都用 `previewUrl`；Preview 模式在编辑列渲染 `.preview-frame > iframe` 整幅；服务器未运行只提示「Start the server to see the themed preview.」，不再指向死端口。
- 单测：Rust `page_url_follows_hugo_pretty_urls_and_front_matter_overrides`、`scan_pages_records_the_served_url_for_every_page`；前端 `ui/tests/preview.test.mjs` 3 项（并入 `npm test`，15 pass）。
- 对账：用户真实站点 `/Users/ilester/Dev/github/homepage/site` 全部 65 个内容文件按同一规则推得的 URL，与已构建 `public/<url>/index.html` **65/65** 命中。
- 真实窗口（新构建 `.app`，release 内嵌新前端，心跳 `boot-ok sites=1 pages=65 … dom=26965`）：Split 下选中 `26.05-yueqing-teacher-training` 页头为 `http://localhost:1313/news/26.05-yueqing-teacher-…`；点选另一页后头变为 `http://localhost:1313/news/26.11-project-ai-teaching-competency/`，右栏渲染该文（`docs/acceptance/screenshots/11-split-preview-follows-selected-page.jpg`）；切 Preview 模式整幅渲染同一页（`12-preview-mode-renders-selected-page.jpg`）。
- `verify.sh` 新增 3g 守卫（禁止 `iframe src="${esc(urlOf(st))}"` 再现，要求 `previewIframeHtml(previewUrl, running)`、`pagePreviewUrl(urlOf(st), p?.url ?? "/")`、`url: page_url_path(&rel_string, &text)`、`pub url: String`、`tests/preview.test.mjs` 在 `npm test` 中）；ALL GREEN。
- 已知边界：`uglyURLs: true`、多语言文件名后缀（`foo.en.md`）未建模，遇到时 URL 会按默认 pretty-URL 拼错——等真实站点出现再补。

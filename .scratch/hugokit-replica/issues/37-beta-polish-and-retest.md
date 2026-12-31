# 37: 公开测试后续打磨与补测

Status: needs-triage
Owner: UI + QA
Feature: Check / Appearance / QA

## 来源

`docs/acceptance/REPORT-BETA-01.md` 审计中列为 P3 或「未验证」的条目；#36 完成后的后续单。

## 待办

### 1. Check 结果可操作性
- finding 卡片可点击跳到对应页面/文件；`Pages lack a draft field`（5 pages）与 `Changes are not committed`（28 files）给明细；`baseURL has no slash at the end` 提供一键修复（Fix Preview → Apply）。
- 趋势柱状图给明确含义与 hover 明细（构建序号、耗时、页面数）。

### 2. Appearance 打磨
- `Preview with…` 从 60+ 项平铺下拉改为可搜索/按 section 分组的选择器；模板行去掉每行重复的 `my-theme` 徽标（保留列头或主题卡显示一次）。

### 3. 未验证流程补测（修复测试驱动 `drive.py shot` 窗口枚举问题后）
- 新建页面 / 新建相册 / 添加发布目的地 / New theme 完整流程；
- Publish 目的地确认步骤与最终执行（使用 `/tmp` 演示站点，不碰真实站点）；
- Structured 视图中 `menu` / `pagination` / `markup` / `params` 展开编辑能力；Raw 视图、Split 视图、Inspector、Find；
- `Search pages` 是否检索正文；History `Undo file` / `Restore`；端口冲突提示完整文案；
- Settings 五个标签页内容。

### 4. 第二轮盲测
- 同样只给一句功能描述，指派不了解本次会话的子智能体验证 #36/#37 修复项，产出报告并归档到 `docs/acceptance/`。

## 验收

每项补测留截图与结论；真缺陷按 #36 同样纪律另开修复单或并入本单并加回归守卫。

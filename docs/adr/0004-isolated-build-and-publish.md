# ADR-0004: 隔离构建与发布流程

- 状态：Accepted（部分被 ADR-0007 取代：隔离构建与清单路径统一收进站点目录 `.hugokit/build/` 与 `.hugokit/manifests/`）
- 日期：2026-12-30

## 上下文
Check 与发布需要一次"线上等价"的 Hugo 构建；直接写 `public/` 会扰动用户目录，也可能在服务运行时导致 404。

## 决策
Check 与本机发布一律构建到站点内 `.hugokit/build-<target>/`（不写 `public/`），并在 `.gitignore` 中排除 `.hugokit/`。
发布按 Check → Changes → Upload → Live 四步执行；Error 阻断，最后上传等待用户确认（可在设置中关闭）。
FTP/SFTP 用 `.hugokit/ftp-manifest-*.json` 记录文件 SHA-256 与目标坐标，仅上传差异并删除多余文件；`.htaccess`/`.htpasswd` 优先。
GitHub Pages 支持 GitHub Actions 与 Built site branch 两种策略。

## 理由
避免发布期间站点短暂消失；变更清单可审查；与 HugoKit 行为一致。

## 后果
`.hugokit/` 会出现在项目目录中，但被 git 忽略；检查构建需与发布使用同一组 build flags 与 environment。

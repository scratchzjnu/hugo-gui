# 08: 媒体库与页面拖图

Status: done
Owner: CONTENT
Feature: F08

## Goal
扫描 content/static/assets 的图片/视频/音频/PDF；相册=leaf bundle、共享文件夹、空相册；缩略图与 Quick Look；添加文件/文件夹/Photos、重复跳过、HEIC→JPEG、命名冲突编号；拖图入正文（leaf bundle 存页旁、普通页存 static/media/、⌘Z 撤销插入）；重命名同步引用、移动/删除前提示引用页、New Album、Undo。

## Acceptance / DoD
按临时站点验证扫描、去重、HEIC 转换调用、重命名引用同步、越界路径拒绝。

## Comments

## Result
- 已实现：`content/media.rs`（`scan_media` content/static/assets 图片/视频/音频/PDF，相册=父目录；`add_media_file` 去重跳过与 `stem-1.ext` 编号；`convert_heic_to_jpeg`；`image_drop_dir` leaf bundle 页旁 / 否则 static/media；`rename_media` 先快照批写引用页再改名；`pages_using_media`；`trash_media`/`move_media`）；UI 媒体网格、Add Media、Rename、Move、Trash。
- 测试：`content::media`(3)。

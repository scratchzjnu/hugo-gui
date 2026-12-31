import test from "node:test";
import assert from "node:assert/strict";
import { pagePreviewUrl } from "../.build/preview.js";

test("preview URL joins the server origin with the selected page's own path", () => {
  assert.equal(
    pagePreviewUrl("http://localhost:1313/", "/news/26.10-yueqing-teacher-training-phase2/"),
    "http://localhost:1313/news/26.10-yueqing-teacher-training-phase2/",
  );
  assert.equal(pagePreviewUrl("http://localhost:1313", "/posts/hello/"), "http://localhost:1313/posts/hello/");
});

test("preview URL keeps a server mounted under a sub-path and tolerates a missing slash", () => {
  assert.equal(pagePreviewUrl("http://localhost:1313/blog/", "/posts/hello/"), "http://localhost:1313/blog/posts/hello/");
  assert.equal(pagePreviewUrl("http://localhost:1313/", "posts/hello/"), "http://localhost:1313/posts/hello/");
});

test("different pages yield different preview URLs; the home page stays at the root", () => {
  const base = "http://localhost:1313/";
  const a = pagePreviewUrl(base, "/news/a/");
  const b = pagePreviewUrl(base, "/training/common-educational-theories/");
  assert.notEqual(a, b);
  assert.equal(pagePreviewUrl(base, "/"), "http://localhost:1313/");
  assert.equal(pagePreviewUrl(base, ""), "http://localhost:1313/");
  assert.equal(pagePreviewUrl(base, null), "http://localhost:1313/");
});

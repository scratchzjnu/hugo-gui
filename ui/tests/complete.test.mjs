import test from "node:test";
import assert from "node:assert/strict";
import { completionsFor, applyCompletion, expandSnippet, relrefTarget, shortcodeHint } from "../.build/complete.js";

const PAGES = [
  { title: "Hello World", path: "content/posts/hello.md" },
  { title: "About", path: "content/about/index.md" },
  { title: "Archives", path: "content/archives/_index.md" },
];

test("[[ lists site pages and filters by title or path", () => {
  const all = completionsFor("see [[", { pages: PAGES });
  assert.ok(all);
  assert.equal(all.kind, "page");
  assert.equal(all.prefixLen, 2);
  assert.deepEqual(all.items.map((i) => i.label), ["Hello World", "About", "Archives"]);
  const byTitle = completionsFor("see [[hel", { pages: PAGES });
  assert.deepEqual(byTitle.items.map((i) => i.label), ["Hello World"]);
  const byPath = completionsFor("see [[arch", { pages: PAGES });
  assert.deepEqual(byPath.items.map((i) => i.label), ["Archives"]);
  // No pages loaded -> nothing to offer.
  assert.equal(completionsFor("see [[", {}), null);
});

test("accepting a page link inserts a relref shortcode link", () => {
  const text = "see [[hel now";
  const caret = "see [[hel".length;
  const ctx = completionsFor(text.slice(0, caret), { pages: PAGES });
  const out = applyCompletion(text, caret, ctx, ctx.items[0]);
  assert.equal(out.text, 'see [Hello World]({{< relref "posts/hello" >}}) now');
  assert.equal(out.caret, 'see [Hello World]({{< relref "posts/hello" >}})'.length);
});

test("relrefTarget strips content/, extensions, /index and /_index", () => {
  assert.equal(relrefTarget("content/posts/hello.md"), "posts/hello");
  assert.equal(relrefTarget("content/about/index.md"), "about");
  assert.equal(relrefTarget("content/archives/_index.md"), "archives");
  assert.equal(relrefTarget("content/_index.md"), "");
});

test("{{ lists site shortcodes before built-ins and filters as you type", () => {
  const all = completionsFor("x {{", { shortcodes: ["badge", "notice"] });
  assert.equal(all.kind, "shortcode");
  assert.equal(all.prefixLen, 2);
  assert.equal(all.items[0].label, "badge");
  assert.equal(all.items[0].hint, "site shortcode");
  // `notice` comes from the site, so the built-in duplicate is dropped.
  assert.equal(all.items.filter((i) => i.label === "notice").length, 1);
  assert.ok(all.items.some((i) => i.label === "figure"));
  const filtered = completionsFor("x {{ you", {});
  assert.deepEqual(filtered.items.map((i) => i.label), ["youtube"]);
});

test("site shortcode hints list the parameters the template reads via .Get", () => {
  const ctx = completionsFor("x {{ fig", {
    shortcodes: ["figure", "badge"],
    shortcodeParams: { figure: ["src", "alt", "#0"], badge: ["label"] },
  });
  assert.equal(ctx.items[0].label, "figure");
  assert.equal(ctx.items[0].hint, "site shortcode · src, alt, #0");
  const named = completionsFor("x {{ bad", { shortcodes: ["badge"], shortcodeParams: { badge: ["label"] } });
  assert.equal(named.items[0].hint, "site shortcode · label");
  // No .Get in the template -> plain hint; built-ins keep their own hints.
  assert.equal(shortcodeHint([]), "site shortcode");
  assert.equal(shortcodeHint(undefined), "site shortcode");
  const builtin = completionsFor("x {{ you", {});
  assert.equal(builtin.items[0].hint, "YouTube video id");
  // Accepting a shortcode with params still inserts the bare shortcode; the caret lands after it.
  const out = applyCompletion("x {{ fig", 8, ctx, ctx.items[0]);
  assert.equal(out.text, "x {{< figure >}}");
  assert.equal(out.caret, out.text.length);
});

test("dot queries complete template snippets and completed shortcodes do not trigger", () => {
  const ctx = completionsFor("{{ .Ti");
  assert.ok(ctx);
  assert.equal(ctx.kind, "template");
  assert.deepEqual(ctx.items.map((i) => i.label), [".Title"]);
  assert.equal(completionsFor('{{< figure src="" >}}'), null);
});

test("unknown queries and plain text produce no popup", () => {
  assert.equal(completionsFor("[[zzz", { pages: PAGES }), null);
  assert.equal(completionsFor("plain text "), null);
  assert.equal(completionsFor("{{ 1 + 2 }}"), null);
});

test("accepting a shortcode replaces the trigger and places the caret at $0", () => {
  const text = "before {{fig after";
  const caret = "before {{fig".length;
  const ctx = completionsFor(text.slice(0, caret), {});
  const item = ctx.items[0];
  const out = applyCompletion(text, caret, ctx, item);
  assert.equal(out.text, 'before {{< figure src="" alt="" caption="" >}} after');
  const beforeCaret = out.text.slice(0, out.caret);
  assert.ok(beforeCaret.endsWith('src="'), beforeCaret);
});

test("snippet expansion handles templates without a placeholder", () => {
  assert.deepEqual(expandSnippet("{{ .Title }}$0"), { body: "{{ .Title }}", caret: 12 });
  assert.deepEqual(expandSnippet("abc"), { body: "abc", caret: 3 });
});

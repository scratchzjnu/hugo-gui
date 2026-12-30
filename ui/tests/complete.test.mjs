import test from "node:test";
import assert from "node:assert/strict";
import { completionsFor, applyCompletion, expandSnippet } from "../.build/complete.js";

test("[[ opens shortcode completions and filters as you type", () => {
  const all = completionsFor("hello [[");
  assert.ok(all);
  assert.equal(all.kind, "shortcode");
  assert.equal(all.prefixLen, 2);
  assert.ok(all.items.some((i) => i.label === "figure"));
  const filtered = completionsFor("hello [[you");
  assert.equal(filtered.prefixLen, 5);
  assert.deepEqual(filtered.items.map((i) => i.label), ["youtube"]);
});

test("{{ opens template completions without clashing with shortcode braces", () => {
  const ctx = completionsFor("{{ .Ti");
  assert.ok(ctx);
  assert.equal(ctx.kind, "template");
  assert.deepEqual(ctx.items.map((i) => i.label), [".Title"]);
  // A completed shortcode `{{< ... >}}` no longer triggers.
  assert.equal(completionsFor('{{< figure src="" >}}'), null);
});

test("unknown queries and plain text produce no popup", () => {
  assert.equal(completionsFor("[[zzz"), null);
  assert.equal(completionsFor("plain text "), null);
  assert.equal(completionsFor("{{ 1 + 2 }}"), null);
});

test("accepting replaces the trigger and places the caret at $0", () => {
  const text = 'before [[fig after';
  const caret = "before [[fig".length;
  const ctx = completionsFor(text.slice(0, caret));
  const item = ctx.items[0];
  const out = applyCompletion(text, caret, ctx, item);
  assert.equal(out.text, 'before {{< figure src="" alt="" caption="" >}} after');
  // Caret sits inside the src quotes.
  const beforeCaret = out.text.slice(0, out.caret);
  assert.ok(beforeCaret.endsWith('src="'), beforeCaret);
});

test("snippet expansion handles templates without a placeholder", () => {
  assert.deepEqual(expandSnippet("{{ .Title }}$0"), { body: "{{ .Title }}", caret: 12 });
  assert.deepEqual(expandSnippet("abc"), { body: "abc", caret: 3 });
});

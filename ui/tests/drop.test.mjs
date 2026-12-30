import test from "node:test";
import assert from "node:assert/strict";
import { dropPointInRect, caretIndexFromRange } from "../.build/drop.js";

const RECT = { left: 100, top: 50, right: 500, bottom: 450 };

test("physical drop position is scaled to CSS pixels and must land in the editor", () => {
  // 2x Retina display: physical (400, 300) -> CSS (200, 150), inside the editor.
  assert.deepEqual(dropPointInRect({ x: 400, y: 300 }, 2, RECT), { x: 200, y: 150 });
  assert.deepEqual(dropPointInRect({ x: 150, y: 60 }, 1, RECT), { x: 150, y: 60 });
  // Outside the editor rect -> caller falls back to the caret.
  assert.equal(dropPointInRect({ x: 50, y: 60 }, 1, RECT), null);
  assert.equal(dropPointInRect({ x: 4000, y: 300 }, 2, RECT), null);
  // Missing or malformed payload -> fallback, never throws.
  assert.equal(dropPointInRect(undefined, 2, RECT), null);
  assert.equal(dropPointInRect({ x: "1", y: 2 }, 1, RECT), null);
  assert.equal(dropPointInRect({ x: NaN, y: 2 }, 1, RECT), null);
  // Zero/NaN devicePixelRatio behaves as 1x.
  assert.deepEqual(dropPointInRect({ x: 150, y: 60 }, 0, RECT), { x: 150, y: 60 });
});

test("caret range maps to a clamped offset only for the textarea or a text node", () => {
  const ta = { tagName: "TEXTAREA" };
  const textNode = { nodeType: 3 };
  assert.equal(caretIndexFromRange({ startContainer: ta, startOffset: 12 }, ta, 20), 12);
  assert.equal(caretIndexFromRange({ startContainer: textNode, startOffset: 7 }, ta, 20), 7);
  // Offsets past the end are clamped; negative offsets (should not happen) clamp to 0.
  assert.equal(caretIndexFromRange({ startContainer: textNode, startOffset: 99 }, ta, 20), 20);
  assert.equal(caretIndexFromRange({ startContainer: ta, startOffset: -3 }, ta, 20), 0);
  // A range over some other element (preview pane, toolbar) is not a text caret here.
  assert.equal(caretIndexFromRange({ startContainer: { nodeType: 1 }, startOffset: 2 }, ta, 20), null);
  assert.equal(caretIndexFromRange(null, ta, 20), null);
});

test("dropped image is inserted at the pointer caret instead of the old selection", () => {
  // Mirrors main.ts: dropOffset wins when present, otherwise the textarea selection start.
  const value = "before\n after";
  const textarea = {
    value,
    selectionStart: value.length,
    result: "",
    setRangeText(text, start, end) { this.result = this.value.slice(0, start) + text + this.value.slice(end); },
  };
  const offset = caretIndexFromRange({ startContainer: { nodeType: 3 }, startOffset: 7 }, textarea, textarea.value.length);
  const at = offset !== null && offset <= textarea.value.length ? offset : textarea.selectionStart;
  textarea.setRangeText("![](pic.png)", at, at);
  assert.equal(textarea.result, "before\n![](pic.png) after");
});

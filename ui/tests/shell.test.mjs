import test from "node:test";
import assert from "node:assert/strict";
import { checkChip, railToggle, publishMenu, filterSites } from "../.build/shell.js";

test("check chip: Check before a run, then Ready / issues / errors", () => {
  assert.deepEqual(checkChip(null), { label: "Check", tone: "neutral" });
  assert.deepEqual(checkChip([]), { label: "✓ Ready", tone: "green" });
  assert.deepEqual(checkChip([{ severity: "Warning" }]), { label: "! 1 issue", tone: "amber" });
  assert.deepEqual(checkChip([{ severity: "warning" }, { severity: "warning" }]), { label: "! 2 issues", tone: "amber" });
  assert.deepEqual(checkChip([{ severity: "Error" }, { severity: "warning" }, { severity: "Error" }]), { label: "✕ 2 errors", tone: "red" });
  assert.deepEqual(checkChip([{ severity: "Note" }]), { label: "✓ Ready", tone: "green" });
});

test("rail toggle flips glyph and tooltip", () => {
  assert.deepEqual(railToggle(false), { glyph: "‹", title: "Hide sidebar ⌘\\" });
  assert.deepEqual(railToggle(true), { glyph: "›", title: "Show sidebar ⌘\\" });
});

test("publish menu only offers active destinations and counts them in the label", () => {
  const { active, allLabel } = publishMenu([{ id: "a" }, { id: "b", paused: true }, { id: "c" }]);
  assert.equal(active.length, 2);
  assert.equal(allLabel, "All destinations (2)");
  assert.equal(publishMenu([]).allLabel, "All destinations (0)");
});

test("rail search filters sites by name and skips archived", () => {
  const sites = [{ name: "亿点点思考" }, { name: "My Blog" }, { name: "Old", archived: true }];
  assert.equal(filterSites(sites, "").length, 2);
  assert.equal(filterSites(sites, "blog")[0].name, "My Blog");
  assert.equal(filterSites(sites, "old").length, 0);
  assert.equal(filterSites(sites, "  思考 ")[0].name, "亿点点思考");
});

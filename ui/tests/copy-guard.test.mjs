// L19 copy guard (issue 35 step 7): the shell speaks in labels, constraints and next steps only.
// Explanation sentences and removed entry-point bindings must not come back into ui/src/main.ts.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const src = readFileSync(join(root, "src", "main.ts"), "utf8");

const BANNED_COPY = [
  "Choose a section on the left",
  "Media library — choose a file",
  "Snapshots live in Application Support",
  "Each publish commits source locally first",
  "Arrow keys move · Space Quick Look",
  "Pick the folder that holds the site",
  "Built into an isolated folder first",
  "No build and no upload",
  "was not uploaded anywhere",
  "Running at ",
  'isRunning(st) ? "Running at',
  "Loading config…",
  "only issues device codes to registered OAuth Apps",
  "Create a token at github.com/settings/tokens",
  "is registered to GitHub account",
  "Banners are posted through macOS Notification Center",
  "Checks the release feed only",
  "used for source versioning and publishing",
  "A full diff preview is written to Site",
  "Running the pre-publish check for",
  "Committing source, pushing if enabled",
  "The site check found blocking errors",
  "The server is listening on localhost only",
  "Settings live in the config/ folder",
  "Configuration check · ready",
  "Configuration check · needs attention",
  "Show full diff",
];

// Entry points the redesign removed: the binding must not linger in the shell.
const REMOVED_BINDINGS = [
  'on("#page-sort"',
  'on("[data-filter]"',
  'on("[data-site-toggle]"',
  'on("#refresh-media"',
  'on("[data-rename-media]"',
  'on("[data-ql-media]"',
  'on("[data-trash-media]"',
  'on("#show-server-opts"',
  'on("#save-server-opts"',
  'id="page-sort"',
  'id="open-template-preview"',
  'data-site-toggle',
];

test("copy guard: explanation sentences stay out of the shell", () => {
  const hits = BANNED_COPY.filter((s) => src.includes(s));
  assert.deepEqual(hits, [], `banned copy still present: ${hits.join(" | ")}`);
});

test("copy guard: removed entry-point bindings are gone", () => {
  const hits = REMOVED_BINDINGS.filter((s) => src.includes(s));
  assert.deepEqual(hits, [], `removed bindings still present: ${hits.join(" | ")}`);
});

// Pure shell helpers (ADR-0008 / UI-SPEC §3) kept out of main.ts so node --test can cover them.

export interface Chip {
  label: string;
  tone: "neutral" | "green" | "amber" | "red";
}

/** Top-bar check chip: `Check` before any run, else ✓ Ready / ! n issues / ✕ n errors. */
export function checkChip(findings: { severity?: string }[] | null | undefined): Chip {
  if (!findings) return { label: "Check", tone: "neutral" };
  const errs = findings.filter((f) => String(f.severity ?? "").toLowerCase() === "error").length;
  const warns = findings.filter((f) => String(f.severity ?? "").toLowerCase() === "warning").length;
  if (errs) return { label: `✕ ${errs} ${errs === 1 ? "error" : "errors"}`, tone: "red" };
  if (warns) return { label: `! ${warns} ${warns === 1 ? "issue" : "issues"}`, tone: "amber" };
  return { label: "✓ Ready", tone: "green" };
}

/** Rail toggle: label/tooltip depends on the collapsed state (collapsed rail shows › in the top bar). */
export function railToggle(collapsed: boolean): { glyph: string; title: string } {
  return collapsed ? { glyph: "›", title: "Show sidebar ⌘\\" } : { glyph: "‹", title: "Hide sidebar ⌘\\" };
}

/** Publish ▾ menu model: only active (non-paused) destinations are offered. */
export function publishMenu<T extends { paused?: boolean }>(targets: T[]): { active: T[]; allLabel: string } {
  const active = targets.filter((t) => !t.paused);
  return { active, allLabel: `All destinations (${active.length})` };
}

/** Site list filter used by the rail search box. */
export function filterSites<T extends { name: string; archived?: boolean }>(sites: T[], query: string): T[] {
  const q = query.trim().toLowerCase();
  return sites.filter((s) => !s.archived && (!q || s.name.toLowerCase().includes(q)));
}

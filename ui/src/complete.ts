// Inline completion for the Markdown editor, mirroring HugoKit's two triggers:
//   `[[` offers site pages and inserts a `relref` link;
//   `{{` offers Hugo shortcodes (site layouts + built-in fallback) and, when the
//   query starts with `.`, template snippets for layouts/archetypes.
// Pure functions so they can be unit-tested in Node.

export interface CompletionItem {
  label: string;
  /** Text inserted instead of the trigger prefix; `$0` marks the caret position. */
  insert: string;
  hint?: string;
}

export interface CompletionContext {
  kind: "page" | "shortcode" | "template";
  /** Number of characters before the caret that the accepted item replaces. */
  prefixLen: number;
  query: string;
  items: CompletionItem[];
}

export interface CompletionData {
  /** Pages of the current site (content-relative paths such as `content/posts/hello.md`). */
  pages?: { title?: string | null; path: string }[];
  /** Shortcode names found in the site's layouts/shortcodes and theme layouts/shortcodes. */
  shortcodes?: string[];
  /** Parameters each site shortcode reads via `.Get`, keyed by shortcode name. */
  shortcodeParams?: Record<string, string[]>;
}

export interface ApplyResult {
  text: string;
  caret: number;
}

/** Remove `$0` from an insert template and report the caret offset within it. */
export function expandSnippet(insert: string): { body: string; caret: number } {
  const idx = insert.indexOf("$0");
  if (idx < 0) return { body: insert, caret: insert.length };
  return { body: insert.slice(0, idx) + insert.slice(idx + 2), caret: idx };
}

const BUILTIN_SHORTCODES: CompletionItem[] = [
  { label: "figure", insert: '{{< figure src="$0" alt="" caption="" >}}', hint: "image with caption" },
  { label: "youtube", insert: '{{< youtube "$0" >}}', hint: "YouTube video id" },
  { label: "vimeo", insert: '{{< vimeo "$0" >}}', hint: "Vimeo video id" },
  { label: "tweet", insert: '{{< tweet user="$0" id="" >}}', hint: "embedded post" },
  { label: "gist", insert: '{{< gist user "$0" >}}', hint: "GitHub gist" },
  { label: "highlight", insert: '{{< highlight lang="$0" >}}\n\n{{< /highlight >}}', hint: "code block" },
  { label: "ref", insert: '{{< ref "$0" >}}', hint: "link to another page" },
  { label: "relref", insert: '{{< relref "$0" >}}', hint: "relative link to a page" },
  { label: "details", insert: '{{< details title="$0" >}}\n\n{{< /details >}}', hint: "collapsible block" },
  { label: "notice", insert: '{{% notice note %}}\n$0\n{{% /notice %}}', hint: "notice box" },
];

const TEMPLATES: CompletionItem[] = [
  { label: ".Title", insert: "{{ .Title }}$0", hint: "page title" },
  { label: ".Date", insert: "{{ .Date }}$0", hint: "page date" },
  { label: ".Content", insert: "{{ .Content }}$0", hint: "rendered content" },
  { label: ".Summary", insert: "{{ .Summary }}$0", hint: "page summary" },
  { label: ".Permalink", insert: "{{ .Permalink }}$0", hint: "absolute URL" },
  { label: ".Site.Title", insert: "{{ .Site.Title }}$0", hint: "site title" },
  { label: "if", insert: "{{ if $0 }}\n\n{{ end }}", hint: "conditional" },
  { label: "range", insert: "{{ range $0 }}\n\n{{ end }}", hint: "loop" },
  { label: "with", insert: "{{ with $0 }}\n\n{{ end }}", hint: "context switch" },
  { label: "partial", insert: '{{ partial "$0" . }}', hint: "render a partial" },
  { label: "relURL", insert: '{{ "$0" | relURL }}', hint: "subpath-safe URL" },
  { label: "now", insert: "{{ now }}$0", hint: "current time" },
];

const PAGE_TRIGGER = /\[\[([^\[\]\n]*)$/;
const TEMPLATE_TRIGGER = /\{\{[ \t]*([A-Za-z0-9_.-]*)$/;

function filterItems(all: CompletionItem[], query: string): CompletionItem[] {
  if (!query) return all.slice();
  const q = query.toLowerCase();
  return all.filter((it) => it.label.toLowerCase().startsWith(q));
}

/** `content/posts/hello.md` -> `posts/hello`; `content/posts/hello/index.md` -> `posts/hello`. */
export function relrefTarget(path: string): string {
  let p = path.replace(/\\/g, "/").replace(/^\/+/, "");
  if (p.startsWith("content/")) p = p.slice("content/".length);
  p = p.replace(/\.(md|markdown|html)$/i, "");
  if (p.endsWith("/index")) p = p.slice(0, -"/index".length);
  if (p === "_index" || p.endsWith("/_index")) p = p.slice(0, p.length - "_index".length).replace(/\/$/, "");
  return p;
}

function pageItems(pages: NonNullable<CompletionData["pages"]>, query: string): CompletionItem[] {
  const q = query.trim().toLowerCase();
  const items: CompletionItem[] = [];
  for (const page of pages) {
    const target = relrefTarget(page.path);
    const title = (page.title ?? "").trim() || target;
    if (q && !title.toLowerCase().includes(q) && !target.toLowerCase().includes(q)) continue;
    items.push({ label: title, insert: `[${title}]({{< relref "${target}" >}})$0`, hint: target });
  }
  return items;
}

/** Hint shown next to a site shortcode: its name source plus the `.Get` params it reads. */
export function shortcodeHint(params: string[] | undefined): string {
  const named = (params ?? []).filter((p) => p.length > 0);
  return named.length ? `site shortcode · ${named.join(", ")}` : "site shortcode";
}

function shortcodeItems(shortcodes: string[] | undefined, query: string, params?: Record<string, string[]>): CompletionItem[] {
  const site: CompletionItem[] = (shortcodes ?? []).map((name) => ({ label: name, insert: `{{< ${name} >}}$0`, hint: shortcodeHint(params?.[name]) }));
  const seen = new Set(site.map((s) => s.label));
  const merged = site.concat(BUILTIN_SHORTCODES.filter((b) => !seen.has(b.label)));
  return filterItems(merged, query);
}

/** Inspect the text before the caret and return completion candidates, if any. */
export function completionsFor(before: string, data: CompletionData = {}): CompletionContext | null {
  const page = PAGE_TRIGGER.exec(before);
  if (page) {
    const query = page[1];
    const items = pageItems(data.pages ?? [], query);
    if (items.length) return { kind: "page", prefixLen: page[0].length, query, items };
    return null;
  }
  const tp = TEMPLATE_TRIGGER.exec(before);
  if (tp) {
    const query = tp[1];
    if (query.startsWith(".")) {
      const items = filterItems(TEMPLATES, query);
      if (items.length) return { kind: "template", prefixLen: tp[0].length, query, items };
      return null;
    }
    const items = shortcodeItems(data.shortcodes, query, data.shortcodeParams);
    if (items.length) return { kind: "shortcode", prefixLen: tp[0].length, query, items };
  }
  return null;
}

/** Replace the trigger (and any typed query) with the accepted item. */
export function applyCompletion(text: string, caret: number, ctx: CompletionContext, item: CompletionItem): ApplyResult {
  const start = caret - ctx.prefixLen;
  const { body, caret: offset } = expandSnippet(item.insert);
  if (start < 0) return { text, caret };
  return { text: text.slice(0, start) + body + text.slice(caret), caret: start + offset };
}

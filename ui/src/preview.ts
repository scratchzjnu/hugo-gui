// Where the Split / Preview panes point the preview iframe.
// The server state only knows the origin of the running Hugo server; the page knows its own
// site-relative URL (computed in Rust from the content path and front matter). Before this
// existed the iframe was pinned to the server root, so switching pages kept showing the home page.

export function pagePreviewUrl(base: string, pageUrl?: string | null): string {
  const origin = String(base ?? "").trim().replace(/\/+$/, "");
  let path = String(pageUrl ?? "").trim();
  if (!path) return origin + "/";
  if (!path.startsWith("/")) path = "/" + path;
  return origin + path;
}

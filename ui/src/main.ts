import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { completionsFor, applyCompletion, type CompletionContext } from "./complete";
import { dropPointInRect, caretIndexFromRange } from "./drop";
import { pagePreviewUrl } from "./preview";
import "./styles.css";

// ---------- types ----------
interface SiteRecord { id: string; name: string; path: string; pinned: boolean; group: string | null; emoji: string | null; archived: boolean; last_page: string | null; }
interface SiteEntry { record: SiteRecord; valid: boolean; warning: string | null; pages: number; drafts: number; active_targets: number; }
interface Page { path: string; url: string; section: string; title: string; date: string | null; draft: boolean; description?: string | null; tags: string[]; categories: string[]; publish_date?: string | null; expiry_date?: string | null; weight: number | null; is_section_landing: boolean; is_leaf_bundle: boolean; bundle_resources: string[]; word_count: number; char_count: number; reading_time_minutes: number; modified: number; }
interface ServerState { Stopped?: null; Starting?: null; Running?: { port: number; url: string; pid: number }; ObservingExternal?: { port: number; pid: number }; Failed?: string; }
interface Target { id: string; name: string; paused: boolean; kind: any; last_status?: string | null; last_published_at?: string | null; }

const S = {
  sites: [] as SiteEntry[],
  siteId: null as string | null,
  tab: "pages" as "pages" | "media" | "site",
  section: "server" as string,
  pages: [] as Page[],
  filter: "all",
  search: "",
  selected: null as Page | null,
  pageText: "",
  pageDirty: false,
  editorMode: "write" as "write" | "split" | "preview",
  showInspector: false,
  showLog: false,
  logs: [] as any[],
  logsErrorsOnly: false,
  server: {} as Record<string, ServerState>,
  media: [] as any[],
  siteSettings: null as any,
  shortcodes: [] as string[],
  shortcodeParams: {} as Record<string, string[]>,
  portConflict: null as { want: number; actual: number } | null,
  config: null as any,
  configRawDraft: "",
  configDiff: "",
  configPreview: "",
  check: null as any,
  history: [] as any[],
  themes: [] as any[],
  templateTree: [] as any[],
  selectedTemplate: null as string | null,
  targets: [] as Target[],
  settings: null as any,
  hugo: null as any,
  github: null as any,
  githubAuth: null as any,
  referenceQuery: "",
  reference: [] as any[],
  modal: null as null | { kind: string; data?: any },
  toast: "",
  fixPreview: null as any,
  lastPublish: null as any,
  crashReport: null as string | null,
  updateInfo: null as any,
  selectedMedia: null as any,
  showFind: false,
  findQuery: "",
  replaceQuery: "",
  checked: new Set<string>(),
  sortMode: "date" as "date" | "title" | "custom",
  completion: null as CompletionContext | null,
  completionIndex: 0,
  dropReady: false,
};

const $ = (sel: string) => document.querySelector(sel) as HTMLElement | null;
const esc = (s: any) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c] as string));
function toast(msg: string) { S.toast = msg; renderToast(); setTimeout(() => { if (S.toast === msg) { S.toast = ""; renderToast(); } }, 2600); }
function renderToast() {
  // Toggle visibility here too: a toast fired without a following render() (e.g. the error
  // `call` shows while a modal stays open) used to stay `display:none` from the last render.
  const el = $("#toast");
  if (el) { el.textContent = S.toast; el.style.display = S.toast ? "" : "none"; return; }
  if (S.toast) { const d = document.createElement("div"); d.id = "toast"; d.className = "toast"; d.textContent = S.toast; document.body.appendChild(d); }
}

async function call<T = any>(cmd: string, args?: any): Promise<T> {
  try { return await invoke<T>(cmd, args ?? {}); }
  catch (e: any) { toast(typeof e === "string" ? e : e?.message ?? String(e)); throw e; }
}

const curSite = () => S.sites.find((x) => x.record.id === S.siteId)?.record ?? null;
const serverState = (id: string | null) => (id ? S.server[id] ?? { Stopped: null } : { Stopped: null });
const isRunning = (st: ServerState) => !!(st.Running || st.ObservingExternal);
const portOf = (st: ServerState) => st.Running?.port ?? st.ObservingExternal?.port ?? 1313;
const urlOf = (st: ServerState) => st.Running?.url ?? `http://localhost:${portOf(st)}/`;
// Split / Preview show the selected page itself, not the server root (GitHub issue #2).
const previewUrlFor = (st: ServerState, p: Page | null) => pagePreviewUrl(urlOf(st), p?.url ?? "/");

// ---------- boot ----------
async function boot() {
  await refreshSites();
  await refreshHugo();
  S.settings = await call("get_settings");
  const opened: any = await call("on_app_open").catch(() => null);
  call("run_pending_url_actions").then((msgs: any) => { if (Array.isArray(msgs) && msgs.length) toast(msgs.join(" · ")); }).catch(() => null);
  await refreshSites();
  if (opened?.crash_report) {
    S.crashReport = opened.crash_report;
    S.modal = { kind: "crash" };
  }
  const first = S.sites.find((s) => !s.record.archived);
  if (first) await selectSite(first.record.id);
  render();
  setInterval(refreshServerStates, 2500);
  setInterval(() => { call("poll_server_notifications").then((ids: any) => { if (Array.isArray(ids) && ids.length) { for (const id of ids) { delete S.server[id]; } refreshServerStates(); } }).catch(() => null); }, 3000);
  setInterval(refreshLogsIfOpen, 1500);
  window.addEventListener("keydown", onKey);
  await installFileDrop();
  call("ui_heartbeat", { info: `boot-ok sites=${S.sites.length} pages=${S.pages.length} targets=${S.targets.length} crash=${S.crashReport ? "shown" : "none"} drop=${S.dropReady} dom=${document.querySelector("#app")?.innerHTML.length ?? 0} selected=${S.siteId ?? "none"}` }).catch(() => null);
}

async function refreshHugo() { S.hugo = await call("hugo_detect"); }

// GitHub sign-in (OAuth device flow). The client id belongs to the user's own OAuth App;
// it is stored in Settings, never baked into the binary.
let githubPollTimer: number | null = null;

async function refreshGithub() {
  try { S.github = await call("github_account_status"); }
  catch { S.github = { signed_in: false, client_id_set: false }; }
}

function stopGithubPolling() {
  if (githubPollTimer !== null) { window.clearTimeout(githubPollTimer); githubPollTimer = null; }
}

function scheduleGithubPoll(device: any) {
  const every = Math.max(5, Number(device.interval) || 5) * 1000;
  githubPollTimer = window.setTimeout(async () => {
    githubPollTimer = null;
    if (!S.githubAuth) return;
    // The code GitHub issued is only good for `expires_in`. Without this deadline an
    // unreachable network keeps a dead sign-in polling forever (each poll is now pending
    // instead of fatal, so nothing else would ever stop it).
    if (Number.isFinite(device.deadline) && Date.now() > device.deadline) {
      if (S.githubAuth?.device_code === device.device_code) {
        S.githubAuth = null;
        toast("GitHub sign-in expired — start again for a new code");
        render();
      }
      return;
    }
    let ok = false;
    try {
      ok = await call("github_poll_auth", { deviceCode: device.device_code, userCode: device.user_code, verificationUri: device.verification_uri, interval: device.interval, expiresIn: device.expires_in });
    } catch {
      // Expired or denied code: `call` already showed GitHub's reason.
      if (S.githubAuth?.device_code === device.device_code) { S.githubAuth = null; render(); }
      return;
    }
    if (!S.githubAuth || S.githubAuth.device_code !== device.device_code) return;
    if (!ok) { scheduleGithubPoll(device); return; }
    S.githubAuth = null;
    await refreshGithub();
    toast(`Signed in to GitHub${S.github?.login ? ` as ${S.github.login}` : ""}`);
    render();
  }, every);
}

async function startGithubSignIn() {
  try {
    const cid = ($("#set-gh-client") as HTMLInputElement | null)?.value.trim() ?? "";
    await call("github_set_client_id", { clientId: cid });
    S.settings = await call("get_settings");
    const device = await call("github_start_auth");
    stopGithubPolling();
    S.githubAuth = { ...device, deadline: Date.now() + (Number(device.expires_in) || 900) * 1000 };
    render();
    await call("open_url", { url: device.verification_uri });
    scheduleGithubPoll(device);
  } catch {
    // The command / `call` already reported why (missing client id, unknown app, ...).
  }
}

// Alternative to the device flow: a personal access token the user created themselves.
// The command verifies it against GitHub before storing it; a bad paste only shows the error.
async function signInWithGithubToken() {
  const input = $("#set-gh-token") as HTMLInputElement | null;
  try {
    await call("github_sign_in_with_token", { token: input?.value ?? "" });
    if (input) input.value = "";
    await refreshGithub();
    toast(`Signed in to GitHub${S.github?.login ? ` as ${S.github.login}` : ""}`);
    render();
  } catch {
    // `call` already showed GitHub's reason (empty token, 401 Bad credentials, ...).
  }
}

async function signOutGithub() {
  stopGithubPolling();
  S.githubAuth = null;
  await call("github_disconnect");
  await refreshGithub();
  toast("Signed out of GitHub");
  render();
}

function githubSectionHtml(s: any): string {
  const g = S.github;
  const auth = S.githubAuth;
  let status: string;
  if (g?.signed_in) {
    status = `Signed in${g.login ? ` as <b>${esc(g.login)}</b>${g.name ? ` (${esc(g.name)})` : ""}` : ""}${g.account_error ? ` · profile lookup failed: ${esc(g.account_error)}` : ""}.`;
  } else if (g) {
    status = "Not signed in. GitHub only issues device codes to registered OAuth Apps: create one at github.com/settings/applications (enable Device Flow) and paste its Client ID below.";
    if (g.ssh) {
      const shortKey = String(g.ssh.key_path ?? "").replace(/^\/Users\/[^/]+/, "~");
      status = `No token yet, but the SSH key <code>${esc(shortKey)}</code> on this Mac is registered to GitHub account <b>${esc(g.ssh.login)}</b>: publishing pushes over SSH without any token. Workflow status and setting Pages up still need a sign-in below.`;
    }
  } else {
    status = "Checking GitHub sign-in…";
  }
  if (auth) {
    return `<div class="small">${status}</div>
      <div class="small">Open <b>${esc(auth.verification_uri)}</b> and enter code <b style="font-size:15px;letter-spacing:1px">${esc(auth.user_code)}</b>. Waiting for approval…</div>
      <button class="btn" id="github-open">Open GitHub</button> <button class="btn" id="github-copy">Copy Code</button> <button class="btn" id="github-signout">Cancel</button>`;
  }
  const pat = g?.signed_in ? "" : `
    <details id="gh-pat">
      <summary class="small">Or sign in with a personal access token (no OAuth App needed)</summary>
      <div class="small">Create a token at github.com/settings/tokens with <b>repo</b> and <b>workflow</b> (classic), or Contents + Workflows + Pages read and write (fine-grained). It is checked with GitHub before being stored in the Keychain.</div>
      <div class="form-row"><label>Token</label><input id="set-gh-token" type="password" placeholder="ghp_… / github_pat_…" autocomplete="off" /></div>
      <button class="btn" id="github-token-signin">Sign in with Token</button>
    </details>`;
  return `<div class="small">${status}</div>
    <div class="form-row"><label>OAuth App Client ID</label><input id="set-gh-client" value="${esc(s.github_client_id ?? "")}" placeholder="Ov23li…" /></div>
    <button class="btn" id="github-signin">Sign in to GitHub…</button>${g?.signed_in ? ` <button class="btn" id="github-signout">Sign Out</button>` : ""}${pat}`;
}
async function refreshSites() {
  const res = await call("list_sites");
  S.sites = res.sites;
  for (const s of S.sites) await refreshServer(s.record.id);
}
async function refreshServer(id: string) { S.server[id] = await call("server_state", { siteId: id }); }
async function refreshServerStates() { for (const s of S.sites) await refreshServer(s.record.id); renderToolbar(); renderSidebar(); }

async function selectSite(id: string) {
  S.siteId = id;
  S.selected = null; S.pageText = ""; S.pageDirty = false; S.tab = "pages"; S.section = "server";
  S.siteSettings = await call("get_site_settings", { siteId: id });
  S.targets = await call("get_publish_targets", { siteId: id });
  await loadPages();
  const comp = await call("site_completions_cmd", { siteId: id }).catch(() => null);
  S.shortcodes = comp?.shortcodes ?? [];
  S.shortcodeParams = comp?.params ?? {};
  const rec = curSite();
  if (rec?.last_page) { const p = S.pages.find((x) => x.path === rec.last_page); if (p) await openPage(p); }
  render();
}

async function loadPages() {
  if (!S.siteId) return;
  S.pages = await call("scan_pages_cmd", { siteId: S.siteId });
}

// ---------- server ----------
async function startServer() {
  if (!S.siteId) return;
  try {
    const res = await call("start_server", { siteId: S.siteId });
    S.server[S.siteId] = res;
    const want = S.siteSettings?.server?.port;
    if (res?.Running?.port && want && res.Running.port !== want) {
      S.portConflict = { want, actual: res.Running.port };
      S.modal = { kind: "port-conflict", data: S.portConflict };
    }
  } catch {}
  render();
}
async function stopServer() { if (!S.siteId) return; await call("stop_server", { siteId: S.siteId }); await refreshServer(S.siteId); render(); }
async function restartServer() { if (!S.siteId) return; S.server[S.siteId] = await call("restart_server", { siteId: S.siteId }); render(); }

async function refreshLogs() { S.logs = await call("logs", { errorsOnly: S.logsErrorsOnly }); }
async function refreshLogsIfOpen() { if (S.showLog) { await refreshLogs(); renderLogDrawer(); } }

// ---------- pages ----------
async function openPage(p: Page) {
  if (!S.siteId) return;
  S.selected = p;
  const res = await call("read_page", { siteId: S.siteId, path: p.path });
  S.pageText = res.text;
  S.pageDirty = false;
  await call("update_site_record", { id: S.siteId, lastPage: p.path }).catch(() => null);
  render();
}
async function savePage() {
  if (!S.siteId || !S.selected) return;
  await call("save_page", { siteId: S.siteId, path: S.selected.path, text: S.pageText });
  S.pageDirty = false;
  toast("Saved");
  await loadPages();
  const updated = S.pages.find((p) => p.path === S.selected!.path);
  if (updated) S.selected = updated;
  render();
}
async function createPage() {
  const title = prompt("Page title");
  if (!title || !S.siteId) return;
  const section = prompt("Section (optional)", "") || undefined;
  const path = await call("create_page_cmd", { siteId: S.siteId, title, section });
  await loadPages();
  const p = S.pages.find((x) => x.path === path);
  if (p) await openPage(p);
}
async function saveFrontMatter(field: string, value: any, kind: string) {
  if (!S.siteId || !S.selected) return;
  const updates: any = { [field]: { kind, value } };
  const res = await call("save_front_matter", { siteId: S.siteId, path: S.selected.path, updates });
  if (res.changed) { S.pageText = res.text; toast("Front matter saved"); await loadPages(); }
}

const pageWhen = (p: Page): number | null => { const raw = p.publish_date || p.date; const t = raw ? Date.parse(raw) : NaN; return isNaN(t) ? null : t; };
const isFuture = (p: Page) => { const t = pageWhen(p); return t !== null && t > Date.now(); };
const isExpired = (p: Page) => { const t = p.expiry_date ? Date.parse(p.expiry_date) : NaN; return !isNaN(t) && t < Date.now(); };
const isPublished = (p: Page) => !p.draft && !isFuture(p) && !isExpired(p);
function filteredPages(): Page[] {
  let list = S.pages;
  if (S.filter === "drafts") list = list.filter((p) => p.draft);
  else if (S.filter === "published") list = list.filter((p) => isPublished(p));
  else if (S.filter === "scheduled") list = list.filter((p) => isFuture(p));
  else if (S.filter === "expired") list = list.filter((p) => isExpired(p));
  else if (S.filter === "changed") list = list.filter((p) => Date.now() - p.modified < 24 * 3600 * 1000);
  else if (S.filter.startsWith("section:")) list = list.filter((p) => p.section === S.filter.slice(8));
  if (S.search.trim()) {
    const q = S.search.toLowerCase();
    list = list.filter((p) => p.title.toLowerCase().includes(q) || p.path.toLowerCase().includes(q) || p.section.toLowerCase().includes(q));
  }
  const sorted = [...list];
  if (S.sortMode === "title") sorted.sort((a, b) => a.title.localeCompare(b.title));
  else if (S.sortMode === "custom") sorted.sort((a, b) => (a.weight ?? 999999) - (b.weight ?? 999999));
  return sorted;
}

// ---------- media ----------
async function loadMedia() { if (S.siteId) S.media = await call("list_media", { siteId: S.siteId }); }
async function quickLookMedia(path: string) { await call("quick_look_media", { siteId: S.siteId, path }); }
async function trashMedia(path: string) {
  if (!confirm(`Move ${path.split("/").pop()} to the Trash? Pages that reference it will be listed after the move.`)) return;
  const used = await call("trash_media", { siteId: S.siteId, path });
  if (Array.isArray(used) && used.length) toast(`Referenced by ${used.length} page(s) — update them`);
  S.selectedMedia = null;
  await loadMedia(); render();
}
async function renameMedia(from: string) {
  const name = prompt("New name", from.split("/").pop()); if (!name) return;
  const touched = await call("rename_media_cmd", { siteId: S.siteId, from, newName: name });
  if (Array.isArray(touched) && touched.length) toast(`Updated references in ${touched.length} page(s)`);
  await loadMedia(); render();
}
function moveMediaSelection(delta: number) {
  if (!S.media.length) return;
  const idx = S.media.findIndex((m: any) => m.path === S.selectedMedia?.path);
  const next = idx < 0 ? 0 : Math.min(S.media.length - 1, Math.max(0, idx + delta));
  S.selectedMedia = S.media[next]; render();
}

// ---------- config ----------
async function loadConfig() {
  if (!S.siteId) return;
  S.config = await call("get_config", { siteId: S.siteId });
  S.configRawDraft = S.config.doc.raw;
  S.configDiff = ""; S.configPreview = "";
}
async function previewConfig(updates: Record<string, string>) {
  if (!S.siteId) return;
  const res = await call("preview_config", { siteId: S.siteId, updates });
  S.configPreview = res.raw; S.configDiff = res.diff;
  render();
}
async function saveConfig() {
  if (!S.siteId || !S.config) return;
  await call("save_config_cmd", { siteId: S.siteId, expectedRaw: S.config.doc.raw, newRaw: S.configPreview || S.configRawDraft });
  toast("Config saved"); await loadConfig(); render();
}

// ---------- check / history / publishing / themes ----------
async function runCheck(force = true) {
  if (!S.siteId) return;
  S.check = await call("run_check_cmd", { siteId: S.siteId, force });
  render();
}
async function loadHistory() { if (S.siteId) S.history = await call("list_history", { siteId: S.siteId }); }
async function loadThemes() { if (S.siteId) { S.themes = await call("list_themes_cmd", { siteId: S.siteId }); S.templateTree = await call("template_tree_cmd", { siteId: S.siteId }); } }

async function planPublish(targetId: string) {
  if (!S.siteId) return;
  await call("run_check_cmd", { siteId: S.siteId, force: true });
  const changes = await call("plan_changes_cmd", { siteId: S.siteId, targetId });
  S.lastPublish = { stage: "changes", targetId, changes };
  render();
}
async function doPublish(targetId: string, password?: string) {
  if (!S.siteId) return;
  S.lastPublish = { stage: "uploading", targetId };
  render();
  const res = await call("publish_target_cmd", { siteId: S.siteId, targetId, password });
  S.lastPublish = { stage: "done", targetId, res };
  toast(res?.blocked ? "Publish blocked by check errors" : "Publish finished");
  S.targets = await call("get_publish_targets", { siteId: S.siteId });
  render();
}
// Set a GitHub Pages target up without publishing: git init/origin, .gitignore, baseURL,
// the managed workflow file, and GitHub Pages switched on when signed in.
async function doPrepareTarget(targetId: string) {
  if (!S.siteId) return;
  const actions: string[] = await call("github_prepare_target", { siteId: S.siteId, targetId });
  S.lastPublish = { stage: "prepared", targetId, actions };
  S.targets = await call("get_publish_targets", { siteId: S.siteId });
  render();
}
async function doPublishAll(ids: Set<string>, failedOnly = false) {
  if (!S.siteId) return;
  const list = failedOnly ? S.targets.filter((t) => ids.has(t.id)) : S.targets.filter((t) => ids.has(t.id));
  if (!list.length) return;
  S.lastPublish = { stage: "uploading", targetId: list[0].id };
  render();
  let results: any[];
  if (list.length === S.targets.filter((t) => !t.paused).length) {
    const res = await call("publish_all_cmd", { siteId: S.siteId });
    results = res.targets ?? [];
  } else {
    results = [];
    for (const t of list) {
      try { const res = await call("publish_target_cmd", { siteId: S.siteId, targetId: t.id }); results.push({ target: t.id, ok: !res?.blocked, error: res?.blocked ? "blocked by site check" : undefined }); }
      catch (e: any) { results.push({ target: t.id, ok: false, error: typeof e === "string" ? e : String(e?.message ?? e) }); }
    }
  }
  S.lastPublish = { stage: "all", results };
  S.targets = await call("get_publish_targets", { siteId: S.siteId });
  toast(`Published: ${results.filter((r) => r.ok).length} succeeded, ${results.filter((r) => !r.ok).length} failed`);
  render();
}

// ---------- render ----------
function render() {
  const app = $("#app")!;
  app.innerHTML = `
    <div class="app">
      ${renderSidebar()}
      <div class="main">
        ${renderToolbar()}
        <div class="workspace">
          ${renderListColumn()}
          ${renderMainColumn()}
        </div>
        ${S.showLog ? renderLogDrawerHtml() : ""}
      </div>
    </div>
    ${S.modal ? renderModal() : ""}
    <div id="toast" class="toast" style="${S.toast ? "" : "display:none"}">${esc(S.toast)}</div>
  `;
  bind();
  if (S.tab === "pages" && S.selected) attachEditorKeys();
}

function renderSidebar(): string {
  const sites = S.sites.filter((s) => !s.record.archived);
  const groups: Record<string, SiteEntry[]> = {};
  for (const s of sites) { const g = s.record.pinned ? "Pinned" : (s.record.group || "Sites"); (groups[g] ||= []).push(s); }
  let html = `<div class="sidebar"><div class="brand" data-tauri-drag-region="deep"><span class="dot-logo"></span>HugoKit RS</div>
    <input class="search" id="site-search" placeholder="Find a site" />
    <div class="site-list">`;
  for (const g of Object.keys(groups)) {
    html += `<div class="small" style="padding:6px 8px 2px;text-transform:uppercase;font-size:10px">${esc(g)}</div>`;
    for (const s of groups[g]) {
      const st = serverState(s.record.id);
      html += `<div class="site-row ${s.record.id === S.siteId ? "active" : ""}" data-site="${s.record.id}">
        <button class="site-dot ${isRunning(st) ? "running" : ""}" data-site-toggle="${s.record.id}" title="Start/Stop server"></button>
        <span class="name">${esc(s.record.emoji ?? "")} ${esc(s.record.name)}</span>
        ${s.record.pinned ? '<span class="small">📌</span>' : ""}
        <button class="site-menu-btn" data-site-menu="${s.record.id}" title="Site actions">⋯</button>
      </div>`;
    }
  }
  if (!sites.length) html += `<div class="empty">No sites yet.<br/>Add a Hugo site folder to begin.</div>`;
  html += `</div><button class="add-btn" id="add-site">＋ Add Site (⌘O)</button>
    <button class="add-btn" id="new-site">✧ New Site (⇧⌘N)</button>
    <button class="add-btn" id="open-settings">⚙ Settings (⌘,)</button></div>`;
  return html;
}

function renderToolbar(): string {
  const rec = curSite();
  // The overlay title bar leaves the whole window to the webview, so the drag region has to be
  // declared in HTML: toolbar background drags the window, buttons/links stay clickable (#1).
  if (!rec) return `<div class="toolbar" data-tauri-drag-region="deep"><span class="small">No site selected</span><span class="spacer"></span><button id="open-settings">Settings</button></div>`;
  const st = serverState(rec.id);
  const running = isRunning(st);
  const errs = S.logs.filter((l) => l.level === "Error").length;
  const target = S.targets[0];
  return `<div class="toolbar" data-tauri-drag-region="deep">
    <button id="start-server" class="${running ? "" : "primary"}" ${running ? "disabled" : ""}>▶ Start</button>
    <button id="stop-server" ${running ? "" : "disabled"}>■ Stop</button>
    <span class="server-pill">${running ? `<span style="color:var(--green)">●</span> <a href="#" id="open-browser">${esc(urlOf(st))}</a>` : "Stopped"} ${errs ? `· <span style="color:var(--red)">${errs} errors</span>` : ""}</span>
    <span class="spacer"></span>
    ${S.hugo && !S.hugo.found ? `<button id="install-hugo" class="primary">Install Hugo…</button>` : ""}
    <button id="toggle-log">Log (${S.logs.length})</button>
    <button id="open-check">Check</button>
    <button id="open-template-preview">Templates</button>
    <button id="open-reference">Reference</button>
    <button id="publish-btn" class="primary">Publish${target ? " to " + esc(target.name) : ""}</button>
  </div>`;
}

function renderListColumn(): string {
  if (!curSite()) return `<div class="col-list"></div>`;
  let html = `<div class="col-list"><div class="tabs">
    <button class="${S.tab === "pages" ? "active" : ""}" data-tab="pages">Pages</button>
    <button class="${S.tab === "media" ? "active" : ""}" data-tab="media">Media</button>
    <button class="${S.tab === "site" ? "active" : ""}" data-tab="site">Site</button>
  </div>`;
  if (S.tab === "pages") {
    const drafts = S.pages.filter((p) => p.draft).length;
    const sections = Array.from(new Set(S.pages.map((p) => p.section).filter(Boolean)));
    html += `<div class="list-header">
      <input id="page-search" placeholder="⌘F Search pages" value="${esc(S.search)}" />
      <div class="list-filters">
        <button class="chip ${S.filter === "all" ? "active" : ""}" data-filter="all">All ${S.pages.length}</button>
        <button class="chip ${S.filter === "published" ? "active" : ""}" data-filter="published">Published ${S.pages.filter(isPublished).length}</button>
        <button class="chip ${S.filter === "drafts" ? "active" : ""}" data-filter="drafts">Drafts ${drafts}</button>
        <button class="chip ${S.filter === "scheduled" ? "active" : ""}" data-filter="scheduled">Scheduled ${S.pages.filter(isFuture).length}</button>
        <button class="chip ${S.filter === "expired" ? "active" : ""}" data-filter="expired">Expired ${S.pages.filter(isExpired).length}</button>
        <button class="chip ${S.filter === "changed" ? "active" : ""}" data-filter="changed">Changed ${S.pages.filter((p) => Date.now() - p.modified < 24 * 3600 * 1000).length}</button>
        ${sections.map((s) => `<button class="chip ${S.filter === "section:" + s ? "active" : ""}" data-filter="section:${esc(s)}">${esc(s || "(root)")}</button>`).join("")}
      </div>
      <div class="list-filters" style="align-items:center">
        <select id="page-sort" title="Sort pages">
          <option value="date" ${S.sortMode === "date" ? "selected" : ""}>Sort: Date</option>
          <option value="title" ${S.sortMode === "title" ? "selected" : ""}>Sort: Title</option>
          <option value="custom" ${S.sortMode === "custom" ? "selected" : ""}>Sort: Custom order</option>
        </select>
        ${S.checked.size ? `<button class="btn small primary" id="batch-edit">Batch Edit (${S.checked.size})…</button> <button class="btn small" id="clear-checked">Clear</button>` : ""}
      </div>
      <button class="btn small" id="new-page">＋ New Page (⌘N)</button>
    </div><div class="page-list">`;
    for (const p of filteredPages()) {
      const isChecked = S.checked.has(p.path);
      html += `<div class="page-row ${S.selected?.path === p.path ? "active" : ""}" data-page="${esc(p.path)}">
        <span class="title"><input type="checkbox" class="page-check" data-check="${esc(p.path)}" ${isChecked ? "checked" : ""}/> ${p.draft ? "◌ " : ""}${esc(p.title)} ${p.is_leaf_bundle ? `<span class="pill">📁 ${p.bundle_resources.length}</span>` : ""} ${p.is_section_landing ? `<span class="pill">section</span>` : ""}
          ${S.sortMode === "custom" ? `<button class="btn small" data-move-page="up" data-path="${esc(p.path)}" title="Move up">↑</button><button class="btn small" data-move-page="down" data-path="${esc(p.path)}" title="Move down">↓</button>` : ""}</span>
        <span class="meta">${esc(p.section || "(root)")} ${p.date ? "· " + esc(String(p.date).slice(0, 10)) : ""} · ${p.word_count} words${p.weight !== null && p.weight !== undefined ? " · weight " + p.weight : ""}</span>
      </div>`;
    }
    if (!S.pages.length) html += `<div class="empty">This site has no pages yet. Press ⌘N to create one.</div>`;
    html += `</div>`;
  } else if (S.tab === "media") {
    html += `<div class="list-header"><button class="btn small" id="new-album">＋ New Album</button> <button class="btn small" id="refresh-media">Refresh</button></div><div class="media-area"><div class="media-grid">`;
    for (const m of S.media) {
      const act = S.selectedMedia?.path === m.path ? "active" : "";
      html += `<div class="media-card ${act}" data-media="${esc(m.path)}"><div class="thumb">${m.is_image ? "🖼" : "📄"}</div><b>${esc(m.name)}</b><span class="small">${esc(m.album)} · ${(m.size / 1024).toFixed(0)} KB</span>
        <button class="btn small" data-ql-media="${esc(m.path)}">Quick Look</button>
        <button class="btn small" data-rename-media="${esc(m.path)}">Rename</button>
        <button class="btn small danger" data-trash-media="${esc(m.path)}">Trash</button></div>`;
    }
    if (!S.media.length) html += `<div class="empty">No media yet. Use Add Media for a new album, or drop files in Finder.</div>`;
    html += `</div><div class="small" style="padding:8px 2px">Arrow keys move · Space Quick Look · Return rename · ⌘⌫ move to Trash</div></div>`;
  } else {
    const sections = ["server", "config", "publishing", "theme", "check", "history", "general"];
    html += `<div class="section-tabs">${sections.map((s) => `<button class="${S.section === s ? "active" : ""}" data-section="${s}">${s[0].toUpperCase() + s.slice(1)}</button>`).join("")}</div>
      <div class="site-pane">${renderSiteSection()}</div>`;
  }
  html += `</div>`;
  return html;
}

function renderMainColumn(): string {
  if (!curSite()) return `<div class="col-main"><div class="empty">Open or create a Hugo site to get started.</div></div>`;
  if (S.tab !== "pages") {
    if (S.tab === "site" && S.section === "check") return `<div class="col-main"><div class="site-pane">${renderCheckView()}</div></div>`;
    return `<div class="col-main"><div class="empty">${S.tab === "media" ? "Media library — choose a file on the left to preview." : "Choose a section on the left."}</div></div>`;
  }
  if (!S.selected) return `<div class="col-main"><div class="empty">Select a page, or press ⌘N to write a new one.</div></div>`;
  const p = S.selected;
  const st = serverState(S.siteId);
  const running = isRunning(st);
  const previewUrl = previewUrlFor(st, p);
  let html = `<div class="col-main"><div class="editor-wrap"><div class="editor">
    <h2>${esc(p.title)} ${S.pageDirty ? "•" : ""}</h2>
    <div class="mode-bar">
      <button class="chip ${S.editorMode === "write" ? "active" : ""}" data-mode="write">Write</button>
      <button class="chip ${S.editorMode === "split" ? "active" : ""}" data-mode="split">Split</button>
      <button class="chip ${S.editorMode === "preview" ? "active" : ""}" data-mode="preview">Preview</button>
      <span class="spacer" style="flex:1"></span>
      <button class="btn small" id="save-page">Save ⌘S</button>
      <button class="btn small" id="toggle-find">Find ⌘F</button>
      <button class="btn small" id="toggle-inspector">Inspector</button>
      <button class="btn small" id="open-editor">Open in Editor</button>
    </div>
    ${S.showFind && S.editorMode !== "preview" ? `<div class="find-bar"><input id="find-input" placeholder="Find in page" value="${esc(S.findQuery)}" /><input id="replace-input" placeholder="Replace with" value="${esc(S.replaceQuery)}" /><button class="btn small" id="find-next">Next</button><button class="btn small" id="replace-all">Replace All</button><button class="btn small" id="find-close">✕</button></div>` : ""}
    ${S.editorMode === "preview" ? `<div class="preview-frame">${previewIframeHtml(previewUrl, running)}</div>` : `<textarea id="page-editor">${esc(S.pageText)}</textarea>`}
    <div class="foot"><span>${p.word_count} words · ${p.char_count} chars · ${p.reading_time_minutes} min read</span><span>${esc(p.path)}</span></div>
  </div>`;
  if (S.editorMode === "split") {
    html += `<div class="preview-pane"><div class="small" style="padding:6px 10px;border-bottom:1px solid var(--border)">${running ? esc(previewUrl) : "Server not running — press Start to load themed preview"}</div>
      ${previewIframeHtml(previewUrl, running)}</div>`;
  }
  if (S.showInspector) html += renderInspector(p);
  html += `</div></div>`;
  return html;
}

// Both Split and Preview load the selected page's own URL; a stopped server gets a hint, not a dead iframe.
function previewIframeHtml(url: string, running: boolean): string {
  if (!running) return `<div class="small" style="padding:12px">Start the server to see the themed preview.</div>`;
  return `<iframe title="Page preview" src="${esc(url)}"></iframe>`;
}

function renderInspector(p: Page): string {
  return `<div class="inspector">
    <div class="section-title">Page</div>
    <label>Title <input id="fm-title" value="${esc(p.title)}" /></label>
    <label>Date <input id="fm-date" value="${esc(p.date ?? "")}" placeholder="2026-01-31" /></label>
    <label style="flex-direction:row;align-items:center;gap:6px"><input type="checkbox" id="fm-draft" ${p.draft ? "checked" : ""}/> Draft</label>
    <label>Tags <input id="fm-tags" value="${esc(p.tags.join(", "))}" /></label>
    <label>Categories <input id="fm-categories" value="${esc(p.categories.join(", "))}" /></label>
    <button class="btn small" id="save-fm">Save front matter</button>
    <div class="hr"></div>
    <div class="section-title">Resources (${p.bundle_resources.length})</div>
    ${p.bundle_resources.map((r) => `<div class="small">${esc(r)}</div>`).join("") || `<div class="small">None</div>`}
    <div class="hr"></div>
    <button class="btn small" id="show-backlinks">Linked from…</button>
    <button class="btn small" id="show-outline">Outline</button>
    <button class="btn small" id="show-versions">Versions</button>
    <div id="inspector-extra" class="small"></div>
    <div class="hr"></div>
    <div class="section-title">Page actions</div>
    <button class="btn small" id="copy-page">Duplicate</button>
    <button class="btn small" id="rename-page">Rename / Move…</button>
    <button class="btn small" id="translate-page">Translate…</button>
    <button class="btn small" id="save-archetype">Save as Archetype…</button>
    <button class="btn small danger" id="delete-page">Move to Trash…</button>
  </div>`;
}

function renderSiteSection(): string {
  if (!curSite()) return "";
  switch (S.section) {
    case "server": {
      const opts = S.siteSettings?.server ?? { port: 1313, build_drafts: true, build_future: false, build_expired: false, disable_fast_render: false, bind_all: false, open_browser: false };
      const st = serverState(S.siteId);
      return `<h3>Server</h3>
        <div class="small">${isRunning(st) ? "Running at " + esc(urlOf(st)) : "Stopped"}</div>
        <div class="form-row"><button class="btn" id="show-qr">LAN Preview QR…</button></div>
        <div class="form-row"><label>Port</label><input id="srv-port" type="number" value="${opts.port}" /></div>
        <label><input type="checkbox" data-srv="build_drafts" ${opts.build_drafts ? "checked" : ""}/> Include drafts (--buildDrafts)</label><br/>
        <label><input type="checkbox" data-srv="build_future" ${opts.build_future ? "checked" : ""}/> Include future content (--buildFuture)</label><br/>
        <label><input type="checkbox" data-srv="build_expired" ${opts.build_expired ? "checked" : ""}/> Include expired content (--buildExpired)</label><br/>
        <label><input type="checkbox" data-srv="disable_fast_render" ${opts.disable_fast_render ? "checked" : ""}/> Disable fast render (--disableFastRender)</label><br/>
        <label><input type="checkbox" data-srv="bind_all" ${opts.bind_all ? "checked" : ""}/> Preview on this network (--bind 0.0.0.0)</label><br/>
        <div class="form-row"><button class="btn" id="save-server-opts">Save server options</button>
        <button class="btn" id="restart-server">Restart</button>
        <button class="btn" id="clear-hugo-cache">Clear Cache</button>
        <button class="btn danger" id="clean-public">Clean public/</button></div>`;
    }
    case "config": {
      if (!S.config) return `<div class="small">Loading config…</div>`;
      const doc = S.config.doc;
      if (doc.is_config_dir) return `<h3>Config</h3><div class="small">Settings live in the config/ folder. Open it in Finder to edit them.</div><button class="btn" id="reveal-site">Open in Finder</button>`;
      const sections = S.config.sections as any[];
      return `<h3>Config — ${esc(doc.relative_path)}</h3>
        ${sections.map((sec) => `<div class="section-title">${esc(sec.name)}</div>${sec.fields.map((f: any) => `<div class="form-row"><label>${esc(f.key)}</label><input data-cfg="${esc(f.key)}" value="${esc(f.value)}" /></div>`).join("")}`).join("")}
        <div class="section-title">Raw</div>
        <textarea id="cfg-raw" style="width:100%;height:160px;font-family:monospace;font-size:12px">${esc(S.configPreview || S.configRawDraft)}</textarea>
        ${S.configDiff ? `<div class="section-title">Changes</div>${diffHtml(S.configDiff)}` : ""}
        <div class="form-row"><button class="btn primary" id="save-config">Save ⌘S</button><button class="btn" id="revert-config">Revert</button><button class="btn" id="reveal-site">Reveal in Finder</button></div>`;
    }
    case "publishing": {
      const build = S.siteSettings?.build ?? {};
      return `<h3>Publishing</h3>
        <div class="small">Targets: ${S.targets.length}</div>
        ${S.targets.map((t) => `<div class="finding"><div class="body"><div class="title">${esc(t.name || t.id)} ${t.paused ? "<span class='pill'>paused</span>" : ""}</div>
          <div class="small">${t.kind?.kind === "GitHubPages" ? "GitHub Pages · " + esc(t.kind.repo ?? t.kind.GitHubPages?.repo ?? "") : "Host · " + esc(t.kind.Host?.host ?? t.kind.host ?? "")}</div></div>
          ${t.kind?.kind === "GitHubPages" ? `<button class="btn small" data-prepare-target="${esc(t.id)}">Set Up Pages</button>` : ""}
          <button class="btn small" data-publish-target="${esc(t.id)}">Publish Here</button>
          <button class="btn small" data-remove-target="${esc(t.id)}">Remove</button></div>`).join("")}
        <button class="btn" id="add-target">＋ Add Target…</button>
        <div class="hr"></div>
        <div class="section-title">Build flags</div>
        ${[["minify", "--minify"], ["gc", "--gc"], ["build_drafts", "--buildDrafts"], ["build_future", "--buildFuture"], ["build_expired", "--buildExpired"], ["clean_destination_dir", "--cleanDestinationDir"], ["enable_git_info", "--enableGitInfo"]].map(([k, label]) => `<label><input type="checkbox" data-build="${k}" ${build[k] ? "checked" : ""}/> ${label}</label><br/>`).join("")}
        <div class="form-row"><label>Environment</label><input id="build-env" value="${esc(build.environment ?? "")}" placeholder="default" /></div>
        <button class="btn" id="save-build-opts">Save build flags</button>`;
    }
    case "theme":
      return `<h3>Themes</h3>
        ${S.themes.map((t) => `<div class="small">${t.active ? "● " : "○ "}${esc(t.name)} ${t.exists_on_disk ? "" : "(missing on disk)"}</div>`).join("") || `<div class="small">No themes configured.</div>`}
        <div class="form-row"><label>New theme</label><input id="new-theme-name" placeholder="my-theme" /></div>
        <label><input type="checkbox" id="theme-placeholder"/> Include placeholder content</label><br/>
        <label><input type="checkbox" id="theme-activate" checked/> Set as active theme</label><br/>
        <button class="btn" id="create-theme">New Blank Theme</button>
        <div class="hr"></div>
        <div class="section-title">Template Preview (⇧⌘T)</div>
        ${S.templateTree.map((t) => `<div class="small" style="cursor:pointer" data-template="${esc(t.path)}">${S.selectedTemplate === t.path ? "▸ " : "  "}${esc(t.path)} <span class="pill">${esc(t.source)}</span></div>`).join("")}`;
    case "history":
      return `<h3>History</h3><div class="small">Snapshots live in Application Support, never in your repository.</div>
        <button class="btn small" id="refresh-history">Refresh</button>
        ${S.history.map((op) => `<div class="finding"><div class="body"><div class="title">${esc(op.label)}</div><div class="small">${new Date(op.created_at).toLocaleString()} · ${op.changes.length} file(s)</div>
          ${op.changes.map((c: any) => `<div class="small">${esc(c.path)} <button class="btn small" data-undo-file="${esc(op.id)}|${esc(c.path)}">Undo File</button></div>`).join("")}
          </div><button class="btn small" data-restore-op="${esc(op.id)}">Restore</button></div>`).join("")}
        ${!S.history.length ? `<div class="empty">No history yet.</div>` : ""}`;
    case "general":
      return `<h3>Overview</h3><div class="small">${esc(curSite()?.path ?? "")}</div>
        <div class="stat-grid"><div class="stat"><b>${S.pages.length}</b>pages</div><div class="stat"><b>${S.pages.filter((p) => p.draft).length}</b>drafts</div><div class="stat"><b>${S.targets.length}</b>targets</div></div>
        <button class="btn" id="reveal-site">Reveal in Finder</button>
        <button class="btn" id="copy-site-path">Copy path</button>`;
    default: return "";
  }
}

function diffHtml(diff: string): string {
  return `<div class="diff">${diff.split("\n").map((l) => `<span class="diff-line ${l.startsWith("+") ? "add" : l.startsWith("-") ? "del" : ""}">${esc(l)}</span>`).join("")}</div>`;
}

function renderCheckView(): string {
  if (!S.check) return `<div class="empty">Press “Run Check” to build the site into .hugokit/ and inspect it.</div><button class="btn primary" id="run-check">Run Check</button>`;
  const r = S.check;
  const scoreClass = r.score == null ? "" : r.score >= 80 ? "green" : r.score >= 50 ? "orange" : "red";
  return `<div style="display:flex;align-items:center;gap:14px"><div class="score ${scoreClass}">${r.score ?? "—"}</div>
      <div><b>${r.built ? "Site checked" : "Build failed"}</b><div class="small">${esc(r.command ?? "")}</div></div>
      <span style="flex:1"></span><button class="btn primary" id="run-check">Check Again</button></div>
    <div class="stat-grid">
      <div class="stat"><b>${r.stats.html_pages}</b>HTML pages</div>
      <div class="stat"><b>${(r.stats.asset_bytes / 1024).toFixed(0)} KB</b>assets</div>
      <div class="stat"><b>${(r.stats.build_seconds ?? 0).toFixed(2)}s</b>build time</div>
      <div class="stat"><b>${esc(r.stats.hugo_version ?? "")}</b>Hugo</div>
    </div>
    <ul class="findings">${r.findings.map((f: any) => `<li class="finding">
      <span class="sev ${f.severity}">${f.severity}</span>
      <div class="body"><div class="title">${esc(f.title)}</div><div class="small">${esc(f.detail)}</div>${f.file ? `<div class="small">${esc(f.file)}</div>` : ""}</div>
      ${f.fix ? `<button class="btn small" data-fix="${esc(f.fix)}" data-fix-file="${esc(f.file ?? "")}" data-fix-detail="${esc(f.detail ?? "")}">Fix…</button>` : ""}
      ${f.fix === "workflow-conflict" ? `<button class="btn small" data-fix="workflow-conflict-actions" data-fix-file="${esc(f.file ?? "")}" data-fix-detail="${esc(f.detail ?? "")}">Keep Actions…</button>` : ""}
    </li>`).join("")}</ul>`;
}

function renderLogDrawerHtml(): string {
  return `<div class="log-drawer">
    <div class="bar"><b>Log</b>
      <button class="chip ${!S.logsErrorsOnly ? "active" : ""}" data-log-filter="all">All</button>
      <button class="chip ${S.logsErrorsOnly ? "active" : ""}" data-log-filter="errors">Errors</button>
      <span style="flex:1"></span>
      <button class="btn small" id="clear-logs">Clear</button><button class="btn small" id="export-logs">Export…</button>
    </div>
    <div class="entries">${S.logs.map((l) => `<div class="log-entry ${l.level.toLowerCase()}">${esc(l.text)}</div>`).join("") || "<span class='small'>No log output yet.</span>"}</div>
  </div>`;
}
function renderLogDrawer() { const el = $(".log-drawer"); if (el) el.outerHTML = renderLogDrawerHtml(); }

function renderModal(): string {
  const m = S.modal!;
  if (m.kind === "settings") {
    const s = S.settings;
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Settings</h3>
      <label><input type="checkbox" id="set-menu-bar" ${s.show_menu_bar_icon ? "checked" : ""}/> Show menu bar icon</label><br/>
      <label><input type="checkbox" id="set-restart" ${s.restart_servers_on_open ? "checked" : ""}/> Start servers again when HugoKit opens</label><br/>
      <label><input type="checkbox" id="set-changes" ${s.show_changes_before_publishing ? "checked" : ""}/> Show changes before publishing</label><br/>
      <div class="form-row"><label>Appearance</label><select id="set-appearance">${["flat", "warm-gradient", "quartet", "liquid-glass"].map((a) => `<option value="${a}" ${s.appearance === a ? "selected" : ""}>${a}</option>`).join("")}</select></div>
      <div class="section-title">Notifications</div>
      ${Object.keys(s.notifications).map((k) => `<label><input type="checkbox" data-notif="${k}" ${s.notifications[k] ? "checked" : ""}/> ${k.replace(/_/g, " ")}</label><br/>`).join("")}
      <div class="small">Banners are posted through macOS Notification Center. If none appear, allow notifications for Script Editor / HugoKit RS in System Settings.</div>
      <button class="btn" id="open-notif-settings">Open Notification Settings…</button>
      <div class="section-title">Hugo</div>
      <div class="small">${S.hugo?.found ? `Hugo ${esc(S.hugo.info.version)}${S.hugo.info.extended ? " (extended)" : ""} at ${esc(S.hugo.info.path)}` : "Hugo not found"}</div>
      <button class="btn" id="settings-retry-hugo">Retry Detection</button> <button class="btn" id="settings-install-hugo">Install Hugo</button>
      <div class="section-title">GitHub</div>
      ${githubSectionHtml(s)}
      <div class="section-title">Updates</div>
      <div class="small">Current version ${esc(S.hugo?.app_version ?? "0.1.0")}. Checks the release feed only — no identifiers are sent.</div>
      <button class="btn" id="check-update">Check for Updates…</button>
      <div class="hr"></div>
      <button class="btn primary" id="save-settings">Save</button> <button class="btn" data-close-modal="1">Close</button>
    </div></div>`;
  }
  if (m.kind === "add-site") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Add Site</h3>
      <div class="form-row"><label>Site folder</label><input id="add-site-path" placeholder="/Users/you/site" /></div>
      <button class="btn primary" id="do-add-site">Add Existing Site</button>
      <div class="hr"></div><div class="section-title">Watch a folder</div>
      <div class="form-row"><label>Projects folder</label><input id="watch-folder-path" placeholder="/Users/you/Developer" /></div>
      <button class="btn" id="do-watch-folder">Watch Folder</button>
      <div class="hr"></div><div class="section-title">Import from Git URL</div>
      <div class="form-row"><label>URL</label><input id="import-url" placeholder="https://github.com/you/site" /></div>
      <div class="form-row"><label>Into folder</label><input id="import-parent" placeholder="/Users/you/Developer" /></div>
      <button class="btn" id="do-import-git">Clone and Add</button>
    </div></div>`;
  }
  if (m.kind === "new-site") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Create New Site</h3>
      <div class="form-row"><label>Name</label><input id="ns-name" placeholder="my-site" /></div>
      <div class="form-row"><label>Location</label><input id="ns-parent" placeholder="/Users/you/Developer" /></div>
      <div class="form-row"><label>Template</label><select id="ns-template"><option value="starter">HugoKit Starter</option><option value="blank">Blank (hugo new site)</option></select></div>
      <div class="form-row"><label>Config format</label><select id="ns-format"><option>toml</option><option>yaml</option><option>json</option></select></div>
      <div class="small">Starter sections</div>
      <label><input type="checkbox" id="ns-opt-blog" checked/> Blog</label>
      <label><input type="checkbox" id="ns-opt-projects" checked/> Projects</label>
      <label><input type="checkbox" id="ns-opt-about" checked/> About page</label>
      <label><input type="checkbox" id="ns-opt-theme" checked/> Theme toggle</label>
      <label><input type="checkbox" id="ns-opt-tags" checked/> Tags &amp; categories</label><br/>
      <label><input type="checkbox" id="ns-git" checked/> Initialise Git repository</label><br/>
      <button class="btn primary" id="do-create-site">Create Site</button>
    </div></div>`;
  }
  if (m.kind === "target") {
    const kind = m.data?.kind ?? "host";
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Add Publish Target</h3>
      <div class="form-row"><label>Type</label><select id="tgt-kind"><option value="host" ${kind === "host" ? "selected" : ""}>FTP / SFTP</option><option value="github" ${kind === "github" ? "selected" : ""}>GitHub Pages</option></select></div>
      <div id="tgt-host" style="${kind === "host" ? "" : "display:none"}">
        <div class="form-row"><label>Protocol</label><select id="tgt-proto"><option value="sftp">SFTP</option><option value="ftp">FTP (legacy)</option></select></div>
        <div class="form-row"><label>Host</label><input id="tgt-host-name" placeholder="ssh.example.com" /></div>
        <div class="form-row"><label>Port</label><input id="tgt-port" type="number" value="22" /></div>
        <div class="form-row"><label>Username</label><input id="tgt-user" /></div>
        <div class="form-row"><label>Password</label><input id="tgt-pass" type="password" /></div>
        <div class="form-row"><label>Remote path</label><input id="tgt-remote" placeholder="/public_html" /></div>
        <div class="form-row"><label>Public URL</label><input id="tgt-public" placeholder="https://example.com/" /></div>
      </div>
      <div id="tgt-gh" style="${kind === "github" ? "" : "display:none"}">
        <div class="form-row"><label>Repository</label><input id="gh-repo" placeholder="you/my-blog" /></div>
        <div class="form-row"><label>Branch</label><input id="gh-branch" value="main" /></div>
        <div class="form-row"><label>Strategy</label><select id="gh-strategy"><option value="GitHubActions">GitHub Actions</option><option value="BuiltSiteBranch">Built site branch (gh-pages)</option></select></div>
        <div class="form-row"><label>baseURL</label><input id="gh-baseurl" placeholder="auto from repo" /></div>
      </div>
      <div class="form-row"><label>Name (optional)</label><input id="tgt-name" placeholder="production" /></div>
      <button class="btn primary" id="do-add-target">Done</button>
      <button class="btn" id="do-test-target">Test Connection</button>
    </div></div>`;
  }
  if (m.kind === "fix") {
    const p = S.fixPreview;
    const hasWork = !!(p?.files?.length || p?.note);
    return `<div class="modal-backdrop"><div class="modal"><h3>Fix Preview — ${esc(p?.fix_id ?? "")}</h3>
      ${p?.files?.length ? p.files.map((f: any) => `<div class="small"><b>${esc(f.path)}</b></div>${diffHtml(f.diff)}`).join("") : `<div class="small">Nothing to change.</div>`}
      ${p?.note ? `<div class="small" style="margin-top:8px"><b>${esc(p.note)}</b></div>` : ""}
      <div class="hr"></div>
      <button class="btn primary" id="apply-fix" ${hasWork ? "" : "disabled"}>Apply</button>
      <button class="btn" data-close-modal="1">Cancel</button>
    </div></div>`;
  }
  if (m.kind === "port-conflict") {
    const d = m.data ?? S.portConflict;
    return `<div class="modal-backdrop"><div class="modal"><h3>Port ${esc(String(d.want))} is in use</h3>
      <div class="small">Another program is already listening on port ${esc(String(d.want))}. Hugo started on http://localhost:${esc(String(d.actual))}/ instead.</div>
      <div class="hr"></div>
      <button class="btn primary" id="port-keep">Keep port ${esc(String(d.actual))} as default</button>
      <button class="btn" id="port-stop">Stop the server</button>
    </div></div>`;
  }
  if (m.kind === "reference") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal" style="width:min(860px,96vw)"><h3>Hugo Reference — 195 entries</h3>
      <input id="ref-search" placeholder="Search functions, variables, config keys…" value="${esc(S.referenceQuery)}" style="width:100%;padding:7px" />
      <div style="max-height:55vh;overflow:auto;margin-top:10px">
      ${S.reference.map((e) => `<div style="padding:6px 0;border-bottom:1px solid var(--border)"><b>${esc(e.name)}</b> <span class="pill">${esc(e.category)}</span><div class="small">${esc(e.summary)}</div></div>`).join("")}
      </div><button class="btn" data-close-modal="1">Close</button></div></div>`;
  }
  if (m.kind === "batch") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Batch Edit (${S.checked.size} pages)</h3>
      <div class="small">A full diff preview is written to Site › History before anything changes.</div>
      <div class="form-row"><label>Draft state</label><select id="be-draft"><option value="keep">Keep as is</option><option value="draft">Mark as draft</option><option value="publish">Publish (not draft)</option></select></div>
      <div class="form-row"><label>Add tags</label><input id="be-add-tags" placeholder="comma, separated" /></div>
      <div class="form-row"><label>Remove tags</label><input id="be-remove-tags" placeholder="comma, separated" /></div>
      <button class="btn primary" id="apply-batch-edit">Apply to ${S.checked.size} pages</button>
      <button class="btn" data-close-modal="1">Cancel</button></div></div>`;
  }
  if (m.kind === "qr") {
    const q = m.data;
    const hint = q.bind_all
      ? (q.lan_url ? "Scan on a phone or tablet on the same Wi-Fi network:" : "Bound to 0.0.0.0 but no LAN address was found. Join a Wi-Fi network and try again.")
      : "The server is listening on localhost only. Enable “Preview on this network (--bind 0.0.0.0)” in Server options, then start the server to get a LAN URL.";
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal" style="width:min(560px,96vw)"><h3>LAN Preview QR</h3>
      <div class="small">${esc(hint)}</div>
      <div style="display:flex;gap:18px;align-items:center;margin:14px 0"><div style="width:220px;height:220px;flex:none;background:#fff;border-radius:8px;padding:6px">${q.svg}</div>
      <div><div><b>${esc(q.qr_target)}</b></div><div class="small">Local: ${esc(q.url)}</div>${q.lan_url ? `<div class="small">LAN: ${esc(q.lan_url)}</div>` : ""}<div class="small">Port ${esc(String(q.port))}</div></div></div>
      <button class="btn" data-close-modal="1">Close</button></div></div>`;
  }
  if (m.kind === "site-menu") {
    const rec = S.sites.find((x) => x.record.id === m.data?.id)?.record;
    if (!rec) return "";
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>${esc(rec.emoji ?? "")} ${esc(rec.name)}</h3>
      <div class="small">${esc(rec.path)}</div><div class="hr"></div>
      <button class="btn" data-site-action="pin">${rec.pinned ? "Unpin" : "Pin to top"}</button>
      <button class="btn" data-site-action="group">Set Group…${rec.group ? ` (${esc(rec.group)})` : ""}</button>
      <button class="btn" data-site-action="emoji">Set Emoji…${rec.emoji ? ` (${esc(rec.emoji)})` : ""}</button>
      <button class="btn" data-site-action="archive">${rec.archived ? "Restore from Archive" : "Archive"}</button>
      <button class="btn danger" data-site-action="remove">Remove from List…</button>
      <div class="hr"></div><button class="btn" data-close-modal="1">Close</button></div></div>`;
  }
  if (m.kind === "crash") {
    return `<div class="modal-backdrop"><div class="modal" style="width:min(760px,96vw)"><h3>Previous session ended unexpectedly</h3>
      <div class="small">The last run crashed. This report stays on this Mac and was not uploaded anywhere.</div>
      <pre class="diff" style="max-height:50vh;overflow:auto">${esc(S.crashReport ?? "")}</pre>
      <button class="btn primary" id="dismiss-crash">Dismiss</button></div></div>`;
  }
  if (m.kind === "update") {
    const u = S.updateInfo;
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal" style="width:min(680px,96vw)"><h3>Software Update</h3>
      <div class="small">Installed ${esc(u.current)} · Latest ${esc(u.latest)}</div>
      <pre class="diff" style="max-height:40vh;overflow:auto">${esc(u.notes || "No release notes.")}</pre>
      ${u.dmg_url ? `<button class="btn primary" id="download-update" data-url="${esc(u.dmg_url)}">Download ${esc(u.latest)} and Open DMG</button>` : `<button class="btn" id="open-release" data-url="${esc(u.url)}">Open Release Page</button>`}
      <button class="btn" data-close-modal="1">Later</button></div></div>`;
  }
  if (m.kind === "publish") {
    const lp = S.lastPublish;
    const t = S.targets.find((x) => x.id === lp?.targetId);
    if (!lp) {
      const active = S.targets.filter((x) => !x.paused);
      const failed = active.filter((x) => (x.last_status ?? "").startsWith("Failed") || (x.last_status ?? "").includes("Blocked"));
      return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Publish</h3>
      ${S.targets.map((x) => `<div class="finding"><div class="body"><b>${esc(x.name || x.id)}</b>${x.paused ? ` <span class="small">(paused)</span>` : ""}${x.last_status ? `<div class="small">${esc(x.last_status)}${x.last_published_at ? " · " + new Date(x.last_published_at).toLocaleString() : ""}</div>` : ""}</div><button class="btn small primary" data-publish-target="${esc(x.id)}">Publish Here</button></div>`).join("") || `<div class="small">No publish targets yet.</div><button class="btn primary" id="add-target">Add Target…</button>`}
      ${active.length > 1 ? `<div class="hr"></div><button class="btn" id="publish-all">Publish to All (${active.length})</button>` : ""}
      ${failed.length ? ` <button class="btn" id="publish-retry" data-failed="${failed.map((x) => x.id).join(",")}">Try Again (${failed.length} failed)</button>` : ""}
      <div class="hr"></div><button class="btn" data-close-modal="1">Close</button></div></div>`;
    }
    if (lp.stage === "all") {
      const results: any[] = lp.results ?? [];
      return `<div class="modal-backdrop" data-close-modal="1"><div class="modal" style="width:min(760px,96vw)"><h3>Publish to All</h3>
        ${results.map((r) => `<div class="finding"><div class="body"><b>${esc(r.target)}</b><div class="small">${r.ok ? "Published" : esc(r.error ?? "failed")}</div></div></div>`).join("") || `<div class="small">No active targets.</div>`}
        <div class="hr"></div><button class="btn" data-close-modal="1">Close</button></div></div>`;
    }
    if (lp.stage === "changes") {
      const changes = lp.changes ?? [];
      return `<div class="modal-backdrop"><div class="modal"><h3>Publish to ${esc(t?.name ?? lp.targetId)}</h3>
        <div class="small">Check passed · ${changes.length} change(s)</div>
        <div style="max-height:40vh;overflow:auto;margin:8px 0">${changes.map((c: any) => `<div class="small">${c.action === "Delete" ? "🗑 remove" : c.action === "Add" ? "＋ add" : "✎ change"} ${esc(c.path)}</div>`).join("") || "<div class='small'>Everything is up to date.</div>"}</div>
        <button class="btn primary" id="confirm-publish" data-target="${esc(lp.targetId)}">Publish ${changes.length} file(s)</button>
        <button class="btn" data-close-modal="1">Cancel</button></div></div>`;
    }
    if (lp.stage === "prepared") {
      const actions: string[] = lp.actions ?? [];
      return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>GitHub Pages setup — ${esc(t?.name ?? lp.targetId)}</h3>
        ${actions.map((a) => `<div class="small">• ${esc(a)}</div>`).join("") || `<div class="small">Nothing to change.</div>`}
        <div class="hr"></div><button class="btn" data-close-modal="1">Close</button></div></div>`;
    }
    if (lp.stage === "uploading") return `<div class="modal-backdrop"><div class="modal"><h3>Publishing…</h3><div class="small">Uploading to ${esc(t?.name ?? lp.targetId)}</div><div class="hr"></div><button class="btn" id="cancel-publish">Cancel Publish</button></div></div>`;
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Publish result</h3>
      <pre class="diff">${esc(JSON.stringify(lp.res ?? {}, null, 2))}</pre><button class="btn" data-close-modal="1">Close</button></div></div>`;
  }
  if (m.kind === "template") {
    const { layout, info } = m.data ?? {};
    const pageUrl = info?.use_home ? (info?.origin ?? "") : `${info?.origin ?? ""}${(info?.page ?? "").replace(/^content\//, "").replace(/\.md$/, "/")}`;
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal" style="width:min(1000px,96vw);height:80vh;display:flex;flex-direction:column">
      <h3>Template Preview — ${esc(layout)}</h3>
      <div class="small">${info?.running ? `Served by ${esc(info.origin)} ${info.use_home ? "(home page for partials/shortcodes/baseof)" : ""}` : "Server is stopped — start it to preview."}</div>
      <iframe style="flex:1;border:1px solid var(--border);margin-top:8px" src="${info?.running ? esc(pageUrl) : "about:blank"}"></iframe>
      <div><button class="btn" data-close-modal="1">Close</button></div></div></div>`;
  }
  if (m.kind === "versions") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Versions</h3>
      ${(m.data ?? []).map((op: any) => `<div class="finding"><div class="body"><b>${esc(op.label)}</b><div class="small">${new Date(op.created_at).toLocaleString()}</div></div>
        <button class="btn small" data-restore-version="${esc(op.id)}">Restore This Version</button></div>`).join("") || `<div class="small">No earlier versions yet.</div>`}
      <button class="btn" data-close-modal="1">Close</button></div></div>`;
  }
  return "";
}

// ---------- events ----------
function bind() {
  const on = (sel: string, ev: string, fn: (e: any) => void) => document.querySelectorAll(sel).forEach((el) => el.addEventListener(ev, fn));
  on("[data-site]", "click", async (e) => { if ((e.target as HTMLElement).dataset.siteToggle) return; await selectSite((e.currentTarget as HTMLElement).dataset.site!); });
  on("[data-site-toggle]", "click", async (e) => {
    e.stopPropagation();
    const id = (e.currentTarget as HTMLElement).dataset.siteToggle!;
    const st = serverState(id);
    const prev = S.siteId; S.siteId = id;
    if (isRunning(st)) { await call("stop_server", { siteId: id }); } else { try { S.server[id] = await call("start_server", { siteId: id }); } catch {} }
    S.siteId = prev; await refreshServer(id); render();
  });
  on("#add-site", "click", () => openModal("add-site"));
  on("#new-site", "click", () => openModal("new-site"));
  on("#open-settings", "click", async () => { await refreshGithub(); openModal("settings"); });
  on("#start-server", "click", startServer);
  on("#stop-server", "click", stopServer);
  on("#restart-server", "click", restartServer);
  on("#open-browser", "click", async (e) => { e.preventDefault(); await call("open_url", { url: urlOf(serverState(S.siteId)) }); });
  on("#toggle-log", "click", async () => { S.showLog = !S.showLog; if (S.showLog) await refreshLogs(); render(); });
  on("[data-tab]", "click", async (e) => { S.tab = (e.currentTarget as HTMLElement).dataset.tab as any; if (S.tab === "media") await loadMedia(); if (S.tab === "site") await loadSectionData(); render(); });
  on("[data-section]", "click", async (e) => { S.section = (e.currentTarget as HTMLElement).dataset.section!; await loadSectionData(); if (S.section === "check") S.check = S.check ?? null; render(); });
  on("[data-filter]", "click", (e) => { S.filter = (e.currentTarget as HTMLElement).dataset.filter!; render(); });
  on("#page-search", "input", (e) => {
    const val = (e.target as HTMLInputElement).value;
    S.search = val;
    render();
    const input = $("#page-search") as HTMLInputElement | null;
    if (input) { input.focus(); input.setSelectionRange(val.length, val.length); }
  });
  on("[data-page]", "click", async (e) => { if ((e.target as HTMLElement).closest("input,button")) return; const p = S.pages.find((x) => x.path === (e.currentTarget as HTMLElement).dataset.page); if (p) await openPage(p); });
  on("#new-page", "click", createPage);
  on("#save-page", "click", savePage);
  on("[data-mode]", "click", (e) => { S.editorMode = (e.currentTarget as HTMLElement).dataset.mode as any; render(); });
  on("#toggle-inspector", "click", () => { S.showInspector = !S.showInspector; render(); });
  on("#open-editor", "click", () => S.selected && call("open_in_default_editor", { siteId: S.siteId, path: S.selected.path }));
  on("#page-editor", "input", (e) => { S.pageText = (e.target as HTMLTextAreaElement).value; S.pageDirty = true; });
  on("#save-fm", "click", async () => {
    const title = ($("#fm-title") as HTMLInputElement).value;
    const date = ($("#fm-date") as HTMLInputElement).value;
    const draft = ($("#fm-draft") as HTMLInputElement).checked;
    const tags = ($("#fm-tags") as HTMLInputElement).value.split(",").map((s) => s.trim()).filter(Boolean);
    const categories = ($("#fm-categories") as HTMLInputElement).value.split(",").map((s) => s.trim()).filter(Boolean);
    const updates: any = { title: { kind: "String", value: title }, draft: { kind: "Bool", value: draft }, tags: { kind: "List", value: tags }, categories: { kind: "List", value: categories } };
    if (date) updates.date = { kind: "Date", value: date };
    const res = await call("save_front_matter", { siteId: S.siteId, path: S.selected!.path, updates });
    if (res.changed) { S.pageText = res.text; toast("Front matter saved"); await loadPages(); render(); }
  });
  on("#show-backlinks", "click", async () => {
    const links = await call("backlinks_cmd", { siteId: S.siteId, path: S.selected!.path });
    ($("#inspector-extra")!).innerHTML = links.length ? links.map((l: any) => `<div>${esc(l.from_path)}:${l.line} — ${esc(l.text)}</div>`).join("") : "No backlinks found.";
  });
  on("#show-outline", "click", async () => {
    const hs = await call("outline_cmd", { siteId: S.siteId, path: S.selected!.path });
    ($("#inspector-extra")!).innerHTML = hs.map((h: any) => `<div style="padding-left:${(h.level - 1) * 10}px">${esc(h.text)} (line ${h.line})</div>`).join("") || "No headings.";
  });
  on("#show-versions", "click", async () => { const v = await call("page_versions", { siteId: S.siteId, path: S.selected!.path }); openModal("versions", v); });
  on("[data-restore-version]", "click", async (e) => { await call("restore_version", { siteId: S.siteId, opId: (e.currentTarget as HTMLElement).dataset.restoreVersion, path: S.selected!.path }); S.modal = null; toast("Version restored"); await openPage(S.selected!); });
  on("#save-server-opts", "click", async () => {
    const opts: any = { ...(S.siteSettings?.server ?? {}) };
    opts.port = Number(($("#srv-port") as HTMLInputElement)?.value ?? opts.port);
    document.querySelectorAll("[data-srv]").forEach((el) => { opts[(el as HTMLElement).dataset.srv!] = (el as HTMLInputElement).checked; });
    await call("set_server_options", { siteId: S.siteId, options: opts });
    S.siteSettings = await call("get_site_settings", { siteId: S.siteId });
    toast("Server options saved");
  });
  on("#clear-hugo-cache", "click", async () => { await call("clear_hugo_cache"); toast("Hugo module cache cleared"); });
  on("#clean-public", "click", async () => { if (!isRunning(serverState(S.siteId))) { await call("clean_public", { siteId: S.siteId }); toast("public/ cleaned"); } else toast("Stop the server before cleaning public/"); });
  on("[data-cfg]", "change", async (e) => {
    const key = (e.currentTarget as HTMLElement).dataset.cfg!;
    const val = (e.currentTarget as HTMLInputElement).value;
    await previewConfig({ [key]: val });
  });
  on("#cfg-raw", "input", (e) => { S.configRawDraft = (e.target as HTMLTextAreaElement).value; S.configPreview = S.configRawDraft; });
  on("#save-config", "click", saveConfig);
  on("#revert-config", "click", async () => { await loadConfig(); render(); });
  on("#reveal-site", "click", () => call("reveal_in_finder", { siteId: S.siteId }));
  on("#copy-site-path", "click", () => { navigator.clipboard?.writeText(curSite()?.path ?? ""); toast("Copied"); });
  on("#add-target", "click", () => openModal("target"));
  on("[data-publish-target]", "click", async (e) => { const id = (e.currentTarget as HTMLElement).dataset.publishTarget!; await planPublish(id); });
  on("[data-prepare-target]", "click", async (e) => { await doPrepareTarget((e.currentTarget as HTMLElement).dataset.prepareTarget!); });
  on("[data-remove-target]", "click", async (e) => { await call("remove_target", { siteId: S.siteId, targetId: (e.currentTarget as HTMLElement).dataset.removeTarget }); S.targets = await call("get_publish_targets", { siteId: S.siteId }); render(); });
  on("#save-build-opts", "click", async () => {
    const b: any = { ...(S.siteSettings?.build ?? {}) };
    document.querySelectorAll("[data-build]").forEach((el) => { b[(el as HTMLElement).dataset.build!] = (el as HTMLInputElement).checked; });
    b.environment = ($("#build-env") as HTMLInputElement).value.trim() || null;
    await call("set_build_options", { siteId: S.siteId, options: b });
    S.siteSettings = await call("get_site_settings", { siteId: S.siteId });
    toast("Build flags saved");
  });
  on("#create-theme", "click", async () => { await call("new_theme_cmd", { siteId: S.siteId, name: ($("#new-theme-name") as HTMLInputElement).value, includePlaceholder: ($("#theme-placeholder") as HTMLInputElement).checked, setActive: ($("#theme-activate") as HTMLInputElement).checked }); await loadThemes(); render(); });
  on("[data-template]", "click", (e) => { S.selectedTemplate = (e.currentTarget as HTMLElement).dataset.template!; showTemplatePreview(); });
  on("#refresh-history", "click", async () => { await loadHistory(); render(); });
  on("[data-undo-file]", "click", async (e) => { const [op, path] = (e.currentTarget as HTMLElement).dataset.undoFile!.split("|"); await call("undo_file", { siteId: S.siteId, opId: op, path }); await loadHistory(); render(); });
  on("[data-restore-op]", "click", async (e) => { if (confirm("Restore all files in this change?")) { await call("restore_operation", { siteId: S.siteId, opId: (e.currentTarget as HTMLElement).dataset.restoreOp }); await loadHistory(); render(); } });
  on("#run-check", "click", () => runCheck(true));
  on("#open-check", "click", async () => { S.tab = "site"; S.section = "check"; S.check = null; render(); await runCheck(true); });
  on("#open-template-preview", "click", async () => { S.tab = "site"; S.section = "theme"; await loadThemes(); render(); });
  on("#open-reference", "click", async () => { S.reference = await call("reference_search", { query: S.referenceQuery }); openModal("reference"); });
  on("#publish-btn", "click", () => { S.lastPublish = null; openModal("publish"); });
  on("[data-close-modal]", "click", (e) => { if (e.target === e.currentTarget || (e.target as HTMLElement).dataset.closeModal) closeModal(); });
  on("#save-settings", "click", async () => {
    const s = S.settings;
    s.show_menu_bar_icon = ($("#set-menu-bar") as HTMLInputElement).checked;
    s.restart_servers_on_open = ($("#set-restart") as HTMLInputElement).checked;
    s.show_changes_before_publishing = ($("#set-changes") as HTMLInputElement).checked;
    s.appearance = ($("#set-appearance") as HTMLSelectElement).value;
    document.querySelectorAll("[data-notif]").forEach((el) => { s.notifications[(el as HTMLElement).dataset.notif!] = (el as HTMLInputElement).checked; });
    const ghid = $("#set-gh-client") as HTMLInputElement | null;
    if (ghid) s.github_client_id = ghid.value.trim() || null;
    await call("update_settings", { settings: s });
    closeModal(); toast("Settings saved");
  });
  on("#settings-retry-hugo", "click", async () => { await refreshHugo(); render(); });
  on("#github-signin", "click", () => { void startGithubSignIn(); });
  on("#github-signout", "click", () => { void signOutGithub(); });
  on("#github-token-signin", "click", () => { void signInWithGithubToken(); });
  on("#github-open", "click", () => { const a = S.githubAuth; if (a) call("open_url", { url: a.verification_uri }).catch(() => null); });
  on("#github-copy", "click", () => { const a = S.githubAuth; if (a) { navigator.clipboard?.writeText(a.user_code); toast("Copied"); } });
  on("#settings-install-hugo", "click", async () => {
    await call("hugo_install");
    // Hugo 0.170+ needs Dart Sass for SCSS sites, so fetch it alongside the binary.
    let sass = "Dart Sass ready";
    try { await call("hugo_ensure_sass"); } catch (e: any) { sass = `Dart Sass not installed: ${e?.message ?? e}`; }
    await refreshHugo();
    toast(`Hugo install finished · ${sass}`);
    render();
  });
  on("#check-update", "click", async () => {
    try {
      const u = await call("check_for_update_cmd");
      if (u.available) { S.updateInfo = u; openModal("update"); }
      else toast(`You are on the latest version (${u.latest})`);
    } catch (e) { /* toast already shown */ }
  });
  on("#download-update", "click", async (e) => { const url = (e.currentTarget as HTMLElement).dataset.url!; await call("download_update_cmd", { url }); toast("Update downloaded and opened"); });
  on("#open-release", "click", (e) => call("open_url", { url: (e.currentTarget as HTMLElement).dataset.url! }));
  on("#install-hugo", "click", async () => { await refreshGithub(); openModal("settings"); });
  on("#do-add-site", "click", async () => { await call("add_site", { path: ($("#add-site-path") as HTMLInputElement).value }); closeModal(); await refreshSites(); const added = S.sites[S.sites.length - 1]; if (added) await selectSite(added.record.id); });
  on("#do-watch-folder", "click", async () => { await call("watch_folder", { path: ($("#watch-folder-path") as HTMLInputElement).value }); closeModal(); await refreshSites(); render(); });
  on("#do-import-git", "click", async () => { await call("import_git_site", { url: ($("#import-url") as HTMLInputElement).value, parent: ($("#import-parent") as HTMLInputElement).value }); closeModal(); await refreshSites(); render(); });
  on("#do-create-site", "click", async () => {
    const starter = ($("#ns-template") as HTMLSelectElement).value === "starter";
    const opt = (id: string) => !!($(id) as HTMLInputElement | null)?.checked;
    const starterOptions = { blog: opt("#ns-opt-blog"), projects: opt("#ns-opt-projects"), about: opt("#ns-opt-about"), theme_toggle: opt("#ns-opt-theme"), tags: opt("#ns-opt-tags") };
    await call("create_site", { parent: ($("#ns-parent") as HTMLInputElement).value, name: ($("#ns-name") as HTMLInputElement).value, starter, configFormat: ($("#ns-format") as HTMLSelectElement).value, gitInit: ($("#ns-git") as HTMLInputElement).checked, starterOptions });
    closeModal(); await refreshSites(); const added = S.sites[S.sites.length - 1]; if (added) await selectSite(added.record.id);
  });
  on("#tgt-kind", "change", (e) => { const v = (e.target as HTMLSelectElement).value; ($("#tgt-host")!).style.display = v === "host" ? "" : "none"; ($("#tgt-gh")!).style.display = v === "github" ? "" : "none"; });
  on("#tgt-proto", "change", (e) => { const p = (e.target as HTMLSelectElement).value; ($("#tgt-port") as HTMLInputElement).value = p === "sftp" ? "22" : "21"; });
  on("#do-add-target", "click", addTargetFromModal);
  on("#do-test-target", "click", async () => { const t = targetFromModal(); if (t) { const pw = ($("#tgt-pass") as HTMLInputElement)?.value || null; try { toast(await call("test_target_connection", { target: t, password: pw })); } catch {} } });
  on("#confirm-publish", "click", (e) => doPublish((e.currentTarget as HTMLElement).dataset.target!));
  on("#dismiss-crash", "click", async () => { S.crashReport = null; await call("clear_crash_report_cmd").catch(() => null); closeModal(); });
  on("#open-notif-settings", "click", () => call("open_notification_settings_cmd").catch(() => null));
  on("#publish-all", "click", () => doPublishAll(new Set(S.targets.filter((x) => !x.paused).map((x) => x.id))));
  on("#cancel-publish", "click", async () => { await call("cancel_publish_cmd"); toast("Cancelling publish…"); });
  on("#publish-retry", "click", (e) => { const ids = new Set((e.currentTarget as HTMLElement).dataset.failed!.split(",")); doPublishAll(ids, true); });
  on("[data-fix]", "click", async (e) => {
    const fixId = (e.currentTarget as HTMLElement).dataset.fix!;
    const file = (e.currentTarget as HTMLElement).dataset.fixFile || null;
    const detail = (e.currentTarget as HTMLElement).dataset.fixDetail || null;
    const ctx = { base_url: S.targets[0]?.kind?.Host?.public_url ?? S.targets[0]?.kind?.GitHubPages?.base_url ?? null, file, line: null, detail };
    S.fixPreview = await call("fix_preview_cmd", { siteId: S.siteId, fixId, ctx });
    S.fixPreview._ctx = ctx;
    openModal("fix");
  });
  on("#apply-fix", "click", async () => { await call("fix_apply_cmd", { siteId: S.siteId, fixId: S.fixPreview.fix_id, ctx: S.fixPreview._ctx }); closeModal(); await runCheck(true); });
  on("#port-keep", "click", async () => {
    const d = S.modal?.data ?? S.portConflict;
    if (!d) return closeModal();
    const opts = { ...(S.siteSettings?.server ?? {}), port: d.actual };
    await call("set_server_options", { siteId: S.siteId, options: opts }).catch(() => null);
    S.siteSettings = await call("get_site_settings", { siteId: S.siteId }).catch(() => S.siteSettings);
    S.portConflict = null;
    closeModal(); toast(`Default port set to ${d.actual}`); render();
  });
  on("#port-stop", "click", async () => {
    await call("stop_server", { siteId: S.siteId }).catch(() => null);
    if (S.siteId) await refreshServer(S.siteId).catch(() => null);
    S.portConflict = null;
    closeModal(); render();
  });
  on("[data-log-filter]", "click", async (e) => { S.logsErrorsOnly = (e.currentTarget as HTMLElement).dataset.logFilter === "errors"; await refreshLogs(); renderLogDrawer(); });
  on("#clear-logs", "click", async () => { await call("clear_logs"); await refreshLogs(); renderLogDrawer(); });
  on("#export-logs", "click", async () => { const text = await call("export_logs", { errorsOnly: S.logsErrorsOnly }); await navigator.clipboard?.writeText(text); toast("Log copied"); });
  on("#refresh-media", "click", async () => { await loadMedia(); render(); });
  on("#new-album", "click", async () => { const name = prompt("Album name"); if (!name) return; const rel = await call("new_album_cmd", { siteId: S.siteId, name }); toast(`Album created: ${rel}`); await loadPages(); await loadMedia(); render(); });
  on("[data-media]", "click", (e) => { if ((e.target as HTMLElement).closest("button")) return; const p = (e.currentTarget as HTMLElement).dataset.media!; S.selectedMedia = S.media.find((m: any) => m.path === p) ?? null; render(); });
  on("[data-rename-media]", "click", (e) => renameMedia((e.currentTarget as HTMLElement).dataset.renameMedia!));
  on("[data-ql-media]", "click", (e) => quickLookMedia((e.currentTarget as HTMLElement).dataset.qlMedia!));
  on("[data-trash-media]", "click", (e) => trashMedia((e.currentTarget as HTMLElement).dataset.trashMedia!));
  on("#page-sort", "change", (e) => { S.sortMode = (e.currentTarget as HTMLSelectElement).value as any; render(); });
  on(".page-check", "change", (e) => {
    const el = e.target as HTMLInputElement;
    const path = el.dataset.check!;
    if (el.checked) S.checked.add(path); else S.checked.delete(path);
    render();
  });
  on("[data-move-page]", "click", async (e) => {
    e.stopPropagation();
    const el = e.currentTarget as HTMLElement;
    const path = el.dataset.path!;
    const dir = el.dataset.movePage === "up" ? -1 : 1;
    const list = filteredPages().map((p) => p.path);
    const idx = list.indexOf(path);
    const target = idx + dir;
    if (target < 0 || target >= list.length) return;
    [list[idx], list[target]] = [list[target], list[idx]];
    const page = S.pages.find((p) => p.path === path);
    const section = page?.section ?? "";
    await call("custom_order_cmd", { siteId: S.siteId, section, ordered: list });
    await loadPages();
    if (S.selected) { const p = S.pages.find((x) => x.path === S.selected!.path); if (p) S.selected = p; }
    render();
  });
  on("#clear-checked", "click", () => { S.checked.clear(); render(); });
  on("#batch-edit", "click", () => openModal("batch"));
  on("#apply-batch-edit", "click", async () => {
    const mode = ($("#be-draft") as HTMLSelectElement).value;
    const draft = mode === "keep" ? null : mode === "draft";
    const split = (v: string) => v.split(",").map((x) => x.trim()).filter(Boolean);
    const add = split(($("#be-add-tags") as HTMLInputElement).value);
    const remove = split(($("#be-remove-tags") as HTMLInputElement).value);
    const paths = Array.from(S.checked);
    await call("batch_edit_cmd", { siteId: S.siteId, paths, draft, addTags: add, removeTags: remove });
    S.checked.clear(); S.modal = null; toast(`Updated ${paths.length} page(s)`); await loadPages(); render();
  });
  on("#rename-page", "click", async () => {
    if (!S.selected) return;
    const newPath = prompt("New path (relative to the site)", S.selected.path);
    if (!newPath || newPath === S.selected.path) return;
    const res = await call("rename_page", { siteId: S.siteId, path: S.selected.path, newPath, addAlias: true });
    const linked = res?.linked_from?.length ?? 0;
    toast(linked ? `Renamed — old URL kept as alias; ${linked} page(s) link here` : "Renamed — old URL kept as alias");
    S.selected = null; await loadPages(); render();
  });
  on("#copy-page", "click", async () => { if (!S.selected) return; const np = await call("copy_page_cmd", { siteId: S.siteId, path: S.selected.path }); toast(`Duplicated to ${np.split("/").pop()}`); await loadPages(); const p = S.pages.find((x) => x.path === np); if (p) await openPage(p); else render(); });
  on("#translate-page", "click", async () => { if (!S.selected) return; const lang = prompt("Target language code (e.g. fr, de, pt-br)", "fr"); if (!lang) return; const np = await call("translate_page_cmd", { siteId: S.siteId, path: S.selected.path, lang }); toast(`Created ${np.split("/").pop()}`); await loadPages(); const p = S.pages.find((x) => x.path === np); if (p) await openPage(p); else render(); });
  on("#save-archetype", "click", async () => { if (!S.selected) return; const name = prompt("Archetype name (letters, digits, dashes)", "post"); if (!name) return; const rel = await call("save_archetype_cmd", { siteId: S.siteId, path: S.selected.path, name }); toast(`Saved ${rel}`); });
  on("#delete-page", "click", async () => { if (!S.selected) return; if (!confirm(`Move ${S.selected.path} to the Trash?`)) return; await call("delete_page", { siteId: S.siteId, path: S.selected.path }); S.selected = null; S.pageText = ""; await loadPages(); render(); });
  on("#toggle-find", "click", () => { S.showFind = !S.showFind; render(); if (S.showFind) ($("#find-input") as HTMLInputElement)?.focus(); });
  on("#find-close", "click", () => { S.showFind = false; render(); });
  on("#find-input", "input", (e) => { S.findQuery = (e.target as HTMLInputElement).value; });
  on("#replace-input", "input", (e) => { S.replaceQuery = (e.target as HTMLInputElement).value; });
  on("#find-next", "click", findNextInPage);
  on("#replace-all", "click", () => replaceAllInPage());
  on("#show-qr", "click", async () => { const info = await call("server_qr_cmd", { siteId: S.siteId }); openModal("qr", info); });
  on("[data-site-menu]", "click", (e) => { e.stopPropagation(); const id = (e.currentTarget as HTMLElement).dataset.siteMenu!; openModal("site-menu", { id }); });
  on("[data-site-action]", "click", async (e) => { await siteMenuAction((e.currentTarget as HTMLElement).dataset.siteAction!); });
  const refInput = $("#ref-search") as HTMLInputElement | null;
  if (refInput) refInput.addEventListener("input", async (ev) => { S.referenceQuery = (ev.target as HTMLInputElement).value; S.reference = await call("reference_search", { query: S.referenceQuery }); render(); });
}

async function siteMenuAction(action: string) {
  const id = S.modal?.data?.id;
  if (!id) return;
  const rec = S.sites.find((x) => x.record.id === id)?.record;
  if (!rec) return;
  if (action === "pin") await call("update_site_record", { id, pinned: !rec.pinned });
  else if (action === "group") { const g = prompt("Group name (leave empty to clear)", rec.group ?? ""); if (g === null) return; await call("update_site_record", { id, group: g }); }
  else if (action === "emoji") { const em = prompt("Emoji (leave empty to clear)", rec.emoji ?? ""); if (em === null) return; await call("update_site_record", { id, emoji: em }); }
  else if (action === "archive") await call("update_site_record", { id, archived: !rec.archived });
  else if (action === "remove") {
    if (!confirm(`Remove ${rec.name} from HugoKit RS? The files on disk are not touched.`)) return;
    await call("remove_site", { id });
    if (S.siteId === id) { S.siteId = null; S.selected = null; S.pages = []; }
  }
  S.modal = null;
  await refreshSites();
  render();
}

function findNextInPage() {
  const ta = $("#page-editor") as HTMLTextAreaElement | null;
  if (!ta || !S.findQuery) return;
  let idx = ta.value.indexOf(S.findQuery, ta.selectionEnd);
  if (idx === -1) idx = ta.value.indexOf(S.findQuery);
  if (idx === -1) { toast("No matches"); return; }
  ta.focus();
  ta.setSelectionRange(idx, idx + S.findQuery.length);
}
function replaceAllInPage() {
  const ta = $("#page-editor") as HTMLTextAreaElement | null;
  if (!ta || !S.findQuery) return;
  const parts = ta.value.split(S.findQuery);
  const count = parts.length - 1;
  if (!count) { toast("No matches"); return; }
  S.pageText = parts.join(S.replaceQuery);
  S.pageDirty = true;
  toast(`Replaced ${count} occurrence(s)`);
  render();
}
function surroundSelection(ta: HTMLTextAreaElement, before: string, after: string, placeholder: string) {
  const start = ta.selectionStart, end = ta.selectionEnd;
  const selected = ta.value.slice(start, end) || placeholder;
  ta.setRangeText(before + selected + after, start, end, "end");
  const selStart = start + before.length;
  ta.setSelectionRange(selStart, selStart + selected.length);
  S.pageText = ta.value; S.pageDirty = true;
}
function insertLink(ta: HTMLTextAreaElement) {
  const start = ta.selectionStart, end = ta.selectionEnd;
  const text = ta.value.slice(start, end) || "link text";
  const snippet = `[${text}](https://)`;
  ta.setRangeText(snippet, start, end, "end");
  const urlStart = start + text.length + 3;
  ta.setSelectionRange(urlStart, urlStart + 8);
  S.pageText = ta.value; S.pageDirty = true;
}
function prefixLines(ta: HTMLTextAreaElement, prefix: string) {
  const start = ta.selectionStart, end = ta.selectionEnd;
  const lineStart = ta.value.lastIndexOf("\n", start - 1) + 1;
  let lineEnd = ta.value.indexOf("\n", end);
  if (lineEnd === -1) lineEnd = ta.value.length;
  const block = ta.value.slice(lineStart, lineEnd);
  const lines = block.split("\n");
  const all = lines.every((l) => l.startsWith(prefix));
  const next = lines.map((l) => (all ? l.slice(prefix.length) : prefix + l)).join("\n");
  ta.setRangeText(next, lineStart, lineEnd, "end");
  S.pageText = ta.value; S.pageDirty = true;
}

function attachEditorKeys() {
  const ta = $("#page-editor") as HTMLTextAreaElement | null;
  if (!ta) return;
  ta.addEventListener("input", () => { S.pageText = ta.value; S.pageDirty = true; refreshCompletion(ta); });
  ta.addEventListener("click", () => refreshCompletion(ta));
  ta.addEventListener("blur", () => { S.completion = null; paintCompletion(); });
  ta.addEventListener("keydown", (e) => {
    // Inline completion popup ([[ shortcodes, {{ template snippets) takes priority.
    if (S.completion && S.completion.items.length) {
      const n = S.completion.items.length;
      if (e.key === "ArrowDown") { e.preventDefault(); S.completionIndex = (S.completionIndex + 1) % n; paintCompletion(); return; }
      if (e.key === "ArrowUp") { e.preventDefault(); S.completionIndex = (S.completionIndex + n - 1) % n; paintCompletion(); return; }
      if (e.key === "Tab" || (e.key === "Enter" && !e.metaKey)) { e.preventDefault(); acceptCompletion(ta, S.completionIndex); return; }
      if (e.key === "Escape") { e.preventDefault(); S.completion = null; paintCompletion(); return; }
    }
    const meta = e.metaKey;
    const k = e.key.toLowerCase();
    if (meta && !e.altKey && !e.shiftKey && k === "b") { e.preventDefault(); surroundSelection(ta, "**", "**", "bold text"); }
    else if (meta && !e.altKey && !e.shiftKey && k === "i") { e.preventDefault(); surroundSelection(ta, "*", "*", "italic text"); }
    else if (meta && !e.altKey && !e.shiftKey && k === "k") { e.preventDefault(); insertLink(ta); }
    else if (meta && e.ctrlKey && k === "h") { e.preventDefault(); prefixLines(ta, "## "); }
    else if (meta && e.shiftKey && k === "l") { e.preventDefault(); prefixLines(ta, "- "); }
    else if (meta && !e.altKey && k === "f") { e.preventDefault(); S.showFind = true; render(); ($("#find-input") as HTMLInputElement)?.focus(); }
    else if (meta && e.altKey && k === "f") { e.preventDefault(); S.showFind = true; render(); ($("#replace-input") as HTMLInputElement)?.focus(); }
  });
}

function paintCompletion() {
  const ta = $("#page-editor") as HTMLTextAreaElement | null;
  const editor = ta?.closest(".editor");
  let el = document.getElementById("completion-popup");
  if (!ta || !editor || !S.completion || !S.completion.items.length) { el?.remove(); return; }
  if (!el) { el = document.createElement("div"); el.id = "completion-popup"; el.className = "completion-popup"; editor.appendChild(el); }
  el.innerHTML = S.completion.items
    .map((it, i) => `<div class="completion-item ${i === S.completionIndex ? "active" : ""}" data-completion-index="${i}"><b>${esc(it.label)}</b><span class="small">${esc(it.hint ?? "")}</span></div>`)
    .join("");
  el.querySelectorAll("[data-completion-index]").forEach((node) => {
    node.addEventListener("mousedown", (ev) => { ev.preventDefault(); acceptCompletion(ta, Number((node as HTMLElement).dataset.completionIndex)); });
  });
}
function refreshCompletion(ta: HTMLTextAreaElement) {
  S.completion = completionsFor(ta.value.slice(0, ta.selectionStart), {
    pages: S.pages.map((p: any) => ({ title: p.title, path: p.path })),
    shortcodes: S.shortcodes,
    shortcodeParams: S.shortcodeParams,
  });
  S.completionIndex = 0;
  paintCompletion();
}
function acceptCompletion(ta: HTMLTextAreaElement, index: number) {
  const ctx = S.completion;
  const item = ctx?.items[index];
  if (!ctx || !item) return;
  const res = applyCompletion(ta.value, ta.selectionStart, ctx, item);
  ta.value = res.text;
  ta.setSelectionRange(res.caret, res.caret);
  S.pageText = ta.value; S.pageDirty = true;
  S.completion = null;
  paintCompletion();
}

/** Caret offset under a physical-pixel drop point, or null when it is not over the editor. */
function editorOffsetAtDropPoint(ta: HTMLTextAreaElement, position: unknown): number | null {
  const pt = dropPointInRect(position, window.devicePixelRatio || 1, ta.getBoundingClientRect());
  if (!pt) return null;
  const doc = document as any;
  let range: { startContainer: unknown; startOffset: number } | null = null;
  if (typeof doc.caretRangeFromPoint === "function") {
    range = doc.caretRangeFromPoint(pt.x, pt.y);
  } else if (typeof doc.caretPositionFromPoint === "function") {
    const cp = doc.caretPositionFromPoint(pt.x, pt.y);
    if (cp) range = { startContainer: cp.offsetNode, startOffset: cp.offset };
  }
  return caretIndexFromRange(range, ta, ta.value.length);
}

async function importDroppedPaths(paths: string[], dropPosition?: unknown) {
  if (!S.siteId || !paths.length || S.modal) return;
  if (S.tab === "media") {
    const imported: any[] = await call("import_media_cmd", { siteId: S.siteId, paths, pagePath: null });
    await loadMedia();
    render();
    toast(`Imported ${imported.length} file(s)`);
    return;
  }
  if (S.tab === "pages" && S.selected) {
    // Capture the caret under the pointer before the import awaits re-render the page.
    const taBefore = $("#page-editor") as HTMLTextAreaElement | null;
    const dropOffset = taBefore && dropPosition !== undefined ? editorOffsetAtDropPoint(taBefore, dropPosition) : null;
    const imported: any[] = await call("import_media_cmd", { siteId: S.siteId, paths, pagePath: S.selected.path });
    const ta = $("#page-editor") as HTMLTextAreaElement | null;
    const insertion = imported.map((m) => m.reference).filter(Boolean).join("\n");
    if (ta && insertion) {
      const at = dropOffset !== null && dropOffset <= ta.value.length ? dropOffset : ta.selectionStart;
      ta.setRangeText(insertion, at, at, "end");
      S.pageText = ta.value; S.pageDirty = true;
    } else if (insertion) {
      S.pageText += (S.pageText.endsWith("\n") ? "" : "\n") + insertion; S.pageDirty = true;
    }
    toast(`Imported ${imported.length} file(s) into the page`);
    render();
    return;
  }
  toast("Open a page or the Media tab before dropping files");
}

async function installFileDrop() {
  try {
    await getCurrentWebview().onDragDropEvent((event: any) => {
      const p: any = event.payload;
      if (p?.type === "over" || p?.type === "enter") document.body.classList.add("drag-over");
      else if (p?.type === "leave") document.body.classList.remove("drag-over");
      else if (p?.type === "drop") {
        document.body.classList.remove("drag-over");
        importDroppedPaths(p.paths ?? [], p.position).catch((e: any) => toast(`Import failed: ${e?.message ?? e}`));
      }
    });
    S.dropReady = true;
  } catch (e: any) {
    call("ui_heartbeat", { info: `drop-listener-failed ${e?.message ?? e}` }).catch(() => null);
  }
}

function openModal(kind: string, data?: any) { S.modal = { kind, data }; render(); }
function closeModal() { S.modal = null; S.fixPreview = null; render(); }

function targetFromModal(): Target | null {
  const kind = ($("#tgt-kind") as HTMLSelectElement).value;
  const name = ($("#tgt-name") as HTMLInputElement).value || "production";
  const id = `t-${Date.now().toString(36)}`;
  if (kind === "host") {
    const protocol = ($("#tgt-proto") as HTMLSelectElement).value;
    return { id, name, paused: false, kind: { kind: "Host", protocol, host: ($("#tgt-host-name") as HTMLInputElement).value, port: Number(($("#tgt-port") as HTMLInputElement).value), user: ($("#tgt-user") as HTMLInputElement).value, remote_path: ($("#tgt-remote") as HTMLInputElement).value, public_url: ($("#tgt-public") as HTMLInputElement).value || null } };
  }
  const repo = ($("#gh-repo") as HTMLInputElement).value;
  return { id, name, paused: false, kind: { kind: "GitHubPages", repo, branch: ($("#gh-branch") as HTMLInputElement).value || "main", strategy: ($("#gh-strategy") as HTMLSelectElement).value, base_url: ($("#gh-baseurl") as HTMLInputElement).value || `https://${repo.split("/")[0]}.github.io/${repo.split("/")[1] === `${repo.split("/")[0]}.github.io` ? "" : repo.split("/")[1] + "/"}` } } as any;
}

async function addTargetFromModal() {
  const t = targetFromModal();
  if (!t) return;
  await call("add_target", { siteId: S.siteId, target: t });
  S.targets = await call("get_publish_targets", { siteId: S.siteId });
  closeModal(); toast("Target added");
}

async function loadSectionData() {
  if (!S.siteId) return;
  if (S.section === "config") await loadConfig();
  if (S.section === "history") await loadHistory();
  if (S.section === "theme") await loadThemes();
  if (S.section === "publishing") S.siteSettings = await call("get_site_settings", { siteId: S.siteId });
}

async function showTemplatePreview() {
  if (!S.siteId || !S.selectedTemplate) return;
  const info = await call("template_preview_info", { siteId: S.siteId, layout: S.selectedTemplate, pagePath: S.selected?.path ?? null });
  openModal("template", { layout: S.selectedTemplate, info });
}

// patch template modal render
const _renderModal = renderModal;
// simple override via wrapper: handle template kind inside renderModal by monkey patch is complex; we instead extend modal rendering inline
// (see template branch added below)

function onKey(e: KeyboardEvent) {
  const meta = e.metaKey;
  if (S.tab === "media" && S.selectedMedia && !S.modal) {
    const tag = (document.activeElement?.tagName ?? "").toLowerCase();
    if (tag !== "input" && tag !== "textarea") {
      if (e.key === "ArrowRight") { e.preventDefault(); moveMediaSelection(1); return; }
      if (e.key === "ArrowLeft") { e.preventDefault(); moveMediaSelection(-1); return; }
      if (e.key === "ArrowDown") { e.preventDefault(); moveMediaSelection(4); return; }
      if (e.key === "ArrowUp") { e.preventDefault(); moveMediaSelection(-4); return; }
      if (e.key === " ") { e.preventDefault(); quickLookMedia(S.selectedMedia.path); return; }
      if (e.key === "Enter") { e.preventDefault(); renameMedia(S.selectedMedia.path); return; }
      if (meta && e.key === "Backspace") { e.preventDefault(); trashMedia(S.selectedMedia.path); return; }
    }
  }
  if (meta && e.key === "1") { e.preventDefault(); S.tab = "pages"; render(); }
  else if (meta && e.key === "2") { e.preventDefault(); S.tab = "media"; loadMedia().then(render); }
  else if (meta && e.key === "3") { e.preventDefault(); S.tab = "site"; render(); }
  else if (meta && e.key === "s") {
    e.preventDefault();
    if (S.modal?.kind === "settings") return;
    if (S.tab === "site" && S.section === "config") saveConfig();
    else if (S.tab === "pages" && S.selected) savePage();
  }
  else if (meta && e.key === "n") { e.preventDefault(); if (S.tab === "pages") createPage(); }
  else if (meta && e.key === "o") { e.preventDefault(); openModal("add-site"); }
  else if (meta && e.shiftKey && e.key.toLowerCase() === "n") { e.preventDefault(); openModal("new-site"); }
  else if (meta && e.key === "r" && !e.shiftKey) { e.preventDefault(); startServer(); }
  else if (meta && e.key === ".") { e.preventDefault(); stopServer(); }
  else if (meta && e.key === "p") { e.preventDefault(); S.lastPublish = null; openModal("publish"); }
  else if (meta && e.altKey && e.key.toLowerCase() === "p") { e.preventDefault(); S.tab = "site"; S.section = "check"; render(); runCheck(true); }
  else if (meta && e.shiftKey && e.key.toLowerCase() === "y") { e.preventDefault(); S.showLog = !S.showLog; if (S.showLog) refreshLogs().then(render); else render(); }
  else if (meta && e.altKey && e.key.toLowerCase() === "i") { e.preventDefault(); S.showInspector = !S.showInspector; render(); }
  else if (meta && e.altKey && e.key === "0") { e.preventDefault(); call("reference_search", { query: S.referenceQuery }).then((r) => { S.reference = r; openModal("reference"); }); }
  else if (meta && e.key === ",") { e.preventDefault(); openModal("settings"); }
  else if (meta && e.altKey && e.key.toLowerCase() === "f" && S.tab === "pages" && S.selected) { e.preventDefault(); S.showFind = true; render(); ($("#replace-input") as HTMLInputElement)?.focus(); }
  else if (meta && e.key.toLowerCase() === "f" && S.tab === "pages") {
    e.preventDefault();
    if (S.selected) { S.showFind = true; render(); ($("#find-input") as HTMLInputElement)?.focus(); }
    else ($("#page-search") as HTMLInputElement)?.focus();
  }
  else if (e.key === "Escape" && S.modal) closeModal();
}

boot().catch((e) => { const app = $("#app"); if (app) app.innerHTML = `<div class="empty">Failed to start: ${esc(e)}</div>`; call("ui_heartbeat", { info: `boot-failed ${e}` }).catch(() => null); });

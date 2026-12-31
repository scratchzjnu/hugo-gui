import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { completionsFor, applyCompletion, type CompletionContext } from "./complete";
import { dropPointInRect, caretIndexFromRange } from "./drop";
import { checkChip, railToggle, publishMenu, filterSites } from "./shell";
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
  section: "config" as string,
  railCollapsed: false,
  addMenu: false,
  pubMenu: false,
  siteSearch: "",
  pages: [] as Page[],
  filter: "all",
  sectionFilter: "",
  listMenu: null as null | "section" | "status" | "sort",
  inspectorExtra: null as null | "backlinks" | "outline",
  inspectorExtraHtml: "",
  backlinkCount: 0,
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
  settingsCat: "general" as string,
  addSiteTab: "existing" as "existing" | "new" | "git",
  hugo: null as any,
  github: null as any,
  githubAuth: null as any,
  referenceQuery: "",
  reference: [] as any[],
  modal: null as null | { kind: string; data?: any },
  toast: "",
  fixPreview: null as any,
  lastPublish: null as any,
  git: null as any,
  sourceStatus: null as any,
  sourceDraft: null as any,
  sourceDiag: null as any,
  configEdits: {} as Record<string, string>,
  configView: "structured" as "structured" | "raw",
  buildOpen: false,
  targetMenuId: null as string | null,
  targetCredStatus: null as any,
  newThemeOpen: false,
  previewWithPage: "",
  templatePreview: null as any,
  historyMenu: false,
  historyOpen: null as string | null,
  addSiteDiag: null as any,
  publishView: null as any,
  addSiteTimer: null as any,
  editingTargetId: null as string | null,
  crashReport: null as string | null,
  updateInfo: null as any,
  selectedMedia: null as any,
  mediaSearch: "",
  mediaKind: "all" as "all" | "image" | "video" | "doc",
  mediaAlbum: "",
  albumMenu: false,
  mediaUsage: [] as any[],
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
  await refreshGit();
  S.settings = await call("get_settings");
  S.railCollapsed = !!(S.settings as any)?.rail_collapsed;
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
  if (opened?.qa_tour) void startQaTour(String(opened.qa_tour));
}

async function refreshHugo() { S.hugo = await call("hugo_detect"); }
async function refreshGit() { S.git = await call("git_detect").catch(() => null); }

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
  if (auth) {
    return `<div class="small">Open <b>${esc(auth.verification_uri)}</b> · code <b style="font-size:15px;letter-spacing:1px">${esc(auth.user_code)}</b></div>
      <button class="btn" id="github-open">Open GitHub</button> <button class="btn" id="github-copy">Copy Code</button> <button class="btn" id="github-signout">Cancel</button>`;
  }
  if (g?.signed_in) {
    return `<div class="small">Signed in as <b>${esc(g.login ?? "")}</b>${g.name ? ` (${esc(g.name)})` : ""}${g.account_error ? ` · ${esc(g.account_error)}` : ""}</div>
      <button class="btn" id="github-signout">Sign Out</button>`;
  }
  const ssh = g?.ssh
    ? `<div class="small muted">SSH · ${esc(String(g.ssh.key_path ?? "").replace(/^\/Users\/[^/]+/, "~"))} · ${esc(g.ssh.login ?? "")}</div>`
    : "";
  return `${ssh}
    <div class="form-row"><label>Client ID</label><input id="set-gh-client" value="${esc(s.github_client_id ?? "")}" placeholder="Ov23li…" /></div>
    <div class="small muted">Token scopes: repo, workflow</div>
    <button class="btn primary" id="github-signin">Sign in to GitHub…</button>
    <details id="gh-pat"><summary class="small muted">Use a token</summary>
      <div class="form-row"><label>Token</label><input id="set-gh-token" type="password" placeholder="ghp_… / github_pat_…" autocomplete="off" /></div>
      <button class="btn" id="github-token-signin">Sign in with Token</button>
    </details>`;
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
  S.selected = null; S.pageText = ""; S.pageDirty = false; S.tab = "pages"; S.section = "config";
  S.siteSettings = await call("get_site_settings", { siteId: id });
  S.targets = await call("get_publish_targets", { siteId: id });
  S.sourceStatus = await call("source_push_status", { siteId: id }).catch(() => null);
  S.git = S.sourceStatus?.git ?? S.git;
  S.sourceDraft = null; S.sourceDiag = null;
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
    } else {
      S.portConflict = null;
    }
  } catch {}
  render();
}
async function stopServer() { if (!S.siteId) return; await call("stop_server", { siteId: S.siteId }); S.portConflict = null; await refreshServer(S.siteId); render(); }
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
  S.inspectorExtra = null; S.inspectorExtraHtml = "";
  const links = await call("backlinks_cmd", { siteId: S.siteId, path: p.path }).catch(() => []);
  S.backlinkCount = Array.isArray(links) ? links.length : 0;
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
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
function fmtDay(raw: string | null | undefined): string {
  if (!raw) return "";
  const t = Date.parse(raw);
  if (isNaN(t)) return String(raw).slice(5, 10);
  const d = new Date(t);
  const year = d.getFullYear() !== new Date().getFullYear() ? `${d.getFullYear()} ` : "";
  return `${year}${MONTHS[d.getMonth()]} ${String(d.getDate()).padStart(2, "0")}`;
}
const fmtCount = (n: number) => Number(n || 0).toLocaleString("en-US");
const STATUS_FILTERS: [string, string][] = [["all", "All statuses"], ["published", "Published"], ["drafts", "Drafts"], ["scheduled", "Scheduled"], ["expired", "Expired"], ["changed", "Changed"]];
const statusLabel = (key: string) => STATUS_FILTERS.find(([k]) => k === key)?.[1] ?? "All statuses";
const sortLabel = (mode: string) => (mode === "title" ? "Title" : mode === "custom" ? "Custom order" : "Date ↓");
function filteredPages(): Page[] {
  let list = S.pages;
  if (S.filter === "drafts") list = list.filter((p) => p.draft);
  else if (S.filter === "published") list = list.filter((p) => isPublished(p));
  else if (S.filter === "scheduled") list = list.filter((p) => isFuture(p));
  else if (S.filter === "expired") list = list.filter((p) => isExpired(p));
  else if (S.filter === "changed") list = list.filter((p) => Date.now() - p.modified < 24 * 3600 * 1000);
  if (S.sectionFilter) list = list.filter((p) => (p.section || "") === S.sectionFilter);
  if (S.search.trim()) {
    const q = S.search.toLowerCase();
    list = list.filter((p) => p.title.toLowerCase().includes(q) || p.path.toLowerCase().includes(q) || p.section.toLowerCase().includes(q));
  }
  const sorted = [...list];
  if (S.sortMode === "title") sorted.sort((a, b) => a.title.localeCompare(b.title));
  else if (S.sortMode === "custom") sorted.sort((a, b) => (a.weight ?? 999999) - (b.weight ?? 999999) || a.title.localeCompare(b.title));
  else sorted.sort((a, b) => (pageWhen(b) ?? -Infinity) - (pageWhen(a) ?? -Infinity) || b.modified - a.modified);
  return sorted;
}
// Pages of one section in custom-order mode: only the section being reordered is written (custom_order_cmd takes a section).
function sectionPaths(section: string): string[] { return filteredPages().filter((p) => (p.section || "") === section).map((p) => p.path); }

// ---------- media ----------
async function loadMedia() {
  if (!S.siteId) return;
  await call("allow_media_scope", { siteId: S.siteId }).catch(() => null);
  S.media = await call("list_media", { siteId: S.siteId });
}
async function quickLookMedia(path: string) {
  try { await call("quick_look_media", { siteId: S.siteId, path }); }
  catch (e) { toast(String(e)); openMediaLightbox(path); }
}
function mediaUrl(m: any): string {
  if (!m?.path || !m.is_image) return "";
  try { return convertFileSrc(`${curSite()?.path ?? ""}/${m.path}`); } catch { return ""; }
}
function mediaThumbHtml(m: any): string {
  const url = mediaUrl(m);
  return url
    ? `<span class="ext">${esc(extOf(m.name))}</span><img src="${esc(url)}" alt="${esc(m.name)}" loading="lazy" onerror="this.style.display='none'" />`
    : `<span class="ext">${esc(extOf(m.name))}</span>`;
}
function openMediaLightbox(path: string) {
  const m = S.media.find((x: any) => x.path === path);
  if (!m || !m.is_image) return;
  openModal("lightbox", { name: m.name, url: mediaUrl(m) });
}
function reconcileMediaSelection() {
  if (S.selectedMedia && !filteredMedia().some((m: any) => m.path === S.selectedMedia.path)) {
    S.selectedMedia = null;
    S.mediaUsage = [];
  }
}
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
  const list = filteredMedia();
  if (!list.length) return;
  const idx = list.findIndex((m: any) => m.path === S.selectedMedia?.path);
  const next = idx < 0 ? 0 : Math.min(list.length - 1, Math.max(0, idx + delta));
  void selectMedia(list[next].path);
}

// ---------- config ----------
async function loadConfig() {
  if (!S.siteId) return;
  S.config = await call("get_config", { siteId: S.siteId });
  S.configRawDraft = S.config.doc.raw;
  S.configDiff = ""; S.configPreview = ""; S.configEdits = {};
}
async function previewConfig(updates: Record<string, string>) {
  if (!S.siteId) return;
  const res = await call("preview_config", { siteId: S.siteId, updates });
  S.configPreview = res.raw; S.configDiff = res.diff;
  render();
}
async function saveConfig(skipSheet = false) {
  if (!S.siteId || !S.config) return;
  const raw = S.configView === "raw" ? S.configRawDraft : (S.configPreview || S.configRawDraft);
  // Structured edits are reviewed as a diff sheet before anything is written.
  if (!skipSheet && S.configView === "structured" && configDirtyCount() > 0) { S.modal = { kind: "config-diff" }; render(); return; }
  await call("save_config_cmd", { siteId: S.siteId, expectedRaw: S.config.doc.raw, newRaw: raw });
  toast("Config saved"); S.modal = null; await loadConfig(); render();
}

// ---------- check / history / publishing / themes ----------
async function runCheck(force = true) {
  if (!S.siteId) return;
  S.check = await call("run_check_cmd", { siteId: S.siteId, force });
  render();
}
async function loadHistory() { if (S.siteId) S.history = await call("list_history", { siteId: S.siteId }); }
async function loadThemes() { if (S.siteId) { S.themes = await call("list_themes_cmd", { siteId: S.siteId }); S.templateTree = await call("template_tree_cmd", { siteId: S.siteId }); } }

function publishTargetIds(from?: Set<string>): string[] {
  const list = from ? S.targets.filter((t) => from.has(t.id)) : S.targets.filter((t) => !t.paused);
  return list.map((t) => t.id);
}

// Unified publish flow (ADR-0005): Check → Changes (source + per-destination) → one confirm →
// local commit → optional source push → destinations. Publish Here, Publish to All and Try
// Again all go through here; the "Show changes" setting decides whether the plan is shown.
async function startPublish(ids: string[]) {
  if (!S.siteId || !ids.length) return;
  S.publishView = { stage: "planning", ids };
  S.modal = { kind: "publish" };
  render();
  let plan: any;
  try { plan = await call("plan_publish_cmd", { siteId: S.siteId, targetIds: ids }); }
  catch (e: any) { S.publishView = { stage: "done", ids, run: { ok: false, error: typeof e === "string" ? e : e?.message ?? String(e), targets: [] } }; render(); return; }
  S.check = await call("run_check_cmd", { siteId: S.siteId, force: false }).catch(() => S.check);
  if (!plan.check?.ok || plan.show_changes) { S.publishView = { stage: "plan", ids, plan }; render(); return; }
  await executePublish(ids);
}

async function executePublish(ids: string[]) {
  if (!S.siteId) return;
  const prevPlan = (S.publishView as any)?.plan;
  S.publishView = { stage: "running", ids, plan: prevPlan };
  render();
  let run: any;
  try { run = await call("run_publish_cmd", { siteId: S.siteId, targetIds: ids }); }
  catch (e: any) { run = { ok: false, error: typeof e === "string" ? e : e?.message ?? String(e), targets: [] }; }
  S.publishView = { stage: "done", ids, run, plan: prevPlan };
  S.targets = await call("get_publish_targets", { siteId: S.siteId });
  S.sourceStatus = await call("source_push_status", { siteId: S.siteId }).catch(() => S.sourceStatus);
  render();
}

async function doPrepareTarget(targetId: string) {
  if (!S.siteId) return;
  try {
    const actions: string[] = await call("github_prepare_target", { siteId: S.siteId, targetId });
    S.publishView = { stage: "done", ids: [], run: { ok: true, targets: [{ id: targetId, name: "GitHub Pages setup", kind: "setup", ok: true, steps: actions, message: actions.length ? "Pages target is set up" : "Nothing to change", live_ok: null }] } };
  } catch (e: any) {
    S.publishView = { stage: "done", ids: [], run: { ok: false, targets: [{ id: targetId, name: "GitHub Pages setup", kind: "setup", ok: false, steps: [], error: typeof e === "string" ? e : e?.message ?? String(e) }] } };
  }
  S.targets = await call("get_publish_targets", { siteId: S.siteId });
  S.modal = { kind: "publish" };
  render();
}

// ----- source management form (Publishing › Source management) -----
function sourceFormValues() {
  const d: any = S.sourceDraft ?? {};
  const stored: any = S.sourceStatus?.settings ?? {};
  return {
    enabled: !!($("#sp-enabled") as HTMLInputElement | null)?.checked,
    repo: ($("#sp-repo") as HTMLInputElement | null)?.value ?? "",
    branch: ($("#sp-branch") as HTMLInputElement | null)?.value ?? "",
    ssh_key_path: (($("#sp-key") as HTMLInputElement | null)?.value ?? d.ssh_key_path ?? stored.ssh_key_path ?? "").trim() || null,
    token: ($("#sp-token") as HTMLInputElement | null)?.value ?? d.token ?? "",
    passphrase: ($("#sp-passphrase") as HTMLInputElement | null)?.value ?? d.passphrase ?? "",
    use_keychain: !!($("#sp-keychain") as HTMLInputElement | null)?.checked || !!d.use_keychain,
  };
}
function openSourceCreds() {
  const stored: any = S.sourceStatus?.settings ?? {};
  const d: any = S.sourceDraft ?? {};
  S.sourceDraft = {
    enabled: !!($("#sp-enabled") as HTMLInputElement | null)?.checked,
    repo: ($("#sp-repo") as HTMLInputElement | null)?.value ?? d.repo ?? stored.repo ?? "",
    branch: ($("#sp-branch") as HTMLInputElement | null)?.value ?? d.branch ?? stored.branch ?? "",
    ssh_key_path: d.ssh_key_path ?? stored.ssh_key_path ?? "",
    token: d.token ?? "", passphrase: d.passphrase ?? "", use_keychain: !!d.use_keychain,
  };
  S.modal = { kind: "source-creds" };
  render();
}
async function turnOnSourcePush() {
  if (!S.siteId) return;
  const cur: any = S.sourceStatus?.settings ?? { enabled: false, repo: "", branch: "", ssh_key_path: null };
  S.sourceStatus = await call("save_source_push", { siteId: S.siteId, settings: { ...cur, enabled: true }, token: null, passphrase: null, useKeychain: false });
  S.sourceDraft = null;
  render();
}

async function saveSourcePush() {
  if (!S.siteId) return;
  const v = sourceFormValues();
  try {
    S.sourceStatus = await call("save_source_push", {
      siteId: S.siteId,
      settings: { enabled: v.enabled, repo: v.repo.trim(), branch: v.branch.trim(), ssh_key_path: v.ssh_key_path },
      token: v.token.trim() || null,
      passphrase: v.passphrase || null,
      useKeychain: v.use_keychain,
    });
  } catch { return; }
  S.sourceDraft = null;
  S.siteSettings = await call("get_site_settings", { siteId: S.siteId });
  toast("Source settings saved");
  render();
}

async function diagnoseSourcePush() {
  if (!S.siteId) return;
  const v = sourceFormValues();
  S.sourceDraft = v;
  try {
    S.sourceDiag = await call("diagnose_source_push", {
      siteId: S.siteId, repo: v.repo, branch: v.branch, sshKeyPath: v.ssh_key_path,
      token: v.token.trim() || null, passphrase: v.passphrase || null,
    });
  } catch { /* toast from call() */ }
  render();
}

// ----- add-site directory diagnosis -----
function siteDiagHtml(d: any): string {
  if (!d) return "";
  const findings = d.findings ?? [];
  const s = d.summary ?? {};
  const ready: string[] = [];
  if (s.config) ready.push(`<div class="diag-row">✓ <span>Hugo config</span><b>${esc(s.config)}</b></div>`);
  if (s.base_url) ready.push(`<div class="diag-row">✓ <span>baseURL</span><b>${esc(s.base_url)}</b></div>`);
  if (s.theme) ready.push(`<div class="diag-row">✓ <span>Theme</span><b>${esc(s.theme)}</b></div>`);
  if (s.hugo) ready.push(`<div class="diag-row">✓ <span>Hugo</span><b>${esc(s.hugo)}</b></div>`);
  if (s.git) ready.push(`<div class="diag-row">✓ <span>Git</span><b>${esc(s.git)}</b></div>`);
  const problem = findings.filter((f: any) => f.level === "error" || f.level === "warning");
  if (!problem.length) return `<div class="overline">CONFIGURATION CHECK</div>${ready.join("")}`;
  const shown = problem.slice(0, 4);
  const more = problem.length - shown.length;
  return `<div class="overline">CONFIGURATION CHECK</div>${shown.map((f: any) => `<div class="diag-item">
      <div class="diag-title ${f.level === "error" ? "err" : "warn"}">${f.level === "error" ? "✕" : "!"} ${esc(f.message)}</div>
      ${f.suggestion ? `<div class="small muted">${esc(f.suggestion)}</div>` : ""}
      ${f.suggested_config ? `<div class="diag-code"><pre class="mono">${esc(f.suggested_config)}</pre><button class="btn ghost small" data-copy-text="${esc(f.suggested_config)}">Copy</button></div>` : ""}
    </div>`).join("")}${more > 0 ? `<div class="small muted">+${more} more</div>` : ""}`;
}

async function diagnoseAddSiteDir(path: string) {
  const p = path.trim();
  if (!p) { S.addSiteDiag = null; const box = $("#add-site-diag"); if (box) box.innerHTML = ""; return; }
  try {
    const d = await call("diagnose_site_dir", { path: p });
    S.addSiteDiag = d;
    const box = $("#add-site-diag");
    if (box) box.innerHTML = siteDiagHtml(d);
  } catch { /* toast already shown */ }
}

// ---------- render ----------
function render() {
  const app = $("#app")!;
  app.innerHTML = `
    <div class="app ${S.railCollapsed ? "rail-collapsed" : ""}">
      ${renderSidebar()}
      <div class="main">
        ${renderToolbar()}
        ${renderPortBanner()}
        <div class="workspace">
          ${renderListColumn()}
          ${renderMainColumn()}
        </div>
        ${S.showLog ? renderLogDrawerHtml() : ""}
        ${renderStatusBar()}
      </div>
    </div>
    ${S.modal ? renderModal() : ""}
    <div id="toast" class="toast" style="${S.toast ? "" : "display:none"}">${esc(S.toast)}</div>
  `;
  bind();
  if (S.tab === "pages" && S.selected) attachEditorKeys();
}

const WS_TABS: [string, string][] = [["Content", "pages"], ["Media", "media"], ["Site", "site"]];

function renderStatusBar(): string {
  const rec = curSite();
  const r = S.check;
  const errors = r ? (r.findings ?? []).filter((f: any) => String(f.severity).toLowerCase() === "error").length : 0;
  const branch = S.sourceStatus?.resolved_branch || S.sourceStatus?.settings?.branch || "";
  const sp = S.sourceStatus?.settings;
  const repoLine = rec ? (branch || sp?.repo || "main") : "";
  return `<div class="statusbar">
    ${rec ? `<button class="status-item" id="status-source" title="${esc(S.sourceStatus?.resolved_repo ?? "Source settings")}">⎇ ${esc(repoLine)}</button>` : `<span></span>`}
    <span class="spacer"></span>
    ${errors ? `<button class="status-item err" id="status-issues">✕ ${errors} errors</button>` : ""}
    <button class="status-item ${S.showLog ? "on" : ""}" id="toggle-log">Log</button>
  </div>`;
}

function renderSidebar(): string {
  if (S.railCollapsed) return "";
  const kept = new Set(filterSites(S.sites.filter((x) => !x.record.archived).map((x) => x.record), S.siteSearch));
  const sites = S.sites.filter((x) => kept.has(x.record));
  const railBtn = railToggle(false);
  const groups: Record<string, SiteEntry[]> = {};
  for (const s of sites) { const g = s.record.pinned ? "Pinned" : (s.record.group || "Sites"); (groups[g] ||= []).push(s); }
  let html = `<div class="rail">
    <div class="rail-head" data-tauri-drag-region="deep"><span class="dot-logo"></span><span class="brand-name">HugoKit</span>
      <button class="rail-toggle" id="rail-toggle" title="${esc(railBtn.title)}">${railBtn.glyph}</button></div>
    <input class="search" id="site-search" placeholder="⌕  Search sites" value="${esc(S.siteSearch)}" />
    <div class="site-list">`;
  for (const g of Object.keys(groups)) {
    html += `<div class="rail-group">${esc(g)}</div>`;
    for (const s of groups[g]) {
      const st = serverState(s.record.id);
      html += `<div class="site-row ${s.record.id === S.siteId ? "active" : ""}" data-site="${s.record.id}">
        <span class="site-dot ${isRunning(st) ? "running" : ""}" title="${isRunning(st) ? "Running" : "Stopped"}"></span>
        <span class="name">${esc(s.record.emoji ?? "")} ${esc(s.record.name)}</span>
        <button class="site-menu-btn" data-site-menu="${s.record.id}" title="Site actions">⋯</button>
      </div>`;
    }
  }
  const addMenu = S.addMenu ? `<div class="menu rail-menu">
      <button data-add-kind="existing">Existing folder…</button>
      <button data-add-kind="new">New site…</button>
      <button data-add-kind="git">From Git…</button>
      <button data-add-kind="watch">Watch folder…</button>
    </div>` : "";
  html += `</div>
    <div class="rail-foot">
      <div class="add-wrap"><button class="add-site-btn" id="add-site-menu">＋  Add site ▾</button>${addMenu}</div>
      <div class="rail-links"><button class="rail-link" id="open-settings">⚙  Settings</button><button class="rail-link" id="open-reference">?  Reference</button></div>
    </div></div>`;
  return html;
}

function renderToolbar(): string {
  const rec = curSite();
  // titleBarStyle Overlay: the webview fills the window, so the drag region is declared in HTML (#1).
  const rt = railToggle(S.railCollapsed);
  const expand = S.railCollapsed ? `<button class="rail-toggle" id="rail-toggle" title="${esc(rt.title)}">${rt.glyph}</button>` : "";
  const wsTabs = `<div class="ws-tabs">${WS_TABS.map(([label, key]) => `<button class="ws-tab ${S.tab === key ? "active" : ""}" data-tab="${key}">${label}</button>`).join("")}</div>`;
  if (!rec) return `<div class="topbar" data-tauri-drag-region="deep">${expand}${wsTabs}<span class="spacer"></span><span class="small">No site selected</span></div>`;
  const st = serverState(rec.id);
  const running = isRunning(st);
  const svc = running
    ? `<span class="svc"><a href="#" class="svc-addr" id="open-browser" title="Open in Browser">● ${esc(urlOf(st))} ↗</a><button class="icon-btn" id="restart-server" title="Restart">↻</button><button class="icon-btn" id="stop-server" title="Stop">■</button></span>`
    : `<button class="btn" id="start-server">▶ Start</button>`;
  const r = S.check;
  const c = checkChip(r ? (r.findings ?? []) : null);
  const chip = `<button class="status-chip ${c.tone === "neutral" ? "" : c.tone}" id="open-check">${esc(c.label)}</button>`;
  const { active, allLabel } = publishMenu(S.targets);
  const pubMenu = S.pubMenu ? `<div class="menu pub-menu">
      <button data-pub-all ${active.length ? "" : "disabled"}>${esc(allLabel)}</button>
      ${active.length ? `<div class="menu-sep"></div>` + active.map((t) => `<button data-pub-target="${esc(t.id)}">${esc(t.name || t.id)}<span class="menu-sub">${esc(targetKindSummary(t))}</span></button>`).join("") : ""}
      <div class="menu-sep"></div>
      <button id="pub-manage">Manage destinations…</button>
    </div>` : "";
  return `<div class="topbar" data-tauri-drag-region="deep">
    ${expand}${wsTabs}
    <span class="spacer"></span>
    <div class="topbar-right">
      ${S.hugo && !S.hugo.found ? `<button id="install-hugo" class="btn primary">Install Hugo…</button>` : ""}
      ${svc}${chip}
      <span class="pub-wrap"><button id="publish-btn" class="btn primary">Publish ▾</button>${pubMenu}</span>
    </div>
  </div>`;
}

function renderPortBanner(): string {
  const d = S.portConflict;
  if (!d) return "";
  return `<div class="port-banner"><span>Port ${esc(String(d.want))} in use · running on ${esc(String(d.actual))}</span>
    <span class="spacer"></span>
    <button class="btn soft small" id="port-keep-banner">Use ${esc(String(d.actual))} as default</button>
    <button class="btn ghost small" id="port-stop-banner">Stop server</button>
    <button class="icon-btn" id="port-dismiss" title="Dismiss">×</button></div>`;
}

function renderListColumn(): string {
  if (!curSite()) return `<div class="col-list"></div>`;
  if (S.tab === "site") {
    const groups: [string, [string, string][]][] = [
      ["Site", [["config", "Config"], ["theme", "Appearance"], ["server", "Server"]]],
      ["Publish", [["check", "Check"], ["publishing", "Publishing"]]],
      ["Data", [["history", "History"]]],
    ];
    return `<div class="subnav">${groups.map(([title, items]) => `<div class="nav-group">${esc(title)}</div>` + items.map(([key, label]) => `<button class="nav-row ${S.section === key ? "active" : ""}" data-section="${key}">${label}</button>`).join("")).join("")}</div>`;
  }
  if (S.tab === "media") return renderMediaPane();
  let html = `<div class="col-list">`;
  if (S.tab === "pages") {
    const sections = Array.from(new Set(S.pages.map((p) => p.section || ""))).sort();
    const secLabel = S.sectionFilter ? (S.sectionFilter || "(root)") : "All sections";
    const sectionMenu = S.listMenu === "section" ? `<div class="menu list-menu">
        <button data-section-filter="" class="${S.sectionFilter === "" ? "on" : ""}">All sections</button>
        <div class="menu-sep"></div>
        ${sections.map((sec) => `<button data-section-filter="${esc(sec)}" class="${S.sectionFilter === sec ? "on" : ""}">${esc(sec || "(root)")}</button>`).join("")}
      </div>` : "";
    const statusMenu = S.listMenu === "status" ? `<div class="menu list-menu">
        ${STATUS_FILTERS.map(([k, label]) => `<button data-status="${k}" class="${S.filter === k ? "on" : ""}">${label}</button>`).join("")}
      </div>` : "";
    const sortMenu = S.listMenu === "sort" ? `<div class="menu list-menu right">
        <button data-sort="date" class="${S.sortMode === "date" ? "on" : ""}">Date ↓</button>
        <button data-sort="title" class="${S.sortMode === "title" ? "on" : ""}">Title</button>
        <button data-sort="custom" class="${S.sortMode === "custom" ? "on" : ""}">Custom order</button>
      </div>` : "";
    html += `<div class="list-header">
      <div class="search-row">
        <input class="search" id="page-search" placeholder="⌕ Search pages" value="${esc(S.search)}" />
        <button class="btn soft" id="new-page">＋ New</button>
      </div>
      <div class="filter-row">
        <span class="menu-wrap"><button class="pill-btn ${S.sectionFilter ? "on" : ""}" id="section-menu">${esc(secLabel)} ▾</button>${sectionMenu}</span>
        <span class="menu-wrap"><button class="pill-btn ${S.filter !== "all" ? "on" : ""}" id="status-menu">${esc(statusLabel(S.filter))} ▾</button>${statusMenu}</span>
        <span class="spacer"></span>
        <span class="menu-wrap"><button class="sort-btn" id="sort-menu" title="Sort pages">${esc(sortLabel(S.sortMode))}</button>${sortMenu}</span>
      </div>
      ${S.checked.size ? `<div class="batch-bar"><button class="btn soft small" id="batch-edit">Batch edit (${S.checked.size})</button><button class="btn ghost small" id="clear-checked">Clear</button></div>` : ""}
    </div><div class="page-list">`;
    const list = filteredPages();
    const groups: [string, Page[]][] = [];
    for (const p of list) { const key = p.section || ""; const g = groups.find(([k]) => k === key); if (g) g[1].push(p); else groups.push([key, [p]]); }
    for (const [sec, pages] of groups) {
      html += `<div class="page-group">${esc((sec || "(root)").toUpperCase())} · ${pages.length}</div>`;
      for (const p of pages) {
        const checked = S.checked.has(p.path);
        const pills = `${p.draft ? `<span class="pill amber">Draft</span>` : ""}${!p.draft && isFuture(p) ? `<span class="pill info">Scheduled</span>` : ""}${p.is_leaf_bundle ? `<span class="pill neutral">${p.bundle_resources.length}</span>` : ""}`;
        const move = S.sortMode === "custom" ? `<button class="move-btn" data-move-page="up" data-path="${esc(p.path)}" title="Move up">↑</button><button class="move-btn" data-move-page="down" data-path="${esc(p.path)}" title="Move down">↓</button>` : "";
        html += `<div class="page-row ${S.selected?.path === p.path ? "active" : ""}" data-page="${esc(p.path)}">
          <input type="checkbox" class="page-check" data-check="${esc(p.path)}" ${checked ? "checked" : ""} aria-label="Select page" />
          <div class="page-body">
            <div class="title">${esc(p.title)} ${pills}</div>
            <div class="meta">${esc(fmtDay(p.date) || "—")} · ${fmtCount(p.word_count)} words${move}</div>
          </div>
        </div>`;
      }
    }
    html += `</div>`;
  }
  html += `</div>`;
  return html;
}

const VIDEO_EXT = ["mp4", "mov", "webm", "m4v", "mkv", "avi", "ogv"];
function fmtSize(bytes: number): string {
  const n = Number(bytes) || 0;
  if (n >= 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1).replace(/\.0$/, "")} MB`;
  return `${Math.max(1, Math.round(n / 1024))} KB`;
}
const extOf = (name: string) => (String(name).split(".").pop() ?? "").toUpperCase();
function filteredMedia(): any[] {
  const q = S.mediaSearch.trim().toLowerCase();
  return S.media.filter((m: any) => {
    if (S.mediaAlbum && m.album !== S.mediaAlbum) return false;
    if (S.mediaKind !== "all") {
      const ext = String(m.name).split(".").pop()?.toLowerCase() ?? "";
      if (S.mediaKind === "image" && !m.is_image) return false;
      if (S.mediaKind === "video" && !VIDEO_EXT.includes(ext)) return false;
      if (S.mediaKind === "doc" && (m.is_image || VIDEO_EXT.includes(ext))) return false;
    }
    if (q && !`${m.name} ${m.album} ${m.path}`.toLowerCase().includes(q)) return false;
    return true;
  });
}
function renderMediaPane(): string {
  const albums = Array.from(new Set(S.media.map((m: any) => m.album).filter(Boolean))) as string[];
  const albumMenu = S.albumMenu ? `<div class="menu list-menu">
      <button data-album="" class="${S.mediaAlbum === "" ? "on" : ""}">All albums</button>
      <div class="menu-sep"></div>
      ${albums.map((a) => `<button data-album="${esc(a)}" class="${S.mediaAlbum === a ? "on" : ""}">${esc(a)}</button>`).join("")}
    </div>` : "";
  const list = filteredMedia();
  let html = `<div class="media-pane"><div class="media-main">
    <div class="media-head">
      <h2>Media</h2><span class="spacer"></span>
      <input class="search" id="media-search" placeholder="⌕ Search media" value="${esc(S.mediaSearch)}" />
      <button class="btn soft" id="add-media">＋ Add files</button>
      <button class="btn" id="new-album">New album</button>
    </div>
    <div class="filter-row media-filters">
      <span class="menu-wrap"><button class="pill-btn ${S.mediaAlbum ? "on" : ""}" id="album-menu">${esc(S.mediaAlbum || "All albums")} ▾</button>${albumMenu}</span>
      <button class="pill-btn ${S.mediaKind === "image" ? "on" : ""}" data-media-kind="image">Images</button>
      <button class="pill-btn ${S.mediaKind === "video" ? "on" : ""}" data-media-kind="video">Video</button>
      <button class="pill-btn ${S.mediaKind === "doc" ? "on" : ""}" data-media-kind="doc">Documents</button>
    </div>
    <div class="media-scroll"><div class="media-grid">`;
  for (const m of list) {
    const act = S.selectedMedia?.path === m.path ? "active" : "";
    html += `<div class="media-card ${act}" data-media="${esc(m.path)}">
      <div class="thumb" data-media-lightbox="${esc(m.path)}">${mediaThumbHtml(m)}</div>
      <div class="m-name">${esc(m.name)}</div>
      <div class="m-meta">${fmtSize(m.size)}</div>
    </div>`;
  }
  html += `</div></div></div>`;
  const sm = S.selectedMedia;
  if (sm) {
    const used = S.mediaUsage.length
      ? S.mediaUsage.map((u: any) => {
          const p = typeof u === "string" ? { path: u, category: "page" } : u;
          const title = S.pages.find((pg) => pg.path === p.path)?.title ?? p.path;
          return p.category === "page"
            ? `<button class="usage-link" data-open-page="${esc(p.path)}">${esc(title)}</button>`
            : `<div class="usage-ref mono small">${esc(p.path)}</div>`;
        }).join("")
      : `<span class="muted">—</span>`;
    const modified = sm.modified ? new Date(sm.modified * 1000).toISOString().slice(0, 16).replace("T", " ") : "";
    html += `<div class="media-detail">
      <div class="md-preview" data-media-lightbox="${esc(sm.path)}">${mediaThumbHtml(sm)}</div>
      <div class="md-name">${esc(sm.name)}</div>
      <div class="md-prop">${esc(sm.album)} · ${esc(extOf(sm.name))}</div>
      <div class="md-prop">${fmtSize(sm.size)}${modified ? ` · ${esc(modified)}` : ""}</div>
      <div class="hr"></div>
      <div class="overline">USED BY</div>
      <div class="md-usage">${used}</div>
      <div class="md-actions">
        <button class="btn small" id="md-quicklook">Quick Look</button>
        <button class="btn small" id="md-rename">Rename</button>
        <button class="btn small ghost" id="md-move">Move…</button>
      </div>
      <button class="btn danger small md-trash" id="md-trash">Move to Trash…</button>
    </div>`;
  }
  html += `</div>`;
  return html;
}
async function selectMedia(path: string) {
  S.selectedMedia = S.media.find((m: any) => m.path === path) ?? null;
  S.mediaUsage = [];
  render();
  if (!S.selectedMedia || !S.siteId) return;
  const used = await call("media_usage", { siteId: S.siteId, path }).catch(() => []);
  if (S.selectedMedia?.path === path) { S.mediaUsage = Array.isArray(used) ? used : []; render(); }
}
async function addMediaFiles() {
  if (!S.siteId) return;
  const raw = prompt("Add files — absolute path(s), one per line", "");
  if (!raw) return;
  const dir = "static/media";
  let added = 0;
  for (const src of raw.split("\n").map((x) => x.trim()).filter(Boolean)) {
    try { await call("add_media_cmd", { siteId: S.siteId, source: src, relDir: dir }); added++; } catch { /* toast shown */ }
  }
  await loadMedia();
  if (added) toast(`Added ${added} file(s)`);
  render();
}
async function moveMedia(from: string, destDir: string) {
  if (!S.siteId) return;
  const dest = destDir.trim().replace(/^\/+|\/+$/g, "");
  if (!dest) return;
  const moved = await call("move_media", { siteId: S.siteId, from, destDir: dest });
  await loadMedia();
  S.selectedMedia = S.media.find((m: any) => m.path === moved) ?? null;
  if (S.selectedMedia) { S.mediaUsage = await call("media_usage", { siteId: S.siteId, path: S.selectedMedia.path }).catch(() => []); }
  render();
}

function renderMainColumn(): string {
  if (!curSite()) return `<div class="col-main"></div>`;
  if (S.tab === "site") return `<div class="col-main"><div class="site-pane">${S.section === "check" ? renderCheckView() : renderSiteSection()}</div></div>`;
  if (S.tab !== "pages") return "";
  if (!S.selected) return `<div class="col-main"><div class="empty-state"><button class="btn soft" id="new-page-main">＋ New page</button></div></div>`;
  const p = S.selected;
  const st = serverState(S.siteId);
  const running = isRunning(st);
  const previewUrl = previewUrlFor(st, p);
  const shownUrl = previewUrl.replace(/^https?:\/\//, "");
  let html = `<div class="col-main"><div class="editor-wrap"><div class="editor">
    <div class="doc-head">
      <h2>${esc(p.title)}${S.pageDirty ? `<span class="dirty" title="Unsaved"> •</span>` : ""}</h2>
      <div class="doc-path">${esc(p.path)}</div>
    </div>
    <div class="mode-bar">
      <div class="seg" role="tablist">
        <button class="seg-btn ${S.editorMode === "write" ? "active" : ""}" data-mode="write">Write</button>
        <button class="seg-btn ${S.editorMode === "split" ? "active" : ""}" data-mode="split">Split</button>
        <button class="seg-btn ${S.editorMode === "preview" ? "active" : ""}" data-mode="preview">Preview</button>
      </div>
      <span class="spacer"></span>
      <button class="btn ${S.showFind ? "soft" : ""}" id="toggle-find" title="Find ⌘F">Find</button>
      <button class="btn ${S.showInspector ? "soft" : ""}" id="toggle-inspector" title="Inspector ⌥⌘I">Inspector</button>
      <button class="btn soft save-btn" id="save-page" title="Save ⌘S">Save ⌘S</button>
    </div>
    ${S.showFind && S.editorMode !== "preview" ? `<div class="find-bar"><input id="find-input" placeholder="Find in page" value="${esc(S.findQuery)}" /><input id="replace-input" placeholder="Replace with" value="${esc(S.replaceQuery)}" /><button class="btn small" id="find-next">Next</button><button class="btn small" id="replace-all">Replace All</button><button class="btn small" id="find-close">✕</button></div>` : ""}
    ${S.editorMode === "preview" ? `<div class="preview-frame">${previewIframeHtml(previewUrl, running)}</div>` : `<textarea id="page-editor">${esc(S.pageText)}</textarea>`}
    <div class="foot"><span>${fmtCount(p.word_count)} words · ${p.reading_time_minutes} min read</span><span>${esc(p.path)}</span></div>
  </div>`;
  if (S.editorMode === "split") {
    html += `<div class="preview-pane">${running ? `<div class="preview-head">${esc(shownUrl)}</div>${previewIframeHtml(previewUrl, true)}` : previewIframeHtml(previewUrl, running)}</div>`;
  }
  if (S.showInspector) html += renderInspector(p);
  html += `</div></div>`;
  return html;
}

// Both Split and Preview load the selected page's own URL; a stopped server gets a Start button, not a dead iframe.
function previewIframeHtml(url: string, running: boolean): string {
  if (!running) return `<div class="preview-off"><button class="btn primary" data-start-server="1">▶ Start</button></div>`;
  return `<iframe title="Page preview" src="${esc(url)}"></iframe>`;
}

function renderInspector(p: Page): string {
  const extra = S.inspectorExtra;
  return `<div class="inspector">
    <div class="insp-head"><div class="overline">PAGE</div><button class="btn ghost small" id="save-fm">Save</button></div>
    <label class="field"><span>Title</span><input id="fm-title" value="${esc(p.title)}" /></label>
    <label class="field"><span>Date</span><input id="fm-date" value="${esc(p.date ?? "")}" placeholder="2026-01-31" /></label>
    <label class="field switch-row"><span>Draft</span><input type="checkbox" class="switch" id="fm-draft" ${p.draft ? "checked" : ""} /></label>
    <label class="field"><span>Tags</span><input id="fm-tags" value="${esc(p.tags.join(", "))}" /></label>
    <label class="field"><span>Categories</span><input id="fm-categories" value="${esc(p.categories.join(", "))}" /></label>
    <div class="overline">RESOURCES (${p.bundle_resources.length})</div>
    ${p.bundle_resources.map((r) => `<div class="res-item">${esc(r)}</div>`).join("") || `<div class="res-item none">None</div>`}
    <div class="insp-links">
      <button class="btn ghost small ${extra === "backlinks" ? "on" : ""}" id="show-backlinks">Linked from${S.backlinkCount ? ` ${S.backlinkCount}` : ""}</button>
      <button class="btn ghost small ${extra === "outline" ? "on" : ""}" id="show-outline">Outline</button>
      <button class="btn ghost small" id="show-versions">Versions</button>
    </div>
    <div id="inspector-extra" class="insp-extra"${extra ? "" : " hidden"}>${S.inspectorExtraHtml}</div>
    <div class="overline">PAGE ACTIONS</div>
    <div class="actions-list">
      <button class="action-row" id="copy-page">Duplicate</button>
      <button class="action-row" id="rename-page">Rename / Move…</button>
      <button class="action-row" id="translate-page">Translate…</button>
      <button class="action-row" id="save-archetype">Save as Archetype…</button>
      <button class="action-row" id="open-editor">Open in editor</button>
      <button class="action-row danger" id="delete-page">Move to Trash…</button>
    </div>
  </div>`;
}

function configDirtyCount(): number {
  const orig = new Map<string, string>((S.config?.sections ?? []).flatMap((s: any) => (s.fields ?? []).map((f: any) => [f.key, String(f.value ?? "")] as [string, string])));
  return Object.entries(S.configEdits).filter(([k, v]) => (orig.get(k) ?? "") !== String(v)).length;
}
async function saveServerOptions(patch: Record<string, any>) {
  if (!S.siteId) return;
  const opts: any = { ...(S.siteSettings?.server ?? {}), ...patch };
  await call("set_server_options", { siteId: S.siteId, options: opts });
  S.siteSettings = await call("get_site_settings", { siteId: S.siteId });
}
async function saveSnapshotKeep(keep: number) {
  if (!S.siteId) return;
  const cur = S.siteSettings?.snapshot ?? { enabled: true, keep_per_file: 50 };
  await call("set_snapshot_settings", { siteId: S.siteId, settings: { enabled: cur.enabled !== false, keep_per_file: keep } });
  S.siteSettings = await call("get_site_settings", { siteId: S.siteId });
  S.historyMenu = false;
  render();
}
function relTime(iso: string | null | undefined): string {
  if (!iso) return "";
  const t = Date.parse(iso); if (isNaN(t)) return "";
  const mins = Math.max(0, Math.round((Date.now() - t) / 60000));
  if (mins < 1) return "just now";
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.round(mins / 60);
  if (hrs < 24) return `${hrs}h ago`;
  return `${Math.round(hrs / 24)}d ago`;
}
function histTime(iso: string): string {
  const d = new Date(iso); if (isNaN(d.getTime())) return "";
  const now = new Date();
  const hm = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  const dayDiff = Math.floor((new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() - new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()) / 86400000);
  if (dayDiff === 0) return `Today ${hm}`;
  if (dayDiff === 1) return `Yesterday ${hm}`;
  return `${MONTHS[d.getMonth()]} ${d.getDate()} ${hm}`;
}

function renderSiteSection(): string {
  if (!curSite()) return "";
  switch (S.section) {
    case "config": {
      const head = `<div class="pane-head"><h2>Config</h2>`;
      if (!S.config) return `${head}</div>`;
      const doc = S.config.doc;
      if (doc.is_config_dir) return `${head}<button class="btn" id="reveal-site">Open in Finder</button></div>`;
      const fname = String(doc.relative_path ?? "").split("/").pop() ?? "";
      const sections = S.config.sections as any[];
      const dirty = configDirtyCount();
      const form = `<div class="cfg-form">${sections.map((sec) => `<div class="overline">${esc(sec.name)}</div>${(sec.fields ?? []).map((f: any) => `<div class="cfg-row"><label>${esc(f.key)}</label><input data-cfg="${esc(f.key)}" value="${esc(S.configEdits[f.key] ?? f.value)}" /></div>`).join("")}`).join("")}</div>`;
      const raw = `<textarea id="cfg-raw" class="cfg-raw">${esc(S.configRawDraft)}</textarea>`;
      return `${head}<span class="file-pill">${esc(fname)}</span><span class="spacer"></span>
          <div class="seg"><button class="seg-btn ${S.configView === "structured" ? "active" : ""}" data-config-view="structured">Structured</button><button class="seg-btn ${S.configView === "raw" ? "active" : ""}" data-config-view="raw">Raw</button></div></div>
        <div class="cfg-body">${S.configView === "raw" ? raw : form}</div>
        <div class="sticky-bar"><span class="${dirty ? "dirty-count on" : "dirty-count"}">${dirty ? `${dirty} unsaved changes` : "Up to date"}</span><span class="spacer"></span>
          <button class="btn ghost" id="revert-config" ${dirty || S.configView === "raw" ? "" : "disabled"}>Revert</button>
          <button class="btn soft save-btn" id="save-config">Save ⌘S</button></div>`;
    }
    case "theme": {
      const themes = S.themes;
      const tree = S.templateTree;
      const tp = S.templatePreview;
      const pv = S.previewWithPage ? S.pages.find((p) => p.path === S.previewWithPage) : null;
      const pageUrl = tp ? (tp.info?.use_home ? (tp.info?.origin ?? "") : `${tp.info?.origin ?? ""}${(tp.info?.page ?? "").replace(/^content\//, "").replace(/\.md$/, "/")}`) : "";
      const right = tp
        ? `<div class="tp-head"><span class="tp-title">Preview — ${esc(tp.layout)}</span><span class="spacer"></span><button class="btn ghost small" id="close-template-preview">Close</button></div>
           ${tp.info?.running ? `<iframe class="tp-frame" title="Template preview" src="${esc(pageUrl)}"></iframe>` : `<div class="preview-off"><button class="btn primary" data-start-server="1">▶ Start</button></div>`}`
        : tree.map((t) => `<div class="tpl-row ${S.selectedTemplate === t.path ? "active" : ""}" data-template="${esc(t.path)}"><span class="tpl-name">${esc(t.path)}</span><span class="pill neutral">${esc(t.source)}</span></div>`).join("") || `<div class="muted small">—</div>`;
      return `<div class="pane-head"><h2>Appearance</h2></div>
        <div class="appearance-grid">
          <div class="card">
            <div class="overline">THEME</div>
            ${themes.map((t: any) => `<div class="theme-row"><span class="theme-dot ${t.active ? "on" : ""}"></span><span class="theme-name">${esc(t.name)}</span>${t.active ? `<span class="pill">Active</span>` : ""}</div>`).join("") || `<div class="muted small">—</div>`}
            <button class="btn" id="toggle-new-theme">＋ New theme</button>
            ${S.newThemeOpen ? `<div class="new-theme">
              <div class="new-theme-row"><input id="new-theme-name" placeholder="my-theme" /><button class="btn primary small" id="create-theme">Create</button></div>
              <label class="flag-inline"><span>Include placeholder content</span><input type="checkbox" class="switch" id="theme-placeholder" /></label>
              <label class="flag-inline"><span>Set as active theme</span><input type="checkbox" class="switch" id="theme-activate" checked /></label>
            </div>` : ""}
          </div>
          <div class="card wide">
            <div class="card-head"><div class="overline">TEMPLATES</div><span class="spacer"></span>
              <select id="preview-with" title="Preview with">
                <option value="">Preview with…</option>
                ${S.pages.map((p) => `<option value="${esc(p.path)}" ${S.previewWithPage === p.path ? "selected" : ""}>${esc(p.title)}</option>`).join("")}
              </select>
            </div>
            <div class="tpl-tree">${right}</div>
          </div>
        </div>
        <div class="muted small" style="display:none">${esc(pv?.path ?? "")}</div>`;
    }
    case "server": {
      const opts = S.siteSettings?.server ?? { port: 1313, build_drafts: true, build_future: false, build_expired: false, disable_fast_render: false, bind_all: false, open_browser: false };
      const st = serverState(S.siteId);
      const running = isRunning(st);
      const flags: [string, string][] = [
        ["build_drafts", "Include drafts"], ["build_future", "Include future content"], ["build_expired", "Include expired content"],
        ["disable_fast_render", "Disable fast render"], ["bind_all", "Preview on LAN"], ["open_browser", "Open in browser when starting"],
      ];
      const conflict = isRunning(st) && S.portConflict && S.portConflict.want === opts.port ? S.portConflict : null;
      return `<div class="pane-head"><h2>Server</h2></div>
        <div class="cfg-row"><label>Port</label><input id="srv-port" type="number" style="width:100px" value="${esc(String(opts.port ?? 1313))}" />
          ${conflict ? `<span class="small" id="effective-port">Running on ${esc(String(conflict.actual))} (${esc(String(conflict.want))} in use)</span><button class="btn soft small" id="port-keep-server">Use ${esc(String(conflict.actual))}</button>` : ""}</div>
        <div class="overline">FLAGS</div>
        <div class="flag-list">${flags.map(([k, label]) => `<label class="flag-inline"><span>${label}</span><input type="checkbox" class="switch" data-srv="${k}" ${opts[k] ? "checked" : ""} /></label>`).join("")}</div>
        <div class="overline">MAINTENANCE</div>
        <div class="maint-row">
          <button class="btn" id="clear-hugo-cache">Clear cache</button>
          <button class="btn danger" id="clean-public" ${running ? `disabled title="Stop the server first"` : ""}>Clean public/</button>
          <button class="btn" id="show-qr" ${(opts.bind_all && running) ? "" : `disabled title="Preview on LAN"`}>LAN QR</button>
        </div>`;
    }
    case "publishing": {
      const build = S.siteSettings?.build ?? {};
      const ss: any = S.sourceStatus ?? {};
      const stored = ss.settings ?? S.siteSettings?.source_push ?? { enabled: false, repo: "", branch: "", ssh_key_path: null };
      const sp: any = S.sourceDraft ?? stored;
      const diag = S.sourceDiag;
      const summary = [build.minify ? "Minify" : "", build.gc ? "GC" : "", build.environment || (build.minify || build.gc ? "" : "Defaults")].filter(Boolean).join(" · ");
      const buildFlags: [string, string][] = [["minify", "--minify"], ["gc", "--gc"], ["build_drafts", "--buildDrafts"], ["build_future", "--buildFuture"], ["build_expired", "--buildExpired"], ["clean_destination_dir", "--cleanDestinationDir"], ["enable_git_info", "--enableGitInfo"]];
      const sourceLine = diag
        ? (diag.ok ? `<div class="src-line ok">✓ Connected · ${esc(diag.using ?? "SSH key")}</div>` : `<div class="src-line err">✕ ${esc(diag.message)} <button class="btn soft small" id="sp-creds">Add credential</button></div>`)
        : (ss.token_saved || ss.passphrase_saved ? `<div class="src-line ok">✓ Saved · ${esc(ss.token_location ?? ss.passphrase_location ?? "")}</div>` : "");
      return `<div class="pane-head"><h2>Publishing</h2></div>
        <div class="pub-stack">
        <div class="card">
          <div class="card-head"><div class="card-title">Source</div><span class="spacer"></span>
            <label class="flag-inline"><span>Push on publish</span><input type="checkbox" class="switch" id="sp-enabled" ${sp.enabled ? "checked" : ""} /></label>
          </div>
          ${sp.enabled ? `<div class="src-grid">
            <div class="cfg-row grow"><label>Repository</label><input id="sp-repo" class="mono" placeholder="${esc(ss.resolved_repo || "origin, or owner/name")}" value="${esc(sp.repo ?? "")}" /></div>
            <div class="cfg-row"><label>Branch</label><input id="sp-branch" class="mono" placeholder="${esc(ss.resolved_branch || "main")}" value="${esc(sp.branch ?? "")}" /></div>
            <button class="btn" id="sp-diagnose">Test</button>
            <button class="btn ghost" id="sp-creds">Credentials…</button>
          </div>${sourceLine}` : ""}
        </div>
        <div class="card">
          <div class="card-head"><div class="card-title">Destinations</div><span class="spacer"></span><button class="btn soft" id="add-target">＋ Add destination</button></div>
          <div class="dest-list">${S.targets.map((t) => targetRowHtml(t)).join("") || `<div class="muted small">—</div>`}</div>
        </div>
        <div class="card">
          <div class="card-head"><div class="card-title">Build</div><span class="build-summary">${esc(summary)}</span><span class="spacer"></span><button class="btn ghost small" id="toggle-build">${S.buildOpen ? "Done" : "Edit"}</button></div>
          ${S.buildOpen ? `<div class="build-body">
            <div class="flag-list">${buildFlags.map(([k, label]) => `<label class="flag-inline"><span>${label}</span><input type="checkbox" class="switch" data-build="${k}" ${build[k] ? "checked" : ""} /></label>`).join("")}</div>
            <div class="cfg-row"><label>Environment</label><input id="build-env" placeholder="default" value="${esc(build.environment ?? "")}" /></div>
            <button class="btn soft small" id="save-build-opts">Save</button>
          </div>` : ""}
        </div>
        </div>`;
    }
    case "history": {
      const keep = S.siteSettings?.snapshot?.keep_per_file ?? 50;
      const menu = S.historyMenu ? `<div class="menu list-menu right">${[25, 50, 100].map((n) => `<button data-keep="${n}" class="${keep === n ? "on" : ""}">${n}</button>`).join("")}</div>` : "";
      const ops = S.history;
      const openId = S.historyOpen ?? ops[0]?.id ?? "";
      return `<div class="pane-head"><h2>History</h2><span class="spacer"></span>
          <button class="btn ghost" id="history-open-folder">Open folder</button>
          <span class="menu-wrap"><button class="btn" id="keep-menu">Keep ${keep} ▾</button>${menu}</span></div>
        <div class="hist-list">${ops.map((op: any) => {
          const open = op.id === openId;
          const lines = open ? String(op.changes?.[0]?.diff ?? "").split("\n").slice(0, 6) : [];
          return `<div class="hist-row ${open ? "open" : ""}">
            <div class="hist-time">${esc(histTime(op.created_at))}</div>
            <div class="hist-body">
              <div class="hist-title">${esc(op.label)}</div>
              <div class="hist-sub">${op.changes.length} ${op.changes.length === 1 ? "file" : "files"} · ${esc(op.changes[0]?.path ?? "")}${op.changes.length > 1 ? ` +${op.changes.length - 1}` : ""}</div>
              ${open && lines.length ? `<div class="hist-diff">${lines.map((l: string) => `<div class="diff-line ${l.startsWith("+") ? "add" : l.startsWith("-") ? "del" : ""}">${esc(l)}</div>`).join("")}</div>` : ""}
              ${op.changes.map((c: any) => `<div class="hist-file"><span class="hist-path">${esc(c.path)}</span><button class="btn ghost small" data-undo-file="${esc(op.id)}|${esc(c.path)}">Undo file</button></div>`).join("")}
            </div>
            <div class="hist-actions"><button class="btn" data-restore-op="${esc(op.id)}">Restore</button><button class="icon-btn" data-hist-toggle="${esc(op.id)}" title="Details">⋯</button></div>
          </div>`;
        }).join("") || `<div class="muted small">0</div>`}</div>`;
    }
    default: return "";
  }
}

function diffHtml(diff: string): string {
  return `<div class="diff">${diff.split("\n").map((l) => `<span class="diff-line ${l.startsWith("+") ? "add" : l.startsWith("-") ? "del" : ""}">${esc(l)}</span>`).join("")}</div>`;
}

function renderCheckView(): string {
  const head = `<div class="pane-head"><h2>Check</h2><span class="spacer"></span><button class="btn soft" id="run-check">${S.check ? "Check again" : "Check"}</button></div>`;
  if (!S.check) return `${head}<div class="muted small">—</div>`;
  const r = S.check;
  const st = r.stats ?? {};
  const findings = (r.findings ?? []) as any[];
  const errors = findings.filter((f) => String(f.severity).toLowerCase() === "error").length;
  const warnings = findings.filter((f) => String(f.severity).toLowerCase() === "warning").length;
  const notes = findings.filter((f) => String(f.severity).toLowerCase() === "note").length;
  const actionable = errors + warnings;
  const scoreClass = r.score == null ? "" : r.score >= 80 ? "green" : r.score >= 50 ? "orange" : "red";
  const statusLine = r.built
    ? `${actionable ? `${actionable} issue${actionable === 1 ? "" : "s"} to fix` : "Ready to publish"}${notes ? ` · ${notes} note${notes === 1 ? "" : "s"}` : ""}`
    : "Build failed";
  const trend = (st.trend ?? []) as number[];
  const max = Math.max(...trend, 0.001);
  const bars = trend.map((v) => `<span class="trend-bar" style="height:${Math.max(3, Math.round((v / max) * 24))}px"></span>`).join("");
  const meta = [`${Number(st.build_seconds ?? 0).toFixed(1)} s`, `${st.html_pages ?? 0} pages`, st.hugo_version ? `Hugo ${st.hugo_version}` : "", `${trend.length} builds`].filter(Boolean).join(" · ");
  const rank: Record<string, number> = { error: 0, warning: 1, note: 2 };
  const sorted = [...findings].sort((a, b) => (rank[String(a.severity).toLowerCase()] ?? 9) - (rank[String(b.severity).toLowerCase()] ?? 9));
  const rows = sorted.map((f) => `<div class="finding">
      <span class="sev ${esc(String(f.severity).toLowerCase())}">${esc(String(f.severity).toUpperCase())}</span>
      <div class="body"><div class="title">${esc(f.title)}</div><div class="fd">${esc(f.detail)}</div>${f.file ? `<div class="loc">${esc(f.file)}${f.line ? ":" + esc(String(f.line)) : ""}</div>` : ""}</div>
      ${f.fix ? `<button class="btn soft small" data-fix="${esc(f.fix)}" data-fix-file="${esc(f.file ?? "")}" data-fix-detail="${esc(f.detail ?? "")}">Fix</button>` : ""}
      ${f.fix === "workflow-conflict" ? `<button class="btn soft small" data-fix="workflow-conflict-actions" data-fix-file="${esc(f.file ?? "")}" data-fix-detail="${esc(f.detail ?? "")}">Keep Actions…</button>` : ""}
    </div>`).join("");
  return `${head}
    <div class="score-card">
      <div class="score ${scoreClass}">${r.score ?? "—"}</div>
      <div class="score-body"><div class="overline">Site health score</div><div class="score-status">${esc(statusLine)}</div><div class="score-meta">${esc(meta)}</div></div>
      <span class="spacer"></span>
      <div class="trend" title="Recent build times">${bars}</div>
    </div>
    <div class="findings">${rows || `<div class="findings-empty">0 issues</div>`}</div>`;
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
    const cat = S.settingsCat ?? "general";
    const cats: [string, string][] = [["general", "General"], ["notifications", "Notifications"], ["github", "GitHub"], ["environment", "Environment"], ["updates", "Updates"]];
    let body = "";
    if (cat === "general") {
      body = `<div class="set-row"><label>Appearance</label><select id="set-appearance">${["flat", "warm-gradient", "quartet", "liquid-glass"].map((a) => `<option value="${a}" ${s.appearance === a ? "selected" : ""}>${a}</option>`).join("")}</select></div>
        <label class="flag-inline"><span>Show menu bar icon</span><input type="checkbox" class="switch" id="set-menu-bar" ${s.show_menu_bar_icon ? "checked" : ""} /></label>
        <label class="flag-inline"><span>Start servers again when HugoKit opens</span><input type="checkbox" class="switch" id="set-restart" ${s.restart_servers_on_open ? "checked" : ""} /></label>
        <label class="flag-inline"><span>Show changes before publishing</span><input type="checkbox" class="switch" id="set-changes" ${s.show_changes_before_publishing ? "checked" : ""} /></label>`;
    } else if (cat === "notifications") {
      const labels: [string, string][] = [["publish_succeeded", "Publish succeeded"], ["publish_failed", "Publish failed"], ["server_started", "Server started"], ["server_stopped_unexpectedly", "Server stopped unexpectedly"]];
      body = labels.map(([k, l]) => `<label class="flag-inline"><span>${l}</span><input type="checkbox" class="switch" data-notif="${k}" ${s.notifications?.[k] ? "checked" : ""} /></label>`).join("") + `<div style="margin-top:8px"><button class="btn" id="open-notif-settings">Open Notification Settings…</button></div>`;
    } else if (cat === "github") {
      body = githubSectionHtml(s);
    } else if (cat === "environment") {
      body = `<div class="env-row"><span class="env-name">Hugo</span><span class="env-val">${S.hugo?.found ? esc(S.hugo.info.version ?? "") : "—"}</span><button class="btn ghost small" id="settings-retry-hugo">Re-detect</button></div>
        <div class="env-row"><span class="env-name">Git</span><span class="env-val">${S.git?.found ? esc(String(S.git.version ?? "").replace("git version ", "")) : "—"}</span><button class="btn ghost small" id="settings-retry-git">Re-detect</button></div>
        <div class="env-row"><span class="env-name">Dart Sass</span><span class="env-val"></span></div>
        <div style="margin-top:8px"><button class="btn ghost" id="copy-diagnostics">Copy diagnostics</button>${!S.hugo?.found ? ` <button class="btn" id="settings-install-hugo">Install Hugo</button>` : ""}</div>`;
    } else {
      body = `<div class="set-row"><label>Version</label><span class="mono">${esc(S.hugo?.app_version ?? "0.1.0")}</span></div>
        <div><button class="btn" id="check-update">Check for Updates…</button></div>`;
    }
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal sheet settings-sheet">
      <h3>Settings</h3>
      <div class="settings-grid">
        <div class="set-nav">${cats.map(([k, l]) => `<button class="nav-row ${cat === k ? "active" : ""}" data-set-cat="${k}">${l}</button>`).join("")}</div>
        <div class="set-pane">${body}</div>
      </div>
      <div class="sheet-actions"><button class="btn ghost" data-close-modal="1">Close</button><button class="btn primary" id="save-settings">Save</button></div>
    </div></div>`;
  }
  if (m.kind === "watch-folder") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal sheet add-site-sheet"><h3>Watch folder</h3>
      <div class="form-row"><label>Save directory</label><input id="watch-folder-path" class="mono" placeholder="/Users/you/Developer" /></div>
      <div class="sheet-actions"><button class="btn ghost" data-close-modal="1">Cancel</button><button class="btn primary" id="do-watch-folder">Watch folder</button></div>
    </div></div>`;
  }
  if (m.kind === "add-site") {
    const tab = S.addSiteTab ?? "existing";
    const tabs: [string, string][] = [["existing", "Existing folder"], ["new", "New site"], ["git", "From Git"]];
    let body = "";
    if (tab === "existing") {
      body = `<div class="form-row"><label>Save directory</label><input id="add-site-path" class="mono" placeholder="/Users/you/site" /></div>
        <div id="add-site-diag" class="diag-box">${siteDiagHtml(S.addSiteDiag)}</div>`;
    } else if (tab === "new") {
      body = `<div class="form-row"><label>Save directory</label><input id="ns-dir" class="mono" placeholder="/Users/you/Sites/my-site" /></div>
        <div class="two-col">
          <div class="form-row"><label>Config format</label><select id="ns-format"><option value="toml">TOML</option><option value="yaml">YAML</option><option value="json">JSON</option></select></div>
          <div class="form-row"><label>Starter</label><select id="ns-template"><option value="starter">Starter</option><option value="blank">Blank</option></select></div>
        </div>
        <div class="starter-opts">
          <label class="flag-inline"><span>Blog</span><input type="checkbox" class="switch" id="ns-opt-blog" checked /></label>
          <label class="flag-inline"><span>Projects</span><input type="checkbox" class="switch" id="ns-opt-projects" checked /></label>
          <label class="flag-inline"><span>About page</span><input type="checkbox" class="switch" id="ns-opt-about" checked /></label>
          <label class="flag-inline"><span>Theme toggle</span><input type="checkbox" class="switch" id="ns-opt-theme" checked /></label>
          <label class="flag-inline"><span>Tags &amp; categories</span><input type="checkbox" class="switch" id="ns-opt-tags" checked /></label>
        </div>
        <label class="flag-inline"><span>Initialise Git</span><input type="checkbox" class="switch" id="ns-git" checked /></label>`;
    } else {
      body = `<div class="form-row"><label>Repository URL</label><input id="import-url" class="mono" placeholder="https://github.com/you/site" /></div>
        <div class="form-row"><label>Save directory</label><input id="import-parent" class="mono" placeholder="/Users/you/Developer" /></div>`;
    }
    const errs = (S.addSiteDiag?.findings ?? []).filter((f: any) => f.level === "error").length;
    const primary = tab === "existing"
      ? `<button class="btn primary" id="do-add-site">${errs ? "Add anyway" : "Add site"}</button>`
      : tab === "new" ? `<button class="btn primary" id="do-create-site">Create site</button>`
      : `<button class="btn primary" id="do-import-git">Clone and Add</button>`;
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal sheet add-site-sheet">
      <h3>Add site</h3>
      <div class="seg seg-full">${tabs.map(([k, l]) => `<button class="seg-btn ${tab === k ? "active" : ""}" data-add-tab="${k}">${l}</button>`).join("")}</div>
      ${body}
      <div class="sheet-actions"><button class="btn ghost" data-close-modal="1">Cancel</button>${primary}</div>
    </div></div>`;
  }
  if (m.kind === "target") {
    const editing = S.editingTargetId ? S.targets.find((x) => x.id === S.editingTargetId) : null;
    const k: any = editing?.kind ?? {};
    const rawKind = k.kind ?? "Host";
    const kind = rawKind === "Host" ? "host" : rawKind === "LocalDirectory" ? "local" : rawKind === "ExternalBuild" ? "external" : "github";
    const proto = k.protocol ?? "sftp";
    const strategy = k.strategy ?? "GitHubActions";
    const branchDefault = strategy === "BuiltSiteBranch" ? "gh-pages" : "main";
    const authMode = k.auth === "key" ? "key" : "password";
    const hide = (on: boolean) => (on ? "" : "display:none");
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>${editing ? "Edit Destination" : "Add Output Destination"}</h3>
      <div class="form-row"><label>Type</label><select id="tgt-kind" ${editing ? "disabled" : ""}>
        <option value="host" ${kind === "host" ? "selected" : ""}>FTP / SFTP upload</option>
        <option value="local" ${kind === "local" ? "selected" : ""}>Local directory</option>
        <option value="github" ${kind === "github" ? "selected" : ""}>GitHub Pages</option>
        <option value="external" ${kind === "external" ? "selected" : ""}>External build (reminder only)</option>
      </select></div>
      <div id="tgt-host" style="${hide(kind === "host")}">
        <div class="form-row"><label>Protocol</label><select id="tgt-proto"><option value="sftp" ${proto === "sftp" ? "selected" : ""}>SFTP</option><option value="ftp" ${proto === "ftp" ? "selected" : ""}>FTP (explicit TLS)</option></select></div>
        <div class="form-row"><label>Host</label><input id="tgt-host-name" placeholder="ssh.example.com" value="${esc(k.host ?? "")}" /></div>
        <div class="form-row"><label>Port</label><input id="tgt-port" type="number" value="${esc(String(k.port ?? (proto === "ftp" ? 21 : 22)))}" /></div>
        <div class="form-row"><label>Username</label><input id="tgt-user" value="${esc(k.user ?? "")}" /></div>
        <div class="form-row" id="tgt-auth-row" style="${hide(proto !== "sftp")}"><label>Auth</label><select id="tgt-auth"><option value="password" ${authMode === "password" ? "selected" : ""}>Password</option><option value="key" ${authMode === "key" ? "selected" : ""}>SSH private key</option></select></div>
        <div class="form-row" id="tgt-pw-row" style="${hide(proto === "sftp" && authMode === "key")}"><label>Password</label><input id="tgt-pass" type="password" autocomplete="off" placeholder="${editing ? "leave blank to keep saved password" : ""}" /></div>
        ${editing && S.targetCredStatus ? `<div class="small muted cred-status">${S.targetCredStatus.password_saved ? `✓ Password · ${esc(String(S.targetCredStatus.password_location ?? "vault").replace(/^keychain$/i, "Keychain"))}` : "Password not saved"}${S.targetCredStatus.passphrase_saved ? ` · ✓ Passphrase · ${esc(String(S.targetCredStatus.passphrase_location ?? "vault").replace(/^keychain$/i, "Keychain"))}` : ""}</div>` : ""}
        <div id="tgt-key-rows" style="${hide(!(authMode === "key" && proto === "sftp"))}">
          <div class="form-row"><label>SSH key file</label><input id="tgt-key" placeholder="~/.ssh/id_ed25519" value="${esc(k.ssh_key_path ?? "")}" /></div>
          <div class="form-row"><label>Key passphrase</label><input id="tgt-keypass" type="password" autocomplete="off" placeholder="${editing ? "leave blank to keep saved passphrase" : "optional"}" /></div>
        </div>
        <div class="form-row"><label>Remote path</label><input id="tgt-remote" placeholder="/public_html" value="${esc(k.remote_path ?? "")}" /></div>
        <div class="form-row"><label>Public URL</label><input id="tgt-public" placeholder="https://example.com/" value="${esc((k.public_url ?? "") || "")}" /></div>
      </div>
      <div id="tgt-local" style="${hide(kind === "local")}">
        <div class="form-row"><label>Folder path</label><input id="tgt-local-path" placeholder="/Users/you/Sites/published" value="${esc(k.path ?? "")}" /></div>
        <div class="form-row"><label>Public URL</label><input id="tgt-local-public" placeholder="optional — used only for the live check" value="${esc((k.public_url ?? "") || "")}" /></div>
      </div>
      <div id="tgt-gh" style="${hide(kind === "github")}">
        <div class="form-row"><label>Repository</label><input id="gh-repo" placeholder="you/my-blog" value="${esc(k.repo ?? "")}" /></div>
        <div class="form-row"><label>Strategy</label><select id="gh-strategy"><option value="GitHubActions" ${strategy === "GitHubActions" ? "selected" : ""}>GitHub Actions — commit &amp; push source, Actions builds</option><option value="BuiltSiteBranch" ${strategy === "BuiltSiteBranch" ? "selected" : ""}>Built site branch — build here, force-push the branch</option></select></div>
        <div class="form-row"><label>Branch</label><input id="gh-branch" value="${esc(k.branch ?? branchDefault)}" /></div>
        <div class="small" id="gh-branch-hint">${strategy === "BuiltSiteBranch" ? "Publish branch: the built site is force-pushed to this branch (default gh-pages) and GitHub Pages serves it." : "Source branch: the site source is pushed here and the workflow runs on it (default main)."}</div>
        <div class="form-row"><label>baseURL</label><input id="gh-baseurl" placeholder="auto from repo" value="${esc(k.base_url ?? "")}" /></div>
      </div>
      <div id="tgt-external" style="${hide(kind === "external")}">
        <div class="form-row"><label>Public URL</label><input id="tgt-ext-public" placeholder="optional — https://www.example.com/" value="${esc((k.public_url ?? "") || "")}" /></div>
      </div>
      <div class="form-row"><label>Name (optional)</label><input id="tgt-name" placeholder="production" value="${esc(editing?.name ?? "")}" /></div>
      <label class="small"><input type="checkbox" id="tgt-keychain" /> Store the password/passphrase in macOS Keychain instead of the site credential vault</label>
      <div class="hr"></div>
      <button class="btn primary" id="do-add-target">${editing ? "Save Changes" : "Add Destination"}</button>
      <button class="btn" id="do-test-target">Test Connection</button>
      <button class="btn" data-close-modal="1">Cancel</button>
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
  if (m.kind === "lightbox") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal lightbox-modal">
      <div class="lb-head"><span>${esc(m.data?.name ?? "")}</span><span class="spacer"></span><button class="icon-btn" data-close-modal="1" title="Close">×</button></div>
      <img class="lb-img" src="${esc(m.data?.url ?? "")}" alt="${esc(m.data?.name ?? "")}" />
    </div></div>`;
  }
  if (m.kind === "confirm-clean") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal sheet" style="width:min(420px,94vw)">
      <h3>Clean public/</h3>
      <div class="small mono">public/</div>
      <div class="sheet-actions"><button class="btn" data-close-modal="1">Cancel</button><button class="btn danger" id="confirm-clean-go">Clean public/</button></div>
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
      <div class="form-row"><label>Draft state</label><select id="be-draft"><option value="keep">Keep as is</option><option value="draft">Mark as draft</option><option value="publish">Publish (not draft)</option></select></div>
      <div class="form-row"><label>Add tags</label><input id="be-add-tags" placeholder="comma, separated" /></div>
      <div class="form-row"><label>Remove tags</label><input id="be-remove-tags" placeholder="comma, separated" /></div>
      <button class="btn primary" id="apply-batch-edit">Apply to ${S.checked.size} pages</button>
      <button class="btn" data-close-modal="1">Cancel</button></div></div>`;
  }
  if (m.kind === "qr") {
    const q = m.data;
    const hint = q.bind_all ? (q.lan_url ? "Scan on a phone or tablet on the same Wi-Fi network:" : "Bound to 0.0.0.0 but no LAN address was found. Join a Wi-Fi network and try again.") : "";
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal" style="width:min(560px,96vw)"><h3>LAN Preview QR</h3>
      ${hint ? `<div class="small">${esc(hint)}</div>` : ""}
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
      <div class="small">Last run crashed</div>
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
    const pv = S.publishView;
    if (!pv) return `<div class="modal-backdrop" data-close-modal="1"><div class="modal sheet pub-sheet"><h3>Publish</h3><div class="sheet-actions"><button class="btn ghost" data-close-modal="1">Close</button></div></div></div>`;
    if (pv.stage === "planning") return `<div class="modal-backdrop"><div class="modal sheet pub-sheet"><h3>Publish</h3><div class="tl-row"><span class="tl-glyph muted">…</span><span class="tl-text">Check</span></div></div></div>`;
    if (pv.stage === "running") return `<div class="modal-backdrop"><div class="modal sheet pub-sheet"><h3>Publishing…</h3>
        <div class="sheet-actions"><button class="btn ghost" id="cancel-publish">Cancel</button></div></div></div>`;
    if (pv.stage === "plan") {
      const plan = pv.plan ?? {};
      const errs: string[] = plan.check?.errors ?? [];
      const src = plan.source ?? {};
      const srcChanges: any[] = src.changes ?? [];
      const warns = (S.check?.findings ?? []).filter((f: any) => String(f.severity).toLowerCase() === "warning").length;
      const badge = (a: string) => a === "Delete" ? `<span class="chg del">D</span>` : a === "Add" ? `<span class="chg add">A</span>` : `<span class="chg mod">M</span>`;
      const fileRow = (c: any) => `<div class="pub-file">${badge(String(c.action ?? ""))}<span class="mono">${esc(c.path)}</span></div>`;
      const shown = srcChanges.slice(0, 3);
      const more = srcChanges.length - shown.length;
      const planById = new Map<string, any>((plan.targets ?? []).map((t: any) => [t.id, t]));
      const destIds = Array.from(new Set<string>([...pv.ids, ...S.targets.filter((t) => t.paused).map((t) => t.id)]));
      const destRows = destIds.map((id) => {
        const t: any = S.targets.find((x) => x.id === id) ?? { id, name: id, kind: {} };
        const pt: any = planById.get(id);
        const kind = (t.kind as any)?.kind === "Host" ? String((t.kind as any).protocol ?? "ftp").toUpperCase()
          : (t.kind as any)?.kind === "LocalDirectory" ? "Local folder"
          : (t.kind as any)?.kind === "GitHubPages" ? "GitHub Pages"
          : (t.kind as any)?.kind === "ExternalBuild" ? "External build" : String((t.kind as any)?.kind ?? "");
        let right = "";
        if (pt?.error) right = `<span class="err-text">✕ ${esc(pt.error)}</span>`;
        else if (pt?.reminder) right = `<span class="muted">Reminder only</span>`;
        else if (pt?.strategy === "GitHubActions") right = `<span class="muted">Actions builds</span>`;
        else if ((pt?.changes ?? []).length) right = `<span class="muted">${(pt.changes ?? []).length} files</span>`;
        else if (pt) right = `<span class="muted">up to date</span>`;
        return `<div class="pub-row"><span class="kind-pill">${esc(kind)}</span><span class="dest-name">${esc(t.name || id)}</span>${t.paused ? `<span class="pill amber">Paused</span>` : ""}<span class="spacer"></span>${right}</div>`;
      }).join("");
      const n = srcChanges.length;
      const srcSummary = n === 0 ? "Nothing to commit" : `${n} files · commit locally${src.push_handled_by_actions ? ", pushed by GitHub Actions" : src.push_enabled ? `, push → ${src.branch ?? ""}` : ", local commit only"}`;
      const blocked = errs.length > 0;
      const failedHere = (plan.targets ?? []).filter((t: any) => t.error).length;
      return `<div class="modal-backdrop"><div class="modal sheet pub-sheet">
        <div class="pub-title"><h3>Publish</h3><span class="spacer"></span><span class="muted small">${pv.ids.length} ${pv.ids.length === 1 ? "destination" : "destinations"}</span></div>
        <div class="pub-sec">
          <div class="pub-row"><span class="pub-label">Check</span>
            ${blocked ? `<span class="err-text">✕ ${errs.length} errors</span><span class="spacer"></span><button class="btn ghost small" id="pub-open-check">Open Check</button>`
              : `<span class="ok-text">✓ Ready</span>${warns ? `<button class="btn ghost small" id="pub-warnings">${warns} warnings</button>` : ""}`}
          </div>
        </div>
        <div class="pub-sec">
          <div class="pub-row"><span class="pub-label">Source</span><span class="muted">${esc(srcSummary)}</span></div>
          ${shown.map(fileRow).join("")}
          ${more > 0 ? `<span class="muted small">+${more} more</span>` : ""}
          ${blocked ? `<div class="err-text small">${errs.slice(0, 4).map((e) => esc(e)).join(" · ")}</div>` : ""}
        </div>
        <div class="pub-sec">
          <div class="pub-label">Destinations</div>
          ${destRows}
        </div>
        <div class="sheet-actions"><button class="btn ghost" data-close-modal="1">Cancel</button><button class="btn primary" id="confirm-publish" ${blocked ? "disabled" : ""}>Publish${failedHere ? ` (${pv.ids.length - failedHere} of ${pv.ids.length})` : ""}</button></div>
      </div></div>`;
    }
    // done
    const run = pv.run ?? {};
    const plan = pv.plan ?? {};
    const commitN = (plan.source?.changes ?? []).length;
    const branch = plan.source?.branch || S.sourceStatus?.resolved_branch || "";
    const rows: string[] = [];
    if (run.blocked) {
      rows.push(`<div class="tl-row"><span class="tl-glyph err">✕</span><span class="tl-text">Check failed<div class="tl-sub">${(run.check_errors ?? []).map((e: string) => esc(e)).join(" · ")}</div></span></div>`);
    } else if (run.error) {
      rows.push(`<div class="tl-row"><span class="tl-glyph err">✕</span><span class="tl-text">${esc(run.error)}</span></div>`);
    }
    const src = run.source as any;
    if (src) {
      if (src.commit_ok === false) rows.push(`<div class="tl-row"><span class="tl-glyph err">✕</span><span class="tl-text">Commit failed<div class="tl-sub">${esc(src.commit_message ?? "")}</div></span></div>`);
      else rows.push(`<div class="tl-row"><span class="tl-glyph ok">✓</span><span class="tl-text">Committed ${commitN || 1} files</span></div>`);
      if (src.push_status === "pushed") rows.push(`<div class="tl-row"><span class="tl-glyph ok">✓</span><span class="tl-text">Pushed → ${esc(branch)}</span></div>`);
      else if (src.push_status === "handled_by_actions") rows.push(`<div class="tl-row"><span class="tl-glyph ok">✓</span><span class="tl-text">Push via GitHub Actions</span></div>`);
      else if (src.push_status === "failed") rows.push(`<div class="tl-row"><span class="tl-glyph err">✕</span><span class="tl-text">Source push failed<div class="tl-sub">Nothing was published${src.push_message ? " — " + esc(src.push_message) : ""}</div></span></div>`);
      else if (src.push_status === "skipped" && src.commit_ok !== false) rows.push(`<div class="tl-row"><span class="tl-glyph muted">○</span><span class="tl-text">Local commit only</span></div>`);
    }
    for (const t of (run.targets ?? []) as any[]) {
      const label = t.kind === "setup" ? (t.name ?? "GitHub Pages setup") : `${t.kind ?? ""}${t.name ? ` · ${t.name}` : ""}`;
      if (t.ok) {
        const msg = t.kind === "setup" ? ((t.steps ?? []).join(" · ") || t.message || "") : (t.message ?? "Published");
        rows.push(`<div class="tl-row"><span class="tl-glyph ok">✓</span><span class="tl-text">${esc(label)}${msg ? ` — ${esc(msg)}` : ""}${t.live_ok === true ? " · live ✓" : t.live_ok === false ? " · live ✗" : ""}</span></div>`);
      } else {
        rows.push(`<div class="tl-row"><span class="tl-glyph err">✕</span><span class="tl-text">${esc(label)}<div class="tl-sub">${esc(t.error ?? t.message ?? "failed")}</div></span></div>`);
      }
    }
    const failed = (run.targets ?? []).filter((t: any) => !t.ok).map((t: any) => t.id);
    const ok = !!run.ok;
    return `<div class="modal-backdrop"${ok ? ` data-close-modal="1"` : ""}><div class="modal sheet pub-sheet">
      <h3 class="sheet-title"><span class="title-glyph ${ok ? "ok" : "err"}">${ok ? "✓" : "✕"}</span>${ok ? "Published" : "Publish failed"}</h3>
      <div class="pub-timeline">${rows.join("") || `<div class="muted small">—</div>`}</div>
      <div class="sheet-actions">${failed.length ? `<button class="btn primary" id="publish-retry" data-failed="${failed.join(",")}">Try again (${failed.length})</button>` : `<button class="btn primary" data-close-modal="1">Done</button>`}</div>
    </div></div>`;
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
  if (m.kind === "source-creds") {
    const d: any = S.sourceDraft ?? {};
    const ss: any = S.sourceStatus ?? {};
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal sheet" style="width:min(520px,94vw)"><h3>Credentials</h3>
      ${ss.token_saved ? `<div class="small muted">Saved in ${esc(ss.token_location ?? "vault")}</div>` : ""}
      <div class="form-row"><label>Token</label><input id="sp-token" type="password" autocomplete="off" placeholder="${ss.token_saved ? "saved — leave blank to keep" : "ghp_… / github_pat_…"}" /></div>
      <div class="form-row"><label>SSH key file</label><input id="sp-key" placeholder="~/.ssh/id_ed25519" value="${esc(d.ssh_key_path ?? "")}" /></div>
      <div class="form-row"><label>Key passphrase</label><input id="sp-passphrase" type="password" autocomplete="off" placeholder="${ss.passphrase_saved ? "saved — leave blank to keep" : "optional"}" /></div>
      <label class="flag-inline"><span>Store in Keychain</span><input type="checkbox" class="switch" id="sp-keychain" ${d.use_keychain ? "checked" : ""} /></label>
      <div class="sheet-actions"><button class="btn ghost" data-close-modal="1">Cancel</button><button class="btn primary" id="sp-creds-save">Save</button></div>
    </div></div>`;
  }
  if (m.kind === "config-diff") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal sheet" style="width:min(640px,94vw)"><h3>Review changes</h3>
      ${S.configDiff ? diffHtml(S.configDiff) : `<div class="muted small">—</div>`}
      <div class="sheet-actions"><button class="btn ghost" data-close-modal="1">Cancel</button><button class="btn primary" id="apply-config">Save</button></div>
    </div></div>`;
  }
  if (m.kind === "versions") {
    return `<div class="modal-backdrop" data-close-modal="1"><div class="modal"><h3>Versions</h3>
      ${(m.data ?? []).map((op: any) => `<div class="finding"><div class="body"><b>${esc(op.label)}</b><div class="small">${new Date(op.created_at).toLocaleString()}</div></div>
        <button class="btn small" data-restore-version="${esc(op.id)}">Restore This Version</button></div>`).join("") || `<div class="small">—</div>`}
      <button class="btn" data-close-modal="1">Close</button></div></div>`;
  }
  return "";
}

// ---------- events ----------
function bind() {
  const on = (sel: string, ev: string, fn: (e: any) => void) => document.querySelectorAll(sel).forEach((el) => el.addEventListener(ev, fn));
  on("[data-site]", "click", async (e) => { if ((e.target as HTMLElement).dataset.siteToggle) return; await selectSite((e.currentTarget as HTMLElement).dataset.site!); });
  on("#add-site", "click", () => openModal("add-site"));
  on("#new-site", "click", () => openModal("add-site", { focus: "new" }));
  on("#open-settings", "click", async () => { await refreshGithub(); openModal("settings"); });
  on("#start-server", "click", startServer);
  on("#stop-server", "click", stopServer);
  on("#restart-server", "click", restartServer);
  on("#open-browser", "click", async (e) => { e.preventDefault(); await call("open_url", { url: urlOf(serverState(S.siteId)) }); });
  on("#toggle-log", "click", async () => { S.showLog = !S.showLog; if (S.showLog) await refreshLogs(); render(); });
  on("[data-tab]", "click", async (e) => { S.tab = (e.currentTarget as HTMLElement).dataset.tab as any; S.listMenu = null; S.addMenu = false; S.pubMenu = false; if (S.tab === "media") await loadMedia(); if (S.tab === "site") await loadSectionData(); render(); });
  on("[data-section]", "click", async (e) => { S.section = (e.currentTarget as HTMLElement).dataset.section!; await loadSectionData(); if (S.section === "check") S.check = S.check ?? null; render(); });
  on("#section-menu", "click", () => { S.listMenu = S.listMenu === "section" ? null : "section"; render(); });
  on("#status-menu", "click", () => { S.listMenu = S.listMenu === "status" ? null : "status"; render(); });
  on("#sort-menu", "click", () => { S.listMenu = S.listMenu === "sort" ? null : "sort"; render(); });
  on("[data-section-filter]", "click", (e) => { S.sectionFilter = (e.currentTarget as HTMLElement).dataset.sectionFilter || ""; S.listMenu = null; render(); });
  on("[data-status]", "click", (e) => { S.filter = (e.currentTarget as HTMLElement).dataset.status!; S.listMenu = null; render(); });
  on("[data-sort]", "click", (e) => { S.sortMode = (e.currentTarget as HTMLElement).dataset.sort as any; S.listMenu = null; render(); });
  on("[data-start-server]", "click", () => { void startServer(); });
  on("#page-search", "input", (e) => {
    const val = (e.target as HTMLInputElement).value;
    S.search = val;
    render();
    const input = $("#page-search") as HTMLInputElement | null;
    if (input) { input.focus(); input.setSelectionRange(val.length, val.length); }
  });
  on("[data-page]", "click", async (e) => { if ((e.target as HTMLElement).closest("input,button")) return; const p = S.pages.find((x) => x.path === (e.currentTarget as HTMLElement).dataset.page); if (p) await openPage(p); });
  on("#new-page", "click", createPage);
  on("#new-page-main", "click", createPage);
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
    if (S.inspectorExtra === "backlinks") { S.inspectorExtra = null; render(); return; }
    const links = await call("backlinks_cmd", { siteId: S.siteId, path: S.selected!.path });
    S.backlinkCount = links.length;
    S.inspectorExtra = "backlinks";
    S.inspectorExtraHtml = links.length ? links.map((l: any) => `<div class="extra-row">${esc(l.from_path)}:${l.line} — ${esc(l.text)}</div>`).join("") : `<div class="extra-row muted">0</div>`;
    render();
  });
  on("#show-outline", "click", async () => {
    if (S.inspectorExtra === "outline") { S.inspectorExtra = null; render(); return; }
    const hs = await call("outline_cmd", { siteId: S.siteId, path: S.selected!.path });
    S.inspectorExtra = "outline";
    S.inspectorExtraHtml = hs.map((h: any) => `<div class="extra-row" style="padding-left:${(h.level - 1) * 10}px">${esc(h.text)} <span class="muted">${h.line}</span></div>`).join("") || `<div class="extra-row muted">0</div>`;
    render();
  });
  on("#show-versions", "click", async () => { const v = await call("page_versions", { siteId: S.siteId, path: S.selected!.path }); openModal("versions", v); });
  on("[data-restore-version]", "click", async (e) => { await call("restore_version", { siteId: S.siteId, opId: (e.currentTarget as HTMLElement).dataset.restoreVersion, path: S.selected!.path }); S.modal = null; toast("Version restored"); await openPage(S.selected!); });
  on("[data-srv]", "change", async (e) => {
    const el = e.currentTarget as HTMLInputElement;
    await saveServerOptions({ [el.dataset.srv!]: el.checked });
    toast("Saved");
  });
  on("#srv-port", "change", async (e) => {
    const port = Number((e.currentTarget as HTMLInputElement).value) || 1313;
    await saveServerOptions({ port });
    toast("Saved");
  });
  on("#history-open-folder", "click", () => call("reveal_in_finder", { siteId: S.siteId, path: ".hugokit/snapshots" }));
  on("#keep-menu", "click", () => { S.historyMenu = !S.historyMenu; render(); });
  on("[data-keep]", "click", (e) => { void saveSnapshotKeep(Number((e.currentTarget as HTMLElement).dataset.keep)); });
  on("[data-hist-toggle]", "click", (e) => { const id = (e.currentTarget as HTMLElement).dataset.histToggle!; const cur = S.historyOpen ?? S.history[0]?.id ?? ""; S.historyOpen = cur === id ? "__none__" : id; render(); });
  on("#clear-hugo-cache", "click", async () => { await call("clear_hugo_cache"); toast("Hugo module cache cleared"); });
  on("#clean-public", "click", () => { if (!isRunning(serverState(S.siteId))) openModal("confirm-clean"); else toast("Stop the server before cleaning public/"); });
  on("#confirm-clean-go", "click", async () => { await call("clean_public", { siteId: S.siteId }); closeModal(); toast("public/ cleaned"); });
  on("[data-cfg]", "change", async (e) => {
    const key = (e.currentTarget as HTMLElement).dataset.cfg!;
    const val = (e.currentTarget as HTMLInputElement).value;
    S.configEdits[key] = val;
    const updates: Record<string, string> = {};
    const orig = new Map<string, string>((S.config?.sections ?? []).flatMap((sec: any) => (sec.fields ?? []).map((f: any) => [f.key, String(f.value ?? "")] as [string, string])));
    for (const [k, v] of Object.entries(S.configEdits)) if ((orig.get(k) ?? "") !== v) updates[k] = v;
    if (!Object.keys(updates).length) { S.configDiff = ""; S.configPreview = ""; render(); return; }
    await previewConfig(updates);
  });
  on("[data-config-view]", "click", (e) => { S.configView = (e.currentTarget as HTMLElement).dataset.configView as any; render(); });
  on("#apply-config", "click", () => { void saveConfig(true); });
  on("#cfg-raw", "input", (e) => { S.configRawDraft = (e.target as HTMLTextAreaElement).value; S.configPreview = S.configRawDraft; });
  on("#save-config", "click", () => { void saveConfig(); });
  on("#revert-config", "click", async () => { S.configEdits = {}; await loadConfig(); render(); });
  on("#reveal-site", "click", () => call("reveal_in_finder", { siteId: S.siteId }));
  on("#copy-site-path", "click", () => { navigator.clipboard?.writeText(curSite()?.path ?? ""); toast("Copied"); });
  on("#add-target", "click", () => { S.editingTargetId = null; openModal("target"); });
  on("#sp-save", "click", saveSourcePush);
  on("#sp-enabled", "change", () => { void saveSourcePush(); });
  on("#sp-repo", "change", () => { void saveSourcePush(); });
  on("#sp-branch", "change", () => { void saveSourcePush(); });
  on("#sp-creds", "click", () => openSourceCreds());
  on("#sp-creds-save", "click", () => { S.modal = null; void saveSourcePush(); });
  on("#turn-on-source", "click", () => { void turnOnSourcePush(); });
  on("#toggle-build", "click", () => { S.buildOpen = !S.buildOpen; render(); });
  on("[data-target-menu]", "click", (e) => { const id = (e.currentTarget as HTMLElement).dataset.targetMenu!; S.targetMenuId = S.targetMenuId === id ? null : id; render(); });
  on("#sp-diagnose", "click", diagnoseSourcePush);
  on("#settings-retry-git", "click", async () => { await refreshGit(); render(); });
  on("[data-edit-target]", "click", async (e) => {
    const id = (e.currentTarget as HTMLElement).dataset.editTarget!;
    S.targetMenuId = null; S.editingTargetId = id;
    const t = S.targets.find((x) => x.id === id);
    S.targetCredStatus = t && (t.kind as any)?.kind === "Host"
      ? await call("credential_status", { siteId: S.siteId, targetId: id }).catch(() => null)
      : null;
    openModal("target");
  });
  on("[data-toggle-pause]", "click", async (e) => { S.targetMenuId = null; await toggleTargetPaused((e.currentTarget as HTMLElement).dataset.togglePause!); });
  on("#add-site-path", "input", (e) => {
    const v = (e.target as HTMLInputElement).value;
    if (S.addSiteTimer) clearTimeout(S.addSiteTimer);
    S.addSiteTimer = setTimeout(() => { void diagnoseAddSiteDir(v); }, 500);
  });
  on("[data-publish-target]", "click", async (e) => { const id = (e.currentTarget as HTMLElement).dataset.publishTarget!; await startPublish([id]); });
  on("[data-prepare-target]", "click", async (e) => { S.targetMenuId = null; await doPrepareTarget((e.currentTarget as HTMLElement).dataset.prepareTarget!); });
  on("[data-remove-target]", "click", async (e) => { S.targetMenuId = null; await call("remove_target", { siteId: S.siteId, targetId: (e.currentTarget as HTMLElement).dataset.removeTarget }); S.targets = await call("get_publish_targets", { siteId: S.siteId }); render(); });
  on("#save-build-opts", "click", async () => {
    const b: any = { ...(S.siteSettings?.build ?? {}) };
    document.querySelectorAll("[data-build]").forEach((el) => { b[(el as HTMLElement).dataset.build!] = (el as HTMLInputElement).checked; });
    b.environment = ($("#build-env") as HTMLInputElement).value.trim() || null;
    await call("set_build_options", { siteId: S.siteId, options: b });
    S.siteSettings = await call("get_site_settings", { siteId: S.siteId });
    S.buildOpen = false;
    toast("Build flags saved");
    render();
  });
  on("#toggle-new-theme", "click", () => { S.newThemeOpen = !S.newThemeOpen; render(); });
  on("#create-theme", "click", async () => { await call("new_theme_cmd", { siteId: S.siteId, name: ($("#new-theme-name") as HTMLInputElement).value, includePlaceholder: ($("#theme-placeholder") as HTMLInputElement).checked, setActive: ($("#theme-activate") as HTMLInputElement).checked }); S.newThemeOpen = false; await loadThemes(); render(); });
  on("#preview-with", "change", async (e) => {
    S.previewWithPage = (e.currentTarget as HTMLSelectElement).value;
    if (S.templatePreview && S.selectedTemplate) await showTemplatePreview(); else render();
  });
  on("#close-template-preview", "click", () => { S.templatePreview = null; render(); });
  on("[data-template]", "click", (e) => { S.selectedTemplate = (e.currentTarget as HTMLElement).dataset.template!; void showTemplatePreview(); });
  on("#refresh-history", "click", async () => { await loadHistory(); render(); });
  on("[data-undo-file]", "click", async (e) => { const [op, path] = (e.currentTarget as HTMLElement).dataset.undoFile!.split("|"); await call("undo_file", { siteId: S.siteId, opId: op, path }); await loadHistory(); render(); });
  on("[data-restore-op]", "click", async (e) => { if (confirm("Restore all files in this change?")) { await call("restore_operation", { siteId: S.siteId, opId: (e.currentTarget as HTMLElement).dataset.restoreOp }); await loadHistory(); render(); } });
  on("#run-check", "click", () => runCheck(true));
  on("#open-check", "click", async () => { S.tab = "site"; S.section = "check"; S.check = null; render(); await runCheck(true); });
  on("#open-template-preview", "click", async () => { S.tab = "site"; S.section = "theme"; await loadThemes(); render(); });
  on("#open-reference", "click", async () => { S.reference = await call("reference_search", { query: S.referenceQuery }); openModal("reference"); });
  on("#publish-btn", "click", () => { S.pubMenu = !S.pubMenu; S.addMenu = false; render(); });
  on("[data-pub-all]", "click", () => { S.pubMenu = false; render(); void startPublish(publishTargetIds()); });
  on("[data-pub-target]", "click", (e) => { S.pubMenu = false; render(); void startPublish([(e.currentTarget as HTMLElement).dataset.pubTarget!]); });
  on("#pub-manage", "click", async () => { S.pubMenu = false; S.tab = "site"; S.section = "publishing"; await loadSectionData(); render(); });
  on("#rail-toggle", "click", () => {
    S.railCollapsed = !S.railCollapsed;
    S.addMenu = false;
    if (S.settings) { S.settings.rail_collapsed = S.railCollapsed; call("update_settings", { settings: S.settings }).catch(() => null); }
    render();
  });
  on("#site-search", "input", (e) => {
    const val = (e.target as HTMLInputElement).value;
    S.siteSearch = val;
    render();
    const input = $("#site-search") as HTMLInputElement | null;
    if (input) { input.focus(); input.setSelectionRange(val.length, val.length); }
  });
  on("#add-site-menu", "click", () => { S.addMenu = !S.addMenu; S.pubMenu = false; render(); });
  on("[data-add-kind]", "click", (e) => {
    const kind = (e.currentTarget as HTMLElement).dataset.addKind!;
    S.addMenu = false;
    render();
    if (kind === "watch") openModal("watch-folder"); else openModal("add-site", { focus: kind });
  });
  on("#status-source", "click", async () => { S.tab = "site"; S.section = "publishing"; await loadSectionData(); render(); });
  on("#status-issues", "click", async () => { S.tab = "site"; S.section = "check"; render(); });
  on("[data-close-modal]", "click", (e) => { if (e.target === e.currentTarget || (e.target as HTMLElement).dataset.closeModal) closeModal(); });
  on("[data-set-cat]", "click", (e) => { S.settingsCat = (e.currentTarget as HTMLElement).dataset.setCat!; render(); });
  on("[data-add-tab]", "click", (e) => { S.addSiteTab = (e.currentTarget as HTMLElement).dataset.addTab as any; S.addSiteDiag = null; render(); });
  on("[data-copy-text]", "click", (e) => { const t = (e.currentTarget as HTMLElement).dataset.copyText ?? ""; navigator.clipboard?.writeText(t); toast("Copied"); });
  on("#copy-diagnostics", "click", async () => { const text = await call("copy_diagnostics_cmd"); await navigator.clipboard?.writeText(text); toast("Diagnostics copied"); });
  on("#save-settings", "click", async () => {
    const s = S.settings;
    const chk = (sel: string, cur: boolean) => { const el = $(sel) as HTMLInputElement | null; return el ? el.checked : cur; };
    s.show_menu_bar_icon = chk("#set-menu-bar", !!s.show_menu_bar_icon);
    s.restart_servers_on_open = chk("#set-restart", !!s.restart_servers_on_open);
    s.show_changes_before_publishing = chk("#set-changes", !!s.show_changes_before_publishing);
    const app = $("#set-appearance") as HTMLSelectElement | null;
    if (app) s.appearance = app.value;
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
    const dir = (($("#ns-dir") as HTMLInputElement).value || "").trim().replace(/\/+$/, "");
    const name = dir.split("/").pop() || "";
    const parent = dir.slice(0, Math.max(0, dir.length - name.length)).replace(/\/+$/, "") || "/";
    const res = await call("create_site", { parent, name, starter, configFormat: ($("#ns-format") as HTMLSelectElement).value, gitInit: ($("#ns-git") as HTMLInputElement).checked, starterOptions });
    closeModal(); await refreshSites(); const added = S.sites.find((x) => x.record.path === res?.path) ?? S.sites[S.sites.length - 1];
    if (added) {
      await selectSite(added.record.id);
      try { const d = await call("diagnose_site_dir", { path: res?.path ?? added.record.path }); const errs = (d.findings ?? []).filter((f: any) => f.level === "error"); toast(errs.length ? `Site created — configuration check: ${errs[0].message}` : "Site created — configuration check passed"); } catch { /* toast */ }
    }
  });
  on("#tgt-kind", "change", (e) => {
    const v = (e.target as HTMLSelectElement).value;
    const set = (sel: string, on: boolean) => { const el = $(sel); if (el) el.style.display = on ? "" : "none"; };
    set("#tgt-host", v === "host"); set("#tgt-local", v === "local"); set("#tgt-gh", v === "github"); set("#tgt-external", v === "external");
  });
  on("#tgt-proto", "change", (e) => {
    const p = (e.target as HTMLSelectElement).value;
    const port = $("#tgt-port") as HTMLInputElement | null; if (port) port.value = p === "sftp" ? "22" : "21";
    const set = (sel: string, on: boolean) => { const el = $(sel); if (el) el.style.display = on ? "" : "none"; };
    const auth = ($("#tgt-auth") as HTMLSelectElement | null)?.value === "key";
    set("#tgt-auth-row", p === "sftp"); set("#tgt-pw-row", !(p === "sftp" && auth)); set("#tgt-key-rows", p === "sftp" && auth);
  });
  on("#tgt-auth", "change", (e) => {
    const p = ($("#tgt-proto") as HTMLSelectElement | null)?.value ?? "sftp";
    const key = (e.target as HTMLSelectElement).value === "key" && p === "sftp";
    const set = (sel: string, on: boolean) => { const el = $(sel); if (el) el.style.display = on ? "" : "none"; };
    set("#tgt-pw-row", !key); set("#tgt-key-rows", key);
  });
  on("#gh-strategy", "change", (e) => {
    const v = (e.target as HTMLSelectElement).value;
    const branch = $("#gh-branch") as HTMLInputElement | null;
    const hint = $("#gh-branch-hint");
    if (branch) { if (v === "BuiltSiteBranch" && (branch.value === "main" || !branch.value)) branch.value = "gh-pages"; else if (v === "GitHubActions" && (branch.value === "gh-pages" || !branch.value)) branch.value = "main"; }
    if (hint) hint.textContent = v === "BuiltSiteBranch" ? "Publish branch: the built site is force-pushed to this branch (default gh-pages) and GitHub Pages serves it." : "Source branch: the site source is pushed here and the workflow runs on it (default main).";
  });
  on("#do-add-target", "click", addTargetFromModal);
  on("#do-test-target", "click", testTargetFromModal);
  on("#confirm-publish", "click", () => executePublish(S.publishView?.ids ?? []));
  on("#pub-warnings", "click", () => {
    S.modal = null; S.tab = "site"; S.section = "check"; render();
    window.setTimeout(() => { document.querySelector(".site-pane .finding .sev.warning")?.scrollIntoView({ block: "center" }); }, 50);
  });
  on("#pub-open-check", "click", async () => { S.modal = null; S.tab = "site"; S.section = "check"; render(); await runCheck(false); });
  on("#dismiss-crash", "click", async () => { S.crashReport = null; await call("clear_crash_report_cmd").catch(() => null); closeModal(); });
  on("#open-notif-settings", "click", () => call("open_notification_settings_cmd").catch(() => null));
  on("#publish-all", "click", () => startPublish(publishTargetIds()));
  on("#cancel-publish", "click", async () => { await call("cancel_publish_cmd"); toast("Cancelling publish…"); });
  on("#publish-retry", "click", (e) => { const ids = (e.currentTarget as HTMLElement).dataset.failed!.split(",").filter(Boolean); void startPublish(ids); });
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
  const keepEffectivePort = async () => {
    const d = S.portConflict;
    if (!d) return;
    const opts = { ...(S.siteSettings?.server ?? {}), port: d.actual };
    await call("set_server_options", { siteId: S.siteId, options: opts }).catch(() => null);
    S.siteSettings = await call("get_site_settings", { siteId: S.siteId }).catch(() => S.siteSettings);
    S.portConflict = null;
    toast(`Default port set to ${d.actual}`); render();
  };
  const stopOnConflict = async () => {
    await call("stop_server", { siteId: S.siteId }).catch(() => null);
    if (S.siteId) await refreshServer(S.siteId).catch(() => null);
    S.portConflict = null;
    render();
  };
  on("#port-keep-banner, #port-keep-server", "click", keepEffectivePort);
  on("#port-stop-banner", "click", stopOnConflict);
  on("#port-dismiss", "click", () => { S.portConflict = null; render(); });
  on("[data-log-filter]", "click", async (e) => { S.logsErrorsOnly = (e.currentTarget as HTMLElement).dataset.logFilter === "errors"; await refreshLogs(); renderLogDrawer(); });
  on("#clear-logs", "click", async () => { await call("clear_logs"); await refreshLogs(); renderLogDrawer(); });
  on("#export-logs", "click", async () => { const text = await call("export_logs", { errorsOnly: S.logsErrorsOnly }); await navigator.clipboard?.writeText(text); toast("Log copied"); });
  on("#media-search", "input", (e) => {
    const val = (e.target as HTMLInputElement).value;
    S.mediaSearch = val;
    render();
    const input = $("#media-search") as HTMLInputElement | null;
    if (input) { input.focus(); input.setSelectionRange(val.length, val.length); }
  });
  on("#add-media", "click", () => { void addMediaFiles(); });
  on("#album-menu", "click", () => { S.albumMenu = !S.albumMenu; render(); });
  on("[data-album]", "click", (e) => { S.mediaAlbum = (e.currentTarget as HTMLElement).dataset.album || ""; S.albumMenu = false; reconcileMediaSelection(); render(); });
  on("[data-media-kind]", "click", (e) => { S.mediaKind = (e.currentTarget as HTMLElement).dataset.mediaKind as any; reconcileMediaSelection(); render(); });
  on("[data-media-lightbox]", "click", (e) => openMediaLightbox((e.currentTarget as HTMLElement).dataset.mediaLightbox!));
  on("#md-quicklook", "click", () => S.selectedMedia && quickLookMedia(S.selectedMedia.path));
  on("#md-rename", "click", () => S.selectedMedia && renameMedia(S.selectedMedia.path));
  on("#md-trash", "click", () => S.selectedMedia && trashMedia(S.selectedMedia.path));
  on("#md-move", "click", () => {
    const sm = S.selectedMedia; if (!sm) return;
    const cur = sm.path.split("/").slice(0, -1).join("/");
    const dest = prompt("Move to folder (relative to site root)", cur);
    if (dest !== null) void moveMedia(sm.path, dest);
  });
  on("[data-open-page]", "click", (e) => {
    const path = (e.currentTarget as HTMLElement).dataset.openPage!;
    const pg = S.pages.find((x) => x.path === path);
    if (pg) { S.tab = "pages"; void openPage(pg); }
  });
  on("#new-album", "click", async () => { const name = prompt("Album name"); if (!name) return; const rel = await call("new_album_cmd", { siteId: S.siteId, name }); toast(`Album created: ${rel}`); await loadPages(); await loadMedia(); render(); });
  on("[data-media]", "click", (e) => { if ((e.target as HTMLElement).closest("button")) return; void selectMedia((e.currentTarget as HTMLElement).dataset.media!); });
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
    const page = S.pages.find((p) => p.path === path);
    const section = page?.section ?? "";
    const list = sectionPaths(section);
    const idx = list.indexOf(path);
    const target = idx + dir;
    if (idx < 0 || target < 0 || target >= list.length) return;
    [list[idx], list[target]] = [list[target], list[idx]];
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

function openModal(kind: string, data?: any) {
  if (kind === "add-site") { S.addSiteDiag = null; S.addSiteTab = data?.focus === "new" || data?.focus === "git" ? data.focus : "existing"; }
  if (kind === "settings") S.settingsCat = S.settingsCat || "general";
  S.modal = { kind, data };
  render();
}
function closeModal() { S.modal = null; S.fixPreview = null; render(); }

function targetKindSummary(t: any): string {
  const k: any = t.kind ?? {};
  if (k.kind === "Host") return `${String(k.protocol ?? "").toUpperCase()} · ${k.user ?? ""}@${k.host ?? ""}:${k.port ?? ""} · ${k.remote_path ?? ""}`;
  if (k.kind === "LocalDirectory") return `Local folder · ${k.path ?? ""}`;
  if (k.kind === "GitHubPages") return k.strategy === "BuiltSiteBranch" ? `GitHub Pages · ${k.repo ?? ""} · built site → ${k.branch ?? ""}` : `GitHub Pages · ${k.repo ?? ""} · Actions ← ${k.branch ?? ""}`;
  if (k.kind === "ExternalBuild") return `External build reminder${k.public_url ? " · " + k.public_url : ""}`;
  return String(k.kind ?? "destination");
}

function targetRowHtml(t: any): string {
  const k: any = t.kind ?? {};
  const pill = k.kind === "Host" ? String(k.protocol ?? "ftp").toUpperCase()
    : k.kind === "LocalDirectory" ? "LOCAL FOLDER"
    : k.kind === "GitHubPages" ? "GITHUB PAGES"
    : k.kind === "ExternalBuild" ? "EXTERNAL BUILD" : String(k.kind ?? "");
  const summary = targetKindSummary(t).replace(/^[^·]*·\s*/, "");
  const status = t.paused ? `<span class="pill amber">Paused</span>`
    : t.last_published_at ? `<span class="muted">${t.last_status === "failed" ? "Failed" : "Published"} ${esc(relTime(t.last_published_at))}</span>`
    : `<span class="muted">${t.last_status === "failed" ? "Failed" : "Ready"}</span>`;
  const needsSource = k.kind === "ExternalBuild" && !(S.sourceStatus?.settings?.enabled);
  const menu = S.targetMenuId === t.id ? `<div class="menu row-menu">
      <button data-edit-target="${esc(t.id)}">Edit</button>
      <button data-toggle-pause="${esc(t.id)}">${t.paused ? "Resume" : "Pause"}</button>
      ${k.kind === "GitHubPages" ? `<button data-prepare-target="${esc(t.id)}">Set up Pages</button>` : ""}
      <div class="menu-sep"></div>
      <button data-remove-target="${esc(t.id)}" class="danger-link">Remove</button>
    </div>` : "";
  return `<div class="dest-row">
    <span class="kind-pill">${esc(pill)}</span>
    <div class="dest-body"><div class="dest-name">${esc(t.name || t.id)}</div><div class="dest-sub">${esc(summary)}</div></div>
    <div class="dest-status">${needsSource ? `<span class="warn-text">Requires source push</span> <button class="btn soft small" id="turn-on-source">Turn on</button>` : status}</div>
    <span class="menu-wrap"><button class="icon-btn" data-target-menu="${esc(t.id)}" title="Destination actions">⋯</button>${menu}</span>
  </div>`;
}

function targetFromModal(): any | null {
  const kind = ($("#tgt-kind") as HTMLSelectElement).value;
  const name = ($("#tgt-name") as HTMLInputElement).value.trim() || "production";
  const id = S.editingTargetId ?? `t-${Date.now().toString(36)}`;
  const val = (sel: string) => ($(sel) as HTMLInputElement | null)?.value ?? "";
  const publicOrNull = (v: string) => (v.trim() ? v.trim() : null);
  if (kind === "host") {
    const protocol = ($("#tgt-proto") as HTMLSelectElement).value;
    const auth = protocol === "sftp" ? ($("#tgt-auth") as HTMLSelectElement).value : "password";
    return { id, name, paused: false, kind: {
      kind: "Host", protocol,
      host: val("#tgt-host-name").trim(), port: Number(val("#tgt-port")) || (protocol === "ftp" ? 21 : 22),
      user: val("#tgt-user").trim(), remote_path: val("#tgt-remote").trim(), public_url: publicOrNull(val("#tgt-public")),
      auth, ssh_key_path: auth === "key" ? publicOrNull(val("#tgt-key")) : null,
    } };
  }
  if (kind === "local") {
    return { id, name, paused: false, kind: { kind: "LocalDirectory", path: val("#tgt-local-path").trim(), public_url: publicOrNull(val("#tgt-local-public")) } };
  }
  if (kind === "external") {
    return { id, name, paused: false, kind: { kind: "ExternalBuild", public_url: publicOrNull(val("#tgt-ext-public")) } };
  }
  const repo = val("#gh-repo").trim();
  const strategy = ($("#gh-strategy") as HTMLSelectElement).value;
  const branch = val("#gh-branch").trim() || (strategy === "BuiltSiteBranch" ? "gh-pages" : "main");
  const owner = repo.split("/")[0] ?? "";
  const rname = repo.split("/")[1] ?? "";
  return { id, name, paused: false, kind: {
    kind: "GitHubPages", repo, branch, strategy,
    base_url: val("#gh-baseurl").trim() || `https://${owner}.github.io/${rname === `${owner}.github.io` ? "" : rname + "/"}`,
  } };
}

async function addTargetFromModal() {
  const t = targetFromModal();
  if (!t || !S.siteId) return;
  try {
    if (S.editingTargetId) {
      const old = S.targets.find((x) => x.id === S.editingTargetId);
      t.paused = !!old?.paused;
      await call("update_target", { siteId: S.siteId, target: t });
    } else {
      await call("add_target", { siteId: S.siteId, target: t });
    }
    // Credentials go to the site vault (default) or the Keychain when ticked.
    const useKeychain = !!($("#tgt-keychain") as HTMLInputElement | null)?.checked;
    const kind = ($("#tgt-kind") as HTMLSelectElement).value;
    if (kind === "host") {
      const protocol = ($("#tgt-proto") as HTMLSelectElement).value;
      const auth = protocol === "sftp" ? ($("#tgt-auth") as HTMLSelectElement).value : "password";
      const password = auth === "key" ? null : (($("#tgt-pass") as HTMLInputElement | null)?.value || null);
      const passphrase = auth === "key" ? (($("#tgt-keypass") as HTMLInputElement | null)?.value || null) : null;
      if (password || passphrase) await call("save_target_credentials", { siteId: S.siteId, targetId: t.id, password, passphrase, useKeychain });
    }
  } catch { return; }
  S.targets = await call("get_publish_targets", { siteId: S.siteId });
  S.editingTargetId = null;
  S.modal = null;
  toast("Destination saved");
  render();
}

async function testTargetFromModal() {
  const t = targetFromModal();
  if (!t) return;
  const pw = (($("#tgt-pass") as HTMLInputElement | null)?.value || null);
  try { toast(await call("test_target_connection", { siteId: S.siteId, target: t, password: pw })); } catch { /* toast already shown */ }
}

async function toggleTargetPaused(id: string) {
  if (!S.siteId) return;
  const t = S.targets.find((x) => x.id === id);
  if (!t) return;
  try {
    await call("update_target", { siteId: S.siteId, target: { ...t, paused: !t.paused } });
    S.targets = await call("get_publish_targets", { siteId: S.siteId });
  } catch { /* toast */ }
  render();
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
  const pagePath = S.previewWithPage || S.selected?.path || null;
  const info = await call("template_preview_info", { siteId: S.siteId, layout: S.selectedTemplate, pagePath });
  S.templatePreview = { layout: S.selectedTemplate, info };
  render();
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
  else if (meta && e.shiftKey && e.key.toLowerCase() === "n") { e.preventDefault(); openModal("add-site", { focus: "new" }); }
  else if (meta && e.key === "r" && !e.shiftKey) { e.preventDefault(); startServer(); }
  else if (meta && e.key === ".") { e.preventDefault(); stopServer(); }
  else if (meta && !e.altKey && !e.shiftKey && e.key === "p") { e.preventDefault(); const ids = publishTargetIds(); if (ids.length) void startPublish(ids); }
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
  else if (meta && e.key === "\\") { e.preventDefault(); ($("#rail-toggle") as HTMLElement | null)?.click(); }
  else if (e.key === "Escape" && (S.addMenu || S.pubMenu || S.listMenu || S.albumMenu || S.targetMenuId || S.historyMenu)) { S.addMenu = false; S.pubMenu = false; S.listMenu = null; S.albumMenu = false; S.targetMenuId = null; S.historyMenu = false; render(); }
  else if (e.key === "Escape" && S.portConflict && !S.modal) { S.portConflict = null; render(); }
  else if (e.key === "Escape" && S.modal) closeModal();
}

// ---------- QA tour (HUGOKIT_QA_TOUR="stage;stage;…") ----------
// Drives the very same functions the shell's own buttons call, on a timer, and reports each
// stage through ui_heartbeat. Used by screen-locked capture runs where OS input is unavailable.
function qaBeat(info: string) { void call("ui_heartbeat", { info }).catch(() => null); }
// Occluded WKWebViews suspend DOM timers and defer paint while the JS thread is busy, so a capture
// run launches one stage per process and parks on a never-settling await: the event loop stays idle,
// the painted frame is flushed, and the backend stays responsive for ui_heartbeat.
function qaHold(): Promise<void> { return new Promise<void>(() => { (window as any).__qaHeld = true; }); }
async function runQaStage(stage: string) {
  if (!S.siteId) return;
  const [a, b] = stage.split(":");
  if (a === "content") { S.tab = "pages"; S.modal = null; S.pubMenu = false; render(); }
  else if (a === "inspector") { S.tab = "pages"; S.showInspector = true; S.modal = null; render(); }
  else if (a === "media") { S.tab = "media"; await loadMedia(); render(); }
  else if (a === "media-detail") {
    S.tab = "media"; await loadMedia(); render();
    const first = filteredMedia()[0];
    if (first) {
      S.selectedMedia = first; S.mediaUsage = []; render();
      const used = await call("media_usage", { siteId: S.siteId, path: first.path }).catch(() => []);
      if (Array.isArray(used) && S.selectedMedia?.path === first.path) { S.mediaUsage = used; render(); }
    }
  }
  else if (a === "site") { S.tab = "site"; S.section = b || "config"; S.modal = null; await loadSectionData(); render(); }
  else if (a === "check") { S.tab = "site"; S.section = "check"; S.modal = null; render(); await runCheck(true); }
  else if (a === "settings") { S.modal = { kind: "settings" }; S.settingsCat = b || "general"; await refreshGithub(); await refreshHugo(); await refreshGit(); render(); }
  else if (a === "add-site") { S.modal = { kind: "add-site" }; S.addSiteTab = (b as any) || "existing"; render(); }
  else if (a === "add-site-diag") { S.modal = { kind: "add-site" }; S.addSiteTab = "existing"; S.addSiteDiag = await call("diagnose_site_dir", { path: curSite()?.path ?? "" }).catch(() => null); render(); }
  else if (a === "publish-menu") { S.tab = "pages"; S.modal = null; S.pubMenu = true; render(); }
}
async function startQaTour(spec: string) {
  const stages = spec.split(";").map((s) => s.trim()).filter(Boolean);
  qaBeat("tour start");
  for (const stage of stages) {
    qaBeat(`tour begin ${stage}`);
    try { await runQaStage(stage); } catch { /* keep going */ }
    qaBeat(`tour ${stage}`);
    await qaHold();
  }
  qaBeat("tour done");
}

boot().catch((e) => { const app = $("#app"); if (app) app.innerHTML = `<div class="empty">Failed to start: ${esc(e)}</div>`; call("ui_heartbeat", { info: `boot-failed ${e}` }).catch(() => null); });

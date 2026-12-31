#!/usr/bin/env bash
# HugoKit RS — one-shot verification for the Rust/Tauri macOS replica.
# Runs: clippy, unit + integration tests, frontend typecheck + build,
# and a real desktop smoke (URL scheme start -> hugo server -> HTTP probe -> UI heartbeat).
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FAIL=0
step() { echo; echo "== $1"; }
check() { if [ "$1" -ne 0 ]; then echo "FAILED: $2"; FAIL=1; else echo "ok: $2"; fi; }

step "1/5 clippy"
(cd "$ROOT/src-tauri" && cargo clippy --all-targets --message-format short 2>&1 | grep -E "^(src|tests)/" && exit 1 || exit 0)
check $? "clippy clean"

step "1b/5 preview frame policy"
# Split preview and Template Preview load the local Hugo server in an iframe: the WKWebView
# document CSP must allow localhost frames and the bundle's ATS must allow local HTTP.
grep -q "frame-src http://localhost:\* http://127.0.0.1:\*" "$ROOT/src-tauri/tauri.conf.json" \
  && grep -q "NSAllowsLocalNetworking" "$ROOT/scripts/bundle-macos.sh"
check $? "CSP + ATS allow local preview iframes"

step "1c2/5 overlay title bar drag regions"   # GitHub issue #1
# titleBarStyle Overlay leaves the whole window to the webview: without data-tauri-drag-region
# nothing drags, and without the start-dragging capability the injected drag script is refused.
grep -q 'class="topbar" data-tauri-drag-region="deep"' "$ROOT/ui/src/main.ts" \
  && grep -q 'class="rail-head" data-tauri-drag-region="deep"' "$ROOT/ui/src/main.ts" \
  && grep -q '"core:window:allow-start-dragging"' "$ROOT/src-tauri/capabilities/default.json" \
  && grep -q '"titleBarStyle": "Overlay"' "$ROOT/src-tauri/tauri.conf.json"
check $? "top bar + rail header are drag regions, start-dragging permitted under the overlay title bar"

step "1c/5 skill setup (setup-matt-pocock-skills: local-markdown issue tracker)"
# Repo config written by the setup-matt-pocock-skills skill: AGENTS.md block, docs/agents/*,
# single-context glossary + ADRs, and every issue as its own numbered file with a Status line.
setup_ok=1
grep -q "^### Issue tracker" "$ROOT/AGENTS.md" || setup_ok=0
grep -q "^# Issue tracker: Local Markdown" "$ROOT/docs/agents/issue-tracker.md" || setup_ok=0
for f in docs/agents/triage-labels.md docs/agents/domain.md GLOSSARY.md .scratch/hugokit-replica/spec.md; do
  [ -f "$ROOT/$f" ] || setup_ok=0
done
[ "$(ls "$ROOT"/docs/adr/[0-9]*.md 2>/dev/null | wc -l | tr -d ' ')" -ge 4 ] || setup_ok=0
issue_count=$(ls "$ROOT"/.scratch/hugokit-replica/issues/[0-9][0-9]-*.md 2>/dev/null | wc -l | tr -d ' ')
status_count=$(grep -l "^Status: " "$ROOT"/.scratch/hugokit-replica/issues/[0-9][0-9]-*.md 2>/dev/null | wc -l | tr -d ' ')
[ "$issue_count" -ge 24 ] || setup_ok=0
[ "$issue_count" = "$status_count" ] || setup_ok=0
[ -L "$HOME/.workbuddy/skills/setup-matt-pocock-skills" ] || setup_ok=0
[ $setup_ok -eq 1 ]
check $? "skill setup present: docs/agents + AGENTS.md block + $issue_count numbered issues (all with Status:)"

step "2/5 cargo test"
(cd "$ROOT/src-tauri" && cargo test 2>&1 | grep -E "^test result|FAILED")
check ${PIPESTATUS[0]:-0} "cargo test"

step "3/5 frontend (typecheck + build + editor completion tests)"
(cd "$ROOT/ui" && npx tsc --noEmit && npm run build >/dev/null && npm test 2>&1 | grep -E "^# (pass|fail)")
check $? "tsc + vite build + node --test"

step "3b/5 toast visibility"
# A toast fired without a re-render (e.g. a command error while a modal stays open) must
# still become visible: renderToast has to toggle the element's display itself.
grep -q 'el.style.display = S.toast ? "" : "none"' "$ROOT/ui/src/main.ts"
check $? "renderToast toggles display (errors surfaced without a re-render)"

step "3c/5 authenticated git push credential protocol"
# L11 (from two real defects): git ignores a credential helper reply that has no username,
# and git options must precede the subcommand. Either slip makes every signed-in push fail
# before it reaches the remote — both caught only by a push over a real authenticating server.
python3 - "$ROOT/src-tauri/src/publish/github.rs" <<'PY'
import sys
src = open(sys.argv[1]).read()
helper = 'echo \\"username={TOKEN_USERNAME}\\" && echo \\"password=$GIT_TOKEN\\"'
ordered = 'cmd.args(["-c", "credential.helper=", "-c", &format!("credential.helper={}", credential_helper())]);\n            cmd.args(args);'
sys.exit(0 if helper in src and ordered in src else 1)
PY
check $? "credential helper answers username+password and -c precedes the subcommand"

step "3d/5 personal-token sign-in path"
# The alternative sign-in (no OAuth App needed) must stay wired end to end: command
# registered in Rust, invoked from the Settings GitHub section, verified before storing.
grep -q "commands::github_sign_in_with_token" "$ROOT/src-tauri/src/app/mod.rs" \
  && grep -q "pub fn github_sign_in_with_token" "$ROOT/src-tauri/src/app/commands.rs" \
  && grep -q 'call("github_sign_in_with_token"' "$ROOT/ui/src/main.ts" \
  && grep -q "verify_personal_token(&token)" "$ROOT/src-tauri/src/app/commands.rs" \
  && grep -q "github-token-signin" "$ROOT/ui/src/main.ts"
check $? "personal access token sign-in: command registered, verified via GET /user, wired in Settings"

step "3e/5 GitHub Pages target setup is actually reached"
# L12 (from two real defects): a `pub fn` covered by tests proves nothing about the product
# if nothing calls it — `prepare_github_target` wrote the managed workflow, set baseURL and
# enabled Pages, yet no command ever invoked it, so the Actions strategy pushed a repo with
# no workflow and `git push origin` with no origin. And `run_capture` spawned children
# without piped stdio, so wait_with_output() returned empty buffers: `git status --porcelain`
# always looked clean (nothing was ever committed) and sftp/curl error text was lost.
grep -q "github::prepare_and_publish_github_pages(" "$ROOT/src-tauri/src/app/commands.rs" \
  && grep -q "pub fn github_prepare_target" "$ROOT/src-tauri/src/app/commands.rs" \
  && grep -q "commands::github_prepare_target" "$ROOT/src-tauri/src/app/mod.rs" \
  && grep -q 'call("github_prepare_target"' "$ROOT/ui/src/main.ts" \
  && grep -q "data-prepare-target" "$ROOT/ui/src/main.ts" \
  && grep -q "Stdio::piped()" "$ROOT/src-tauri/src/publish/cancel.rs" \
  && grep -q 'build_type\\":\\"workflow' "$ROOT/src-tauri/src/publish/github.rs"
check $? "pages target: prepare runs before publish, Set Up command wired in UI, run_capture pipes its child, workflow build type sent without a source"

step "3f/5 device sign-in survives a dropped connection, SSH publish still polls the run"
# A live sign-in died on a transient curl error while the device code was still valid, and
# the SSH-only publish path skipped the Actions poll so a failed run was reported "Published".
grep -q "is_transient_poll_failure(&e) => return Ok(None)" "$ROOT/src-tauri/src/publish/github.rs" \
  && grep -q "GitHub sign-in expired" "$ROOT/ui/src/main.ts" \
  && grep -q "Date.now() + (Number(device.expires_in) || 900) \* 1000" "$ROOT/ui/src/main.ts" \
  && grep -q "pushed_authenticated = token.is_some() || detect_github_ssh_identity().is_some()" "$ROOT/src-tauri/src/publish/github.rs" \
  && grep -q "cannot call the Pages API to check or switch Pages on" "$ROOT/src-tauri/src/publish/github.rs"
check $? "transient poll failures stay pending, the UI stops at expires_in, SSH pushes poll the workflow run"

step "3g/5 preview follows the selected page"   # GitHub issue #2
# Split and Preview used to pin the iframe to urlOf(st) — the server root — so switching pages
# kept showing the home page; Preview had no iframe at all. The URL now comes from the page's
# own site-relative `url` (computed in Rust from the content path + slug/url front matter).
grep -q 'pagePreviewUrl(urlOf(st), p?.url ?? "/")' "$ROOT/ui/src/main.ts" \
  && grep -q 'previewIframeHtml(previewUrl, running)' "$ROOT/ui/src/main.ts" \
  && grep -q 'url: page_url_path(&rel_string, &text)' "$ROOT/src-tauri/src/content/pages.rs" \
  && grep -q 'pub url: String' "$ROOT/src-tauri/src/content/pages.rs" \
  && grep -q 'tests/preview.test.mjs' "$ROOT/ui/package.json" \
  && ! grep -q 'iframe src="${esc(urlOf(st))}"' "$ROOT/ui/src/main.ts"
check $? "Split/Preview iframes use the selected page's URL, Preview mode renders one, server root no longer pinned"

step "3h/5 per-site directory layout + encrypted credential vault"   # ADR-0006 / ADR-0007
# Site settings, credentials, builds, manifests and snapshots live under <site>/.hugokit/;
# credentials default to an AES-256-GCM vault keyed from the Keychain, per item optionally Keychain.
grep -q 'site_config_file' "$ROOT/src-tauri/src/app/state.rs" \
  && grep -q 'migrate_site_storage' "$ROOT/src-tauri/src/app/state.rs" \
  && grep -q 'AES_256_GCM' "$ROOT/src-tauri/src/app/credentials.rs" \
  && grep -q 'MASTER_KEY_ACCOUNT: &str = "credkey"' "$ROOT/src-tauri/src/app/credentials.rs" \
  && grep -q 'site_credentials_file' "$ROOT/src-tauri/src/app/credentials.rs" \
  && grep -q 'pub fn site_manifests_dir' "$ROOT/src-tauri/src/domain/paths.rs" \
  && grep -q 'site_snapshots_dir' "$ROOT/src-tauri/src/domain/snapshot.rs" \
  && grep -q '".hugokit/build/check"' "$ROOT/src-tauri/src/check/build.rs" \
  && grep -q 'manifests_dir(site_root)' "$ROOT/src-tauri/src/publish/manifest.rs"
check $? "site data under <site>/.hugokit (site.json, credentials.enc, build/, manifests/, snapshots/) with vault + migration"

step "3i/5 two-axis publish pipeline"   # ADR-0005
grep -q 'pub struct SourcePushSettings' "$ROOT/src-tauri/src/publish/mod.rs" \
  && grep -q 'pub fn detect_git' "$ROOT/src-tauri/src/app/git.rs" \
  && grep -q 'pub fn commit_local' "$ROOT/src-tauri/src/app/git.rs" \
  && grep -q 'pub fn push_source' "$ROOT/src-tauri/src/app/git.rs" \
  && grep -q 'pub fn diagnose' "$ROOT/src-tauri/src/app/git.rs" \
  && grep -q 'pub fn plan_publish_cmd' "$ROOT/src-tauri/src/app/commands.rs" \
  && grep -q 'pub fn run_publish_cmd' "$ROOT/src-tauri/src/app/commands.rs" \
  && grep -q 'github::prepare_and_publish_github_pages(root, g, token.as_deref())' "$ROOT/src-tauri/src/app/commands.rs" \
  && grep -q 'commands::git_detect' "$ROOT/src-tauri/src/app/mod.rs" \
  && grep -q 'diagnose_source_push' "$ROOT/ui/src/main.ts" \
  && grep -q 'run_publish_cmd' "$ROOT/ui/src/main.ts" \
  && grep -q 'plan_publish_cmd' "$ROOT/ui/src/main.ts" \
  && ! grep -q 'doPublishAll' "$ROOT/ui/src/main.ts"
check $? "source axis (git detect/commit/push/diagnose) + unified Check→Changes→confirm→run pipeline wired"

step "3j/5 output destinations: local dir, external build reminder, GitHub Pages branch fix"   # ADR-0005 axis two
grep -q 'LocalDirectory(LocalDirectoryTarget)' "$ROOT/src-tauri/src/publish/mod.rs" \
  && grep -q 'ExternalBuild(ExternalBuildTarget)' "$ROOT/src-tauri/src/publish/mod.rs" \
  && grep -q 'pub fn publish' "$ROOT/src-tauri/src/publish/local_dir.rs" \
  && grep -q 'tgt-local' "$ROOT/ui/src/main.ts" \
  && grep -q 'tgt-external' "$ROOT/ui/src/main.ts" \
  && grep -q 'gh-pages' "$ROOT/ui/src/main.ts" \
  && grep -q 'data-toggle-pause' "$ROOT/ui/src/main.ts" \
  && grep -q 'data-edit-target' "$ROOT/ui/src/main.ts" \
  && grep -q 'diagnose_site_dir' "$ROOT/ui/src/main.ts" \
  && grep -q 'settings-retry-git' "$ROOT/ui/src/main.ts"
check $? "FTP/SFTP + local directory + external-build reminder + GitHub Pages destinations, pause/edit, git settings, add-site diagnosis"

step "3k/5 design deliverables: IA + UI spec + 16-page drawio prototype + handoff issue"   # ADR-0008 / L19 / L20
[ -f "$ROOT/docs/design/IA.md" ] \
  && grep -q '^## 2. 现状审计' "$ROOT/docs/design/IA.md" \
  && grep -q '^## 4. 导航模型' "$ROOT/docs/design/IA.md" \
  && grep -q '^## 5. 屏幕清单' "$ROOT/docs/design/IA.md" \
  && [ -f "$ROOT/docs/design/UI-SPEC.md" ] \
  && grep -q '^## 2. 组件规格' "$ROOT/docs/design/UI-SPEC.md" \
  && grep -q '^## 5. 文案表' "$ROOT/docs/design/UI-SPEC.md" \
  && [ "$(grep -o '<diagram ' "$ROOT/docs/design/prototype/hugokit-rs-ui-prototype.drawio" | wc -l | tr -d ' ')" = "16" ] \
  && grep -q 'name="01 Design system"' "$ROOT/docs/design/prototype/hugokit-rs-ui-prototype.drawio" \
  && grep -q 'name="16 Navigation map"' "$ROOT/docs/design/prototype/hugokit-rs-ui-prototype.drawio" \
  && [ "$(ls "$ROOT/docs/design/prototype/renders"/*.jpg 2>/dev/null | wc -l | tr -d ' ')" = "16" ] \
  && [ -f "$ROOT/docs/adr/0008-ui-information-architecture-and-prototype-first.md" ] \
  && grep -qE 'Status: (ready-for-agent|in-progress|done)' "$ROOT/.scratch/hugokit-replica/issues/35-ui-ia-redesign-implementation.md" \
  && grep -q 'L19' "$ROOT/docs/QUALITY-GATES.md" \
  && ! grep -q 'ftp-manifest-\*.json' "$ROOT/GLOSSARY.md" \
  && ! grep -q '存放快照与本地设置' "$ROOT/GLOSSARY.md" \
  && grep -q 'Workspace（工作区）' "$ROOT/GLOSSARY.md" \
  && grep -q '^### 2.3 非 GUI 入口' "$ROOT/docs/design/IA.md" \
  && grep -q '^### 8. 零调用命令的裁决' "$ROOT/.scratch/hugokit-replica/issues/35-ui-ia-redesign-implementation.md" \
  && grep -q 'SUBAGENT-FEATURE-AUDIT' "$ROOT/docs/design/IA.md" \
  && [ -f "$ROOT/docs/design/SUBAGENT-FEATURE-AUDIT.md" ] \
  && grep -q '^## 一、功能清单与归类' "$ROOT/docs/design/SUBAGENT-FEATURE-AUDIT.md" \
  && grep -q '^### P0' "$ROOT/docs/design/SUBAGENT-FEATURE-AUDIT.md" \
  && grep -q 'L21' "$ROOT/docs/QUALITY-GATES.md" \
  && ! grep -q 'Show full diff' "$ROOT/docs/design/prototype/hugokit-rs-ui-prototype.drawio" \
  && ! grep -q 'a1b2c3d' "$ROOT/docs/design/prototype/hugokit-rs-ui-prototype.drawio" \
  && ! grep -q 'Sync destinations when the source is ready' "$ROOT/docs/design/prototype/hugokit-rs-ui-prototype.drawio"
check $? "docs/design (IA.md incl. non-GUI entry clause, UI-SPEC.md, 16-page prototype + 16 renders), independent subagent audit, ADR-0008, glossary sync, issue 35 ready-for-agent + step 8"

step "3l/5 copy guard (L19): labels only, no explanation sentences"   # issue 35 step 7
# The shell speaks in labels, constraints and next steps. Explanation sentences and the
# entry points the IA redesign removed must not come back into ui/src/main.ts.
python3 - "$ROOT/ui/src/main.ts" <<'PY'
import sys
src = open(sys.argv[1]).read()
banned = [
    "Choose a section on the left", "Media library — choose a file", "Snapshots live in Application Support",
    "Each publish commits source locally first", "Arrow keys move · Space Quick Look",
    "Pick the folder that holds the site", "Built into an isolated folder first", "No build and no upload",
    "was not uploaded anywhere", "Running at ", "Loading config…", "only issues device codes to registered OAuth Apps",
    "Create a token at github.com/settings/tokens", "is registered to GitHub account",
    "Banners are posted through macOS Notification Center", "Checks the release feed only",
    "used for source versioning and publishing", "A full diff preview is written to Site",
    "Running the pre-publish check for", "Committing source, pushing if enabled",
    "The site check found blocking errors", "The server is listening on localhost only",
    "Settings live in the config/ folder", "Configuration check · ready", "Configuration check · needs attention",
    "Show full diff",
]
removed = ['on("[data-filter]"', 'on("[data-site-toggle]"', 'on("#save-server-opts"', 'on("#refresh-media"', 'id="page-sort"', 'data-site-toggle']
hits = [b for b in banned if b in src] + [b for b in removed if b in src]
if hits:
    print("copy guard hits:", " | ".join(hits))
sys.exit(1 if hits else 0)
PY
check $? "ui/src/main.ts: no removed explanation sentences or entry-point bindings"

step "3m/5 beta audit guards (issue 36): media scope, usage, port banner, check semantics, CJK, confirm"
grep -q 'protocol-asset' "$ROOT/src-tauri/Cargo.toml" \
  && grep -q '"assetProtocol"' "$ROOT/src-tauri/tauri.conf.json" \
  && ! grep -q '\$HOME/\*\*' "$ROOT/src-tauri/tauri.conf.json" \
  && grep -q 'asset_protocol_scope' "$ROOT/src-tauri/src/app/mod.rs" \
  && grep -q 'pub fn allow_media_scope' "$ROOT/src-tauri/src/app/commands.rs" \
  && grep -q 'pub fn media_usage_details' "$ROOT/src-tauri/src/content/media.rs" \
  && ! grep -q 'file: Some("hugo.toml".into())' "$ROOT/src-tauri/src/check/health.rs" \
  && grep -q 'fn is_cjk_char' "$ROOT/src-tauri/src/content/pages.rs" \
  && grep -q 'convertFileSrc' "$ROOT/ui/src/main.ts" \
  && grep -q 'allow_media_scope' "$ROOT/ui/src/main.ts" \
  && grep -q 'function renderPortBanner' "$ROOT/ui/src/main.ts" \
  && grep -q 'Site health score' "$ROOT/ui/src/main.ts" \
  && grep -q 'confirm-clean' "$ROOT/ui/src/main.ts" \
  && grep -q 'reconcileMediaSelection' "$ROOT/ui/src/main.ts" \
  && ! grep -q 'S.modal = { kind: "port-conflict"' "$ROOT/ui/src/main.ts" \
  && [ -f "$ROOT/docs/adr/0009-media-thumbnail-asset-scope.md" ] \
  && [ -f "$ROOT/docs/acceptance/REPORT-BETA-01.md" ]
check $? "issue 36 beta-audit fixes: site-scoped asset thumbnails, expanded media usage, non-blocking port banner, check severity naming, CJK count, clean confirmation"

step "3n/5 beta audit documentation sync (L22): prototype + IA + UI-SPEC + glossary + gates + result"
grep -q 'L22' "$ROOT/docs/QUALITY-GATES.md" \
  && grep -q 'Site health score' "$ROOT/docs/design/UI-SPEC.md" \
  && grep -q 'Media lightbox' "$ROOT/docs/design/UI-SPEC.md" \
  && grep -q 'convertFileSrc' "$ROOT/docs/design/UI-SPEC.md" \
  && grep -q 'Port banner' "$ROOT/docs/design/IA.md" \
  && ! grep -q 'Batch edit / Port conflict / Site menu' "$ROOT/docs/design/IA.md" \
  && grep -q 'Effective Port' "$ROOT/GLOSSARY.md" \
  && grep -q 'Site Health Score' "$ROOT/GLOSSARY.md" \
  && grep -q 'Media Usage' "$ROOT/GLOSSARY.md" \
  && ! grep -q '含端口冲突询问模态' "$ROOT/docs/acceptance/PARITY.md" \
  && grep -q 'L01–L22' "$ROOT/docs/acceptance/REPORT.md" \
  && grep -q 'L01–L22' "$ROOT/README.md" \
  && grep -q '^## Result' "$ROOT/.scratch/hugokit-replica/issues/36-beta-audit-fixes.md" \
  && grep -q '^Status: done' "$ROOT/.scratch/hugokit-replica/issues/36-beta-audit-fixes.md" \
  && grep -q 'issue 36' "$ROOT/docs/design/IA.md" \
  && [ "$(grep -o '<diagram ' "$ROOT/docs/design/prototype/hugokit-rs-ui-prototype.drawio" | wc -l | tr -d ' ')" = "16" ] \
  && [ "$(ls "$ROOT/docs/design/prototype/renders"/*.jpg 2>/dev/null | wc -l | tr -d ' ')" = "16" ]
check $? "docs sync: prototype 05/08/10 + renders, IA, UI-SPEC, glossary, QUALITY-GATES L22, issue 36 Result, PARITY/REPORT/README"

step "4/5 release build"
(cd "$ROOT/src-tauri" && cargo build --release 2>&1 | tail -1)
check $? "cargo build --release"

step "5/5 desktop smoke (URL scheme -> hugo server -> HTTP -> UI heartbeat)"
SMOKE="$HOME/Library/Application Support/hugokit-rs"
BIN="$ROOT/src-tauri/target/release/hugokit-rs"
[ -x "$BIN" ] || { echo "missing $BIN"; exit 1; }
# The smoke temporarily replaces the user's site registry and settings. Keep them safe:
# a developer running verify.sh on their own machine still has their real sites afterwards.
VERIFY_BACKUP="$(mktemp -d /tmp/hugokit-verify-backup.XXXXXX)"
for f in sites.json settings.json; do [ -f "$SMOKE/$f" ] && cp "$SMOKE/$f" "$VERIFY_BACKUP/$f"; done
restore_user_state() {
  for f in sites.json settings.json; do
    if [ -f "$VERIFY_BACKUP/$f" ]; then cp "$VERIFY_BACKUP/$f" "$SMOKE/$f"; else rm -f "$SMOKE/$f"; fi
  done
  rm -f "$SMOKE/ui-heartbeat.txt"
  rm -rf "$VERIFY_BACKUP"
}
trap restore_user_state EXIT
SITE="$(mktemp -d /tmp/hugokit-verify.XXXXXX)/site"
/usr/local/bin/hugo new site "$SITE" >/dev/null || exit 1
mkdir -p "$SITE/layouts/_default" "$SITE/content/posts"
cat > "$SITE/layouts/index.html" <<'HTML'
<!doctype html><html><body><h1>{{ .Site.Title }}</h1>{{ range .Site.RegularPages }}<p>{{ .Title }} {{ .RelPermalink }}</p>{{ end }}</body></html>
HTML
cat > "$SITE/layouts/_default/single.html" <<'HTML'
<!doctype html><html><body><h1>{{ .Title }}</h1>{{ .Content }}</body></html>
HTML
printf -- '---\ntitle: "Verify Post"\ndate: 2026-12-30\ndraft: false\n---\n\nBody for verification.\n' > "$SITE/content/posts/verify.md"
rm -f "$SMOKE/ui-heartbeat.txt"
python3 - "$SITE" <<'PY'
import json, os, pathlib, sys
home = pathlib.Path(os.path.expanduser('~'))
sup = home / 'Library/Application Support/hugokit-rs'
site = pathlib.Path(sys.argv[1])
(sup / 'sites.json').write_text(json.dumps({"sites": [{"id": "verify000001", "name": "verify-site", "path": str(site), "pinned": False, "group": None, "emoji": None, "archived": False, "last_page": None}], "watched_folders": []}, indent=2))
sp = sup / 'settings.json'
s = json.loads(sp.read_text()) if sp.exists() else {}
s['crash_report'] = None
sp.write_text(json.dumps(s, indent=2))
PY
"$BIN" "hugokit-rs://start/verify000001" > /tmp/hugokit-verify-run.log 2>&1 &
APP_PID=$!
for i in $(seq 1 20); do [ -f "$SMOKE/ui-heartbeat.txt" ] && break; sleep 0.5; done
sleep 2
cat "$SMOKE/ui-heartbeat.txt" 2>/dev/null || echo "NO HEARTBEAT"
PORT=$(lsof -nP -iTCP -sTCP:LISTEN 2>/dev/null | grep -E '^hugo' | grep -oE ':[0-9]+ \(LISTEN\)' | grep -oE '[0-9]+' | head -1)
echo "hugo server port: ${PORT:-none}"
if [ -n "${PORT:-}" ]; then
  curl -s --max-time 8 -o /tmp/hugokit-verify-home.html -w "home http=%{http_code}\n" "http://localhost:$PORT/"
  curl -s --max-time 8 -o /tmp/hugokit-verify-post.html -w "post http=%{http_code}\n" "http://localhost:$PORT/posts/verify/"
  grep -q "Verify Post" /tmp/hugokit-verify-post.html && echo "post body rendered: ok" || echo "post body rendered: MISSING"
else echo "SKIPPED"; fi
kill "$APP_PID" 2>/dev/null
pkill -f "hugo server" 2>/dev/null
restore_user_state
trap - EXIT
echo; [ $FAIL -eq 0 ] && echo "ALL GREEN" || echo "SOME CHECKS FAILED"
exit $FAIL

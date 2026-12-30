// HugoKit Starter: theme toggle (persisted) + Cmd/Ctrl-K full-text search over /index.json.
(function () {
  "use strict";
  var THEME_KEY = "hugokit-starter-theme";

  function currentTheme() {
    return document.documentElement.dataset.theme || "auto";
  }
  function applyTheme(theme) {
    document.documentElement.dataset.theme = theme;
    try { localStorage.setItem(THEME_KEY, theme); } catch (e) { /* private mode */ }
  }
  var toggle = document.getElementById("theme-toggle");
  if (toggle) {
    toggle.addEventListener("click", function () {
      var dark = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
      var resolved = currentTheme() === "auto" ? (dark ? "dark" : "light") : currentTheme();
      applyTheme(resolved === "dark" ? "light" : "dark");
    });
  }

  var overlay = document.getElementById("search");
  var input = document.getElementById("search-input");
  var list = document.getElementById("search-results");
  if (!overlay || !input || !list) return;
  var index = null;
  var loading = null;
  var active = -1;

  function loadIndex() {
    if (index) return Promise.resolve(index);
    if (!loading) {
      loading = fetch("/index.json").then(function (r) { return r.json(); }).then(function (data) {
        index = Array.isArray(data) ? data : [];
        return index;
      }).catch(function () { index = []; return index; });
    }
    return loading;
  }
  function escapeHtml(s) {
    return String(s || "").replace(/[&<>"']/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c];
    });
  }
  function render(results) {
    active = results.length ? 0 : -1;
    if (!results.length) { list.innerHTML = "<li class=\"s-summary\">No matches.</li>"; return; }
    list.innerHTML = results.map(function (r, i) {
      return "<li" + (i === active ? " class=\"active\"" : "") + "><a href=\"" + escapeHtml(r.permalink) + "\">" + escapeHtml(r.title) + "</a><div class=\"s-summary\">" + escapeHtml(r.summary) + "</div></li>";
    }).join("");
  }
  function search(q) {
    q = q.trim().toLowerCase();
    if (!q) { list.innerHTML = ""; return; }
    var terms = q.split(/\s+/);
    var hits = index.filter(function (r) {
      var hay = (r.title + " " + r.summary + " " + r.content + " " + (r.tags || []).join(" ")).toLowerCase();
      return terms.every(function (t) { return hay.indexOf(t) !== -1; });
    }).slice(0, 20);
    render(hits);
  }
  function open() {
    overlay.hidden = false;
    input.focus();
    input.select();
    loadIndex().then(function () { search(input.value); });
  }
  function close() { overlay.hidden = true; }
  document.getElementById("search-open").addEventListener("click", open);
  overlay.addEventListener("click", function (e) { if (e.target === overlay) close(); });
  input.addEventListener("input", function () { loadIndex().then(function () { search(input.value); }); });
  input.addEventListener("keydown", function (e) {
    var items = list.querySelectorAll("li a");
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (!items.length) return;
      e.preventDefault();
      active = (active + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
      items.forEach(function (a, i) { a.parentElement.classList.toggle("active", i === active); });
      items[active].scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter" && items[active]) {
      e.preventDefault();
      window.location.href = items[active].href;
    }
  });
  document.addEventListener("keydown", function (e) {
    var mod = e.metaKey || e.ctrlKey || e.shiftKey;
    if (e.key === "Escape") close();
    else if ((e.key === "k" && mod) || (e.key === "K")) { e.preventDefault(); open(); }
  });
})();

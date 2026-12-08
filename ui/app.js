const svgPaths = {
  home: '<path d="m3 10 9-7 9 7v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M9 21v-7h6v7"/>',
  puzzle: '<path d="M19 13h2v6a2 2 0 0 1-2 2h-6v-2a2 2 0 1 0-4 0v2H5a2 2 0 0 1-2-2v-6h2a2 2 0 1 0 0-4H3V5a2 2 0 0 1 2-2h4v2a2 2 0 1 0 4 0V3h6a2 2 0 0 1 2 2v4h-2a2 2 0 1 0 0 4Z"/>',
  layers: '<path d="m12 3 9 5-9 5-9-5 9-5Zm-9 9 9 5 9-5M3 16l9 5 9-5"/>',
  terminal: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="m7 9 3 3-3 3m6 0h4"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="m19 13.5 1.6 1.2-1.5 2.6-1.9-.6a6 6 0 0 1-1.6.9l-.4 2h-3l-.4-2a6 6 0 0 1-1.6-.9l-1.9.6-1.5-2.6 1.6-1.2a7 7 0 0 1 0-1.8L6.8 10l1.5-2.6 1.9.6a6 6 0 0 1 1.6-.9l.4-2h3l.4 2a6 6 0 0 1 1.6.9l1.9-.6 1.5 2.6L19 11.7a7 7 0 0 1 0 1.8Z" transform="translate(-1.7 -.1)"/>',
  play: '<path fill="currentColor" stroke="none" d="M7 4.9c0-1 1.1-1.6 2-1.1l11 7.1c.8.5.8 1.7 0 2.2l-11 7.1c-.9.5-2-.1-2-1.1V4.9Z"/>',
  pause: '<path d="M9 5v14m6-14v14" stroke-width="2.5"/>',
  chevron: '<path d="m9 18 6-6-6-6"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>',
  import: '<path d="M12 3v12m-4-4 4 4 4-4M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/>',
  export: '<path d="M12 16V4m-4 4 4-4 4 4M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/>',
  search: '<circle cx="11" cy="11" r="6"/><path d="m16 16 4 4"/>',
  check: '<path d="m5 12 4 4L19 6"/>',
  edit: '<path d="M13 6 18 11M4 20l4-.8L20 7l-3-3L5 16l-1 4Z"/>',
  trash: '<path d="M4 7h16M9 7V4h6v3m3 0-1 13H7L6 7m4 4v5m4-5v5"/>',
  close: '<path d="m6 6 12 12M18 6 6 18"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
  alert: '<circle cx="12" cy="12" r="9"/><path d="M12 8v4m0 4h.01"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M4.93 4.93l1.42 1.42m11.3 11.3 1.42 1.42m0-14.14-1.42 1.42m-11.3 11.3-1.42 1.42"/>',
  moon: '<path d="M20.9 13.35A9 9 0 0 1 10.65 3.1a9 9 0 1 0 10.25 10.25Z"/>',
  refresh: '<path d="M20 11a8 8 0 1 0-2 6m2-11v5h-5"/>',
  game: '<path d="M7.5 7h9a4 4 0 0 1 3.8 3l1.2 4.8a2.5 2.5 0 0 1-4.2 2.4L15 15H9l-2.3 2.2a2.5 2.5 0 0 1-4.2-2.4L3.7 10a4 4 0 0 1 3.8-3Z"/><path d="M8 9v5m-2.5-2.5h5m4.5-1.5h.01m2 3h.01"/>',
  profile: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M8 9h8m-8 6h8M11 7v4m3 2v4"/>',
  archive: '<rect x="3" y="3" width="18" height="5" rx="1"/><path d="M5 8v11a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8m-9 4h4"/>',
  help: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/><path d="m5.6 5.6 4.3 4.3m4.2 4.2 4.3 4.3m0-12.8-4.3 4.3m-4.2 4.2-4.3 4.3"/>',
  spark: '<path d="M12 2c0 6-4 10-10 10 6 0 10 4 10 10 0-6 4-10 10-10-6 0-10-4-10-10Z"/>',
  bell: '<path d="M18 8a6 6 0 1 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9m-8 12a2 2 0 0 0 4 0"/>',
  mail: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m4 7 8 6 8-6"/>',
};
const icon = (name, size = 20) => `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">${svgPaths[name] || ""}</svg>`;
const esc = (value) => String(value ?? "").replace(/[&<>"']/g, (character) => ({
  "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
}[character]));

function recordMockEvent(input) {
  if (window.__TAURI__) void window.__TAURI__.core.invoke("mock_log_event", { input }).catch(() => {});
}

async function api(command, args) {
  try {
    return await window.__TAURI__.core.invoke(command, args);
  } catch (error) {
    recordMockEvent({ kind: "command_failed", command });
    throw error;
  }
}

window.addEventListener("error", (event) => {
  if (event instanceof ErrorEvent) recordMockEvent({ kind: "frontend_error" });
});
window.addEventListener("unhandledrejection", () => recordMockEvent({ kind: "frontend_error" }));

const root = document.querySelector("#app");
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
const animations = new WeakMap();
const sceneVisibility = typeof IntersectionObserver === "function" ? new IntersectionObserver((entries) => {
  for (const entry of entries) entry.target.classList.toggle("scene-offscreen", !entry.isIntersecting);
}) : null;
const pages = {
  home: ["Home", "home"],
  mods: ["Mods", "puzzle"],
  profiles: ["Profiles", "profile"],
  studio: ["Mod Studio", "edit"],
  logs: ["Log", "terminal"],
  settings: ["Settings", "settings"],
  farm: ["Farm profile", "profile"],
};
const modSections = { library: ["Library", "puzzle"], browse: ["Browse mods", "search"], packs: ["Modpacks", "layers"] };
const state = {
  data: null, page: launcherPreferences.get("startPage"), modsSection: "library", search: "", filter: "all", status: { phase: "idle" }, log: "",
  draft: null, pathDraft: null, confirm: null, busy: false, toast: null,
  listen: null, logTimer: null, logRequest: 0,
  supportNotice: launcherPreferences.get("startupReminder") ? "startup" : null,
};
const catalog = () => state.data.catalog;
const active = () => catalog().profiles.find((item) => item.key === catalog().active);
const currentView = () => state.page === "mods" ? state.modsSection : state.page;
const isRunning = () => ["starting", "running"].includes(state.status.phase);
const runtimeName = (runtime) => ({ smapi: "SMAPI", juniboot: "Juniboot", compatible: "Juniboot compatibility" })[runtime];
const acceptsPackage = (runtime, kind) => runtime === kind || runtime === "compatible";
const countMods = (size) => `${size} ${size === 1 ? "mod" : "mods"}`;
const motionReduced = () => reducedMotion.matches || launcherPreferences.get("motion") === "reduced";
const button = (label, image, action, extra = "", variant = "") =>
  `<button type="button" class="button ${variant}" data-action="${action}" ${extra}>${image ? icon(image, 17) : ""}<span>${label}</span></button>`;
const iconButton = (label, image, action, extra = "") =>
  `<button type="button" class="icon-button" data-action="${action}" aria-label="${label}" title="${label}" ${extra}>${icon(image, 18)}</button>`;

function motion(element, keyframes, duration, delay = 0) {
  if (!element) return;
  animations.get(element)?.cancel();
  if (motionReduced() || !element.animate) return;
  const animation = element.animate(keyframes, {
    duration, delay, easing: "cubic-bezier(.22,.75,.22,1)", fill: "backwards",
  });
  animations.set(element, animation);
  return animation;
}

function enterPage(sectionOnly = false) {
  const content = root.querySelector(sectionOnly ? ".mods-panel" : ".content");
  if (state.page === "farm") {
    enterFarmProfile(content);
    return;
  }
  motion(content, [
    { opacity: .65, transform: "translateY(7px)" }, { opacity: 1, transform: "translateY(0)" },
  ], sectionOnly ? 200 : 245);
  motion(root.querySelector(".launch-art"), [
    { opacity: .66, transform: "scale(1.045)" }, { opacity: 1, transform: "scale(1)" },
  ], 640);
  motion(root.querySelector(".launch-copy"), [
    { opacity: .7, transform: "translateY(11px)" }, { opacity: 1, transform: "translateY(0)" },
  ], 340, 35);
  const cards = content.querySelectorAll(".source-card, .profile-row");
  Array.from(cards).slice(0, 4).forEach((card, index) => {
    motion(card, [{ opacity: .6, transform: "translateY(8px)" }, { opacity: 1, transform: "translateY(0)" }], 240, index * 36);
  });
}

function syncAppearance() {
  const dark = appearance.resolved === "dark";
  const toggle = root.querySelector("#theme-toggle");
  if (toggle) {
    const label = dark ? "Switch to light theme" : "Switch to dark theme";
    toggle.setAttribute("aria-label", label);
    toggle.title = label;
    toggle.innerHTML = icon(dark ? "sun" : "moon", 18);
  }
  const select = root.querySelector("#theme-preference");
  if (select) select.value = appearance.preference;
}

function applyAppearance() {
  syncAppearance();
  const theme = appearance.preference === "system" ? null : appearance.preference;
  if (window.__TAURI__) void api("set_appearance", { theme }).catch(() => {});
}

document.addEventListener("juniboot:theme", applyAppearance);

function mount() {
  root.innerHTML = `
    <div class="shell">
      <aside class="sidebar">
        <button type="button" class="brand" data-action="navigate" data-page="home" aria-label="Juniboot home">
          <img src="assets/mark.png" width="30" height="30" alt=""><span>Juniboot</span>
        </button>
        <nav aria-label="Juniboot navigation">
          <div class="nav-block">${["home", "mods", "profiles", "studio"].map(navItem).join("")}</div>
          <div class="nav-block secondary">${["logs", "settings"].map(navItem).join("")}</div>
        </nav>
        <div class="sidebar-foot">
          <button type="button" class="nav-item sidebar-profile" id="sidebar-farm-profile"
            data-action="navigate" data-page="farm" aria-label="Farm profile" title="Farm profile">${farmSidebarIdentity()}</button>
          <span class="version">Juniboot 0.6.2</span>
        </div>
      </aside>
      <main>
        <header class="topbar">
          <span class="page-title"></span>
          <div class="topbar-actions">
            <button type="button" class="system-status" id="system-status" data-action="navigate" data-page="settings" aria-live="polite"></button>
            <button type="button" class="icon-button theme-toggle" id="theme-toggle" data-action="toggle-theme"></button>
          </div>
          <div class="support-notice" id="support-notice" hidden>
            <p id="support-message" role="status"></p>
            <div class="actions">
              ${button("Support on Patreon", "", "open-patreon", 'id="notice-patreon" hidden', "primary")}
              ${button("Get support", "", "open-support", "", "quiet")}
              ${iconButton("Dismiss support reminder", "close", "dismiss-support")}
            </div>
          </div>
        </header>
        <div class="content"></div>
      </main>
    </div>
    <dialog id="studio-create-dialog" aria-labelledby="studio-create-heading"></dialog>
    <dialog id="profile-dialog" aria-labelledby="profile-heading"></dialog>
    <dialog id="confirm-dialog" aria-labelledby="confirm-heading"></dialog>
    <dialog id="nexus-dialog" aria-labelledby="nexus-heading"></dialog>
    <dialog id="nexus-files-dialog" aria-labelledby="nexus-files-heading"></dialog>
    <dialog id="nexus-account-dialog" aria-labelledby="nexus-account-heading"></dialog>
    <dialog id="nexus-ticket-dialog" aria-labelledby="nexus-ticket-heading"></dialog>
    <dialog id="support-dialog" aria-labelledby="support-heading"></dialog>
    <div id="toast" class="toast" role="status" aria-live="polite" hidden></div>`;
}

function render() {
  if (!state.data) return;
  if (!root.querySelector("main")) mount();
  const main = root.querySelector("main");
  main.dataset.page = state.page;
  const content = main.querySelector(".content");
  const previousScroll = main.scrollTop;
  const focused = content.contains(document.activeElement) ? document.activeElement : null;
  const range = focused?.matches("#mod-search, #nexus-search, #game-path, #studio-editor")
    ? [focused.selectionStart, focused.selectionEnd, focused.selectionDirection] : null;
  for (const item of root.querySelectorAll(".nav-item")) {
    if (item.dataset.page === state.page) item.setAttribute("aria-current", "page");
    else item.removeAttribute("aria-current");
  }
  main.querySelector(".page-title").textContent = pages[state.page][0];
  content.innerHTML = views[state.page]();
  sceneVisibility?.disconnect();
  const scene = content.querySelector(".launch-art");
  if (scene) sceneVisibility?.observe(scene);
  syncSceneVisibility();
  main.scrollTop = previousScroll;
  const replacement = focused?.id && document.getElementById(focused.id);
  if (replacement) {
    replacement.focus({ preventScroll: true });
    if (range) {
      replacement.setSelectionRange(...range);
      replacement.scrollTop = focused.scrollTop;
      replacement.scrollLeft = focused.scrollLeft;
    }
  }
  syncStatus();
  syncSupportNotice();
  syncAppearance();
  loadFarmProfile();
  loadFarmScene();
}

function navItem(key) {
  const [label, graphic] = pages[key];
  return `<button type="button" class="nav-item" data-action="navigate" data-page="${key}" aria-label="${label}" title="${label}">${icon(graphic, 19)}<span>${label}</span></button>`;
}

function pageHeading(title, actions = "", description = "") {
  return `<div class="page-heading"><div><h1 tabindex="-1">${title}</h1>${description ? `<p>${description}</p>` : ""}</div>${actions ? `<div class="actions">${actions}</div>` : ""}</div>`;
}

function profileSelect() {
  return `<div class="select-field"><select id="launch-profile" class="field" data-choice="profile">
    <option value="" ${!catalog().active ? "selected" : ""}>Vanilla</option>
    ${catalog().profiles.map((profile) => `<option value="${profile.key}" ${profile.key === catalog().active ? "selected" : ""}>${esc(profile.name)}</option>`).join("")}
  </select>${icon("down", 15)}</div>`;
}

function dashboard() {
  return `
    <section class="launch-section" aria-labelledby="game-title">
      <div class="launch-art" aria-hidden="true">
        <div class="launch-scene">
          <div class="launch-details">
            <div class="launch-water"></div>
            <div class="launch-lights"></div>
            <div class="launch-smoke"><i></i><i></i><i></i></div>
            <div class="launch-fireflies"><i></i><i></i><i></i><i></i><i></i><i></i></div>
          </div>
        </div>
      </div>
      ${iconButton("Pause background animation", "pause", "toggle-scene", 'id="scene-toggle"')}
      <div class="launch-copy">
        <h1 id="game-title" tabindex="-1">Stardew Valley</h1>
        <div class="launch-controls">
          <div class="launch-profile">
            <label for="launch-profile">Launch profile</label>
            ${profileSelect()}
          </div>
          ${button("Play", "play", "play", 'id="play-button"', "primary play-button")}
        </div>
      </div>
    </section>
    ${active() && active().runtime !== "smapi" ? '<p class="control-hint"><kbd>F8</kbd> Juniboot Control in game</p>' : ""}
    <div id="launch-banner" class="launch-banner" aria-live="polite" hidden></div>
    <div class="home-actions" aria-label="Find mods">
      ${button("Browse mods", "search", "navigate", 'data-page="mods" data-section="browse"')}
      ${button("Get a modpack", "layers", "navigate", 'data-page="mods" data-section="packs"')}
    </div>
    <section class="recent">
      <div class="section-head"><h2>Launch profiles</h2>${button("Manage profiles", "chevron", "navigate", 'data-page="profiles"', "quiet")}</div>
      ${profileList(catalog().profiles.slice(0, 4), true)}
    </section>`;
}

function profileRow(profile, compact) {
  const selected = profile.key === catalog().active;
  const key = `data-key="${profile.key}"`;
  return `<li class="profile-row ${selected ? "active-profile" : ""}">
    <div class="profile-identity"><span class="profile-mark">${icon("profile", 19)}</span><div class="profile-title"><h3>${esc(profile.name)}</h3>${profile.description ? `<p>${esc(profile.description)}</p>` : ""}</div></div>
    <div class="profile-meta"><span>${runtimeName(profile.runtime)}</span><span>${countMods(profile.enabled.length)}</span></div>
    <div class="profile-actions">
      ${selected ? `<span class="selection">${icon("check", 15)} Selected</span>` : button("Select", "", "select-profile", `${key} aria-label="Select profile ${esc(profile.name)}"`, "quiet")}
      ${iconButton("Edit profile", "edit", "edit-profile", key)}
      ${compact ? "" : iconButton("Export as modpack", "export", "export-pack", key) + iconButton("Delete profile", "trash", "confirm-profile", key)}
    </div>
  </li>`;
}

function profileList(profiles, compact = false) {
  return profiles.length
    ? `<ul class="profile-list">${profiles.map((profile) => profileRow(profile, compact)).join("")}</ul>`
    : `<div class="panel profile-empty">${empty("No launch profiles yet", "Create a profile to play with mods, or install a modpack to get a ready-to-play setup.")}${compact ? button("New profile", "plus", "edit-profile", "", "quiet") : ""}</div>`;
}

function profilesPage() {
  return `
    ${pageHeading("Launch profiles", button("New profile", "plus", "edit-profile", "", "primary"),
      "Choose the loader, enabled mods, and save settings for each playthrough.")}
    ${profileList(catalog().profiles)}`;
}

function modsPage() {
  const sectionViews = { library: modLibrary, browse: nexusCatalog, packs: modpacksView };
  return `
    ${pageHeading("Mods")}
    <nav class="mods-nav" aria-label="Mods sections">
      ${Object.entries(modSections).map(([key, [label, graphic]]) => button(label, graphic, "navigate",
    `id="mods-section-${key}" data-page="mods" data-section="${key}" aria-current="${state.modsSection === key ? "true" : "false"}"`, "mods-tab")).join("")}
    </nav>
    <div class="mods-panel">${sectionViews[state.modsSection]()}</div>`;
}

function modpacksView() {
  return `
    <section aria-labelledby="modpacks-heading">
      <div class="modpacks-intro"><h2 id="modpacks-heading">Install a modpack</h2>
        <p>Install a whole set of mods together. Juniboot creates a launch profile with the included mods already enabled.</p></div>
      <div class="modpack-sources">
        <article class="source-card collection-card">
          <span class="source-icon">${icon("layers", 24)}</span>
          <div><h3>Nexus collection</h3><p>Paste a Stardew Valley collection link to download its required files in one go. Requires Nexus Mods Premium.</p></div>
          <div class="actions">${button("Download collection", "import", "open-nexus", 'data-collection="true"', "primary")}
            ${button("Browse collections", "chevron", "nexus-open", 'data-section="collections"', "quiet")}</div>
        </article>
        <article class="source-card">
          <span class="source-icon">${icon("archive", 24)}</span>
          <div><h3>Modpack archive</h3><p>Open a shared Juniboot pack or a ZIP or 7z archive containing multiple mods.</p></div>
          <div class="actions">${button("Import modpack", "import", "import", 'data-kind="pack"')}</div>
        </article>
      </div>
    </section>`;
}

function modLibrary() {
  const profile = active();
  return `
    <div class="section-head mods-toolbar"><h2>Installed mods</h2><div class="actions">
      ${button("Import folder", "folder", "import", 'data-kind="folder"')}
      ${button("Import archive", "import", "import", 'data-kind="zip"')}
    </div></div>
    <section class="panel library" aria-label="Installed mods">
      <div class="library-controls">
        <label class="search-field">${icon("search", 19)}<input id="mod-search" type="search" aria-label="Search mods" placeholder="Search mods…" value="${esc(state.search)}"></label>
        <div class="select-field"><select class="field" aria-label="Loader" data-choice="filter">${[["all", "All loaders"], ["juniboot", "Juniboot"], ["smapi", "SMAPI"]].map(([value, name]) => `<option value="${value}" ${state.filter === value ? "selected" : ""}>${name}</option>`).join("")}</select>${icon("down", 15)}</div>
      </div>
      <div class="library-context"><span>${icon("profile", 17)} ${profile ? `Active profile <strong>${esc(profile.name)}</strong>` : "Vanilla profile selected"}</span>${profile ? button("Edit profile", "edit", "edit-profile", `data-key="${profile.key}"`, "quiet") : button("Choose profile", "chevron", "navigate", 'data-page="profiles"', "quiet")}</div>
      <div class="library-context nexus-library-updates">${button("Check for updates", "refresh", "nexus-check-updates", "", "quiet")}
        <span id="nexus-update-status" role="status">${nexusUpdateStatus()}</span></div>
      <div id="mods-list">${modRows()}</div>
    </section>`;
}

function modRows() {
  const profile = active();
  const query = state.search.trim().toLocaleLowerCase("en");
  const available = catalog().mods.filter((item) =>
    (state.filter === "all" || state.filter === item.runtime) &&
    [item.name, item.id, item.author].some((value) => value.toLocaleLowerCase("en").includes(query)));
  if (!available.length) {
    return empty(catalog().mods.length ? "No matching mods" : "No mods in your library",
      catalog().mods.length ? "Try a different search or filter." : "Import a mod or find one under Browse mods.");
  }
  return available.map((item) => {
    const checked = profile?.enabled.includes(item.key);
    const compatible = acceptsPackage(profile?.runtime, item.runtime);
    const update = nexusUpdates.report?.items.find((offer) => offer.key === item.key);
    return `<div class="mod-row">
      <div class="mod-text"><strong>${esc(item.name)}</strong><small>${esc(item.version)}${item.author ? ` · ${esc(item.author)}` : ""}</small>${item.description ? `<p>${esc(item.description)}</p>` : ""}
        ${update ? button(`Update to ${esc(update.version)}`, "refresh", "nexus-update", `id="nexus-update-${item.key}" data-key="${item.key}"`, "quiet mod-update") : ""}</div>
      <span class="runtime">${runtimeName(item.runtime)}</span>
      <label class="switch" title="${compatible ? "Enable in the active profile" : "Select a profile that uses this loader"}">
        <input type="checkbox" id="mod-${item.key}" data-choice="toggle-mod" data-key="${item.key}" aria-label="Enable ${esc(item.name)}" ${checked ? "checked" : ""} ${compatible ? "" : "disabled"}><span></span>
      </label>
      ${iconButton("Remove mod from library", "trash", "confirm-mod", `data-key="${item.key}"`)}
    </div>`;
  }).join("");
}

function empty(title, description) {
  return `<div class="empty"><h3>${title}</h3><p>${description}</p></div>`;
}

function settingHeader(id, title, graphic) {
  return `<div class="setting-title"><span class="setting-icon">${icon(graphic, 18)}</span><h2 id="${id}">${title}</h2></div>`;
}

function settingSelect(name, title, choices, description = "") {
  const theme = name === "theme";
  const value = theme ? appearance.preference : launcherPreferences.get(name);
  const id = theme ? "theme-preference" : `preference-${name}`;
  return `<div class="setting-row">
    <div><label for="${id}">${title}</label>${description ? `<small id="${id}-help">${description}</small>` : ""}</div>
    <div class="select-field">
      <select class="field" id="${id}" ${theme ? 'data-choice="theme"' : `data-preference="${name}"`} ${description ? `aria-describedby="${id}-help"` : ""}>
        ${choices.map(([key, label]) => `<option value="${key}" ${key === value ? "selected" : ""}>${label}</option>`).join("")}
      </select>${icon("down", 15)}
    </div>
  </div>`;
}

function settingToggle(name, title, description) {
  const id = `preference-${name}`;
  return `<div class="setting-row">
    <div><label for="${id}">${title}</label><small id="${id}-help">${description}</small></div>
    <div class="switch">
      <input type="checkbox" id="${id}" data-preference="${name}" aria-describedby="${id}-help" ${launcherPreferences.get(name) ? "checked" : ""}><span></span>
    </div>
  </div>`;
}

function settingsPage() {
  return `
    ${pageHeading("Settings")}
    <div class="settings-grid">
      ${accountSettings()}
      ${farmProfilePanel()}
      <section class="panel settings-panel" aria-labelledby="appearance-heading">
        ${settingHeader("appearance-heading", "Appearance", "sun")}
        ${settingSelect("theme", "Theme", [["system", "System"], ["light", "Light"], ["dark", "Dark"]])}
        ${settingSelect("motion", "Interface motion", [["system", "System"], ["reduced", "Reduced"]], "Reduce transitions and background motion.")}
        ${settingToggle("scenePaused", "Pause the Home landscape", "Keep the picture still while using the launcher.")}
      </section>
      <section class="panel settings-panel" aria-labelledby="startup-heading">
        ${settingHeader("startup-heading", "Startup", "spark")}
        ${settingSelect("startPage", "Open on startup", [["home", "Home"], ["mods", "Mods"], ["profiles", "Profiles"], ["logs", "Launch log"]])}
        ${settingToggle("startupIntro", "Startup animation", "Show the Juniboot intro when motion is enabled.")}
      </section>
      <section class="panel settings-panel" aria-labelledby="profile-defaults-heading">
        ${settingHeader("profile-defaults-heading", "Mods & profiles", "puzzle")}
        ${settingToggle("autoNexusUpdates", "Check for mod updates", "Check linked Nexus mods at startup and while Juniboot is open.")}
        ${settingSelect("defaultLoader", "Loader for new profiles", [["juniboot", "Juniboot"], ["compatible", "Juniboot compatibility"], ["smapi", "SMAPI (bundled)"]])}
        ${state.data.isolationSupported ? settingToggle("separateSaves", "Separate saves for new profiles", "Start new profiles with their own save folder.") : ""}
      </section>
      <section class="panel settings-panel" aria-labelledby="reminders-heading">
        ${settingHeader("reminders-heading", "Support reminders", "bell")}
        ${settingToggle("startupReminder", "When Juniboot opens", "Show the support reminder when you open the launcher.")}
        ${settingToggle("gameReminder", "After closing Stardew Valley", "Show the support reminder when you return from the game.")}
      </section>
      <section class="panel settings-panel" aria-labelledby="install-heading">
        ${settingHeader("install-heading", "Stardew Valley", "game")}
        ${!state.data.install ? '<p class="setting-copy">Juniboot searches your Steam libraries. For other installations, select the game folder below.</p>' : ""}
        <form id="install-form">
          <label for="game-path">Game folder</label>
          <div class="path-field"><input id="game-path" class="field" required value="${esc(state.pathDraft ?? catalog().gameDir ?? "")}" placeholder="/path/to/Stardew Valley" autocomplete="off">
          ${iconButton("Choose game folder", "folder", "choose-game")}</div>
          <div class="actions">
            <button type="submit" class="button primary">${icon("check", 17)}<span>Save path</span></button>
            ${button("Detect game", "search", "detect-game")}
            ${state.data.install ? button("Open game folder", "folder", "open-directory", 'data-target="game"', "quiet") : ""}
          </div>
        </form>
      </section>
      <section class="panel settings-panel" aria-labelledby="data-heading">
        ${settingHeader("data-heading", "Data & support", "folder")}
        <code class="filepath">${esc(state.data.dataDir)}</code>
        <div class="actions">
          ${button("Open data folder", "folder", "open-directory", 'data-target="data"')}
          ${button("Open logs", "terminal", "open-directory", 'data-target="logs"', "quiet")}
        </div>
        <div class="actions settings-support">
          ${button("Get support", "help", "open-support", 'id="settings-support"')}
          ${state.data.patreonAvailable ? button("Support on Patreon", "", "open-patreon", "", "quiet") : ""}
        </div>
      </section>
    </div>`;
}

function logsPage() {
  return `
    ${pageHeading("Launch log",
      button("Copy", "copy", "copy-log", state.log ? "" : "disabled") +
      button("Open folder", "folder", "open-directory", 'data-target="logs"'))}
    <section class="panel log-panel">
      <div class="log-head"><span>${icon("terminal", 18)} latest.log</span>${iconButton("Refresh log", "refresh", "refresh-log")}</div>
      <pre id="log-body" tabindex="0">${esc(state.log || "Launch the game to see its log here.")}</pre>
    </section>`;
}

const views = {
  home: dashboard, mods: modsPage, profiles: profilesPage, studio: studio.view, logs: logsPage, settings: settingsPage,
  farm: () => farmProfilePanel(false),
};

function syncStatus() {
  const status = document.querySelector("#system-status");
  if (!status) return;
  for (const renderFarm of document.querySelectorAll('[data-action="farm-render"]')) {
    renderFarm.disabled = isRunning();
  }
  let label = state.data.install ? "Game found" : "Game not found";
  let graphic = state.data.install ? "check" : "search";
  const phase = state.status.phase;
  if (isRunning()) {
    graphic = "game";
    label = phase === "starting" ? "Preparing game" : "Game running";
  } else if (phase === "error") {
    graphic = "alert";
    label = "Launch failed";
  }
  if (status.dataset.label !== label) {
    status.innerHTML = `${icon(graphic, 16)}<span>${label}</span>`;
    status.dataset.label = label;
    motion(status.querySelector("svg"), [{ opacity: .45, transform: "scale(.8)" }, { opacity: 1, transform: "scale(1)" }], 175);
  }
  status.dataset.page = isRunning() || phase === "error" ? "logs" : "settings";
  const play = document.querySelector("#play-button");
  if (play) {
    play.dataset.phase = phase;
    play.setAttribute("aria-disabled", String(isRunning()));
    play.querySelector("span").textContent = phase === "running" ? "Game running" : phase === "starting" ? "Starting…" : "Play";
  }
  if (state.page === "studio") studio.syncStatus();
  const banner = document.querySelector("#launch-banner");
  if (banner) {
    const error = phase === "error";
    const message = error ? state.status.message : !state.data.install && !isRunning()
      ? "Select the game folder or search Steam again." : "";
    banner.hidden = !message;
    if (message && banner.dataset.message !== message) {
      banner.dataset.message = message;
      banner.classList.toggle("error", error);
      banner.innerHTML = `${icon(error ? "alert" : "folder", 19)}<span>${esc(message)}</span>${error
        ? button("Log", "chevron", "navigate", 'data-page="logs"', "quiet")
        : button("Edit", "chevron", "navigate", 'data-page="settings"', "quiet")}`;
      motion(banner, [{ opacity: .5, transform: "translateY(3px)" }, { opacity: 1, transform: "translateY(0)" }], 210);
    }
  }
}

function toast(message, error = false) {
  const node = document.querySelector("#toast");
  if (!node) return;
  clearTimeout(state.toast);
  node.hidden = false;
  node.classList.toggle("error", error);
  node.innerHTML = `${icon(error ? "alert" : "check", 19)}<span>${esc(message)}</span>`;
  motion(node, [{ opacity: 0, transform: "translateY(7px)" }, { opacity: 1, transform: "translateY(0)" }], 210);
  state.toast = setTimeout(() => {
    const dismiss = motion(node, [{ opacity: 1 }, { opacity: 0, transform: "translateY(4px)" }], 160);
    if (dismiss) dismiss.finished.then(() => { node.hidden = true; }, () => {});
    else node.hidden = true;
  }, error ? 6500 : 3500);
}

function syncSupportNotice() {
  const notice = document.querySelector("#support-notice");
  if (!notice) return;
  if (!state.supportNotice) {
    if (notice.hidden || notice.inert) return;
    if (notice.contains(document.activeElement)) root.querySelector("#theme-toggle")?.focus({ preventScroll: true });
    const height = notice.getBoundingClientRect().height;
    const { opacity, paddingTop, paddingBottom, borderTopWidth } = getComputedStyle(notice);
    notice.inert = true;
    const close = motion(notice, [
      { height: `${height}px`, opacity, paddingTop, paddingBottom, borderTopWidth },
      { height: "0px", opacity: 0, paddingTop: "0px", paddingBottom: "0px", borderTopWidth: "0px" },
    ], 220);
    if (close) void close.finished.then(() => { if (!state.supportNotice) notice.hidden = true; }, () => {});
    else notice.hidden = true;
    return;
  }
  const appearing = notice.hidden || notice.inert;
  notice.hidden = false;
  notice.inert = false;
  const hasPatreon = Boolean(state.data?.patreonAvailable);
  const message = hasPatreon ? "Help support Juniboot’s development." : "Need help with Juniboot?";
  const text = `${state.supportNotice === "game" ? "Thanks for playing. " : ""}${message}`;
  const label = notice.querySelector("#support-message");
  if (label.textContent !== text) label.textContent = text;
  notice.querySelector("#notice-patreon").hidden = !hasPatreon;
  if (appearing) motion(notice, [{ opacity: .4, transform: "translateY(-4px)" }, { opacity: 1, transform: "translateY(0)" }], 240);
}

function showSupportNotice(reason) {
  if (reason === "startup" && !launcherPreferences.get("startupReminder")) return;
  if (reason === "game" && !launcherPreferences.get("gameReminder")) return;
  state.supportNotice = reason;
  syncSupportNotice();
}

function supportHeading(title, description, graphic) {
  return `<div class="support-hero">
    <span class="support-icon">${icon(graphic, 24)}</span>
    <h2 tabindex="-1" id="support-heading">${title}</h2><p>${description}</p>
    ${iconButton("Close support", "close", "close-dialog")}
  </div>`;
}

function openSupport() {
  const dialog = document.querySelector("#support-dialog");
  if (dialog.open) return;
  dialog.innerHTML = `<form id="support-form">
    ${supportHeading("Get support", "Describe what happened and include the steps that led to it.", "help")}
    <div class="dialog-body support-body">
      <div class="support-fields">
        <div><label for="support-category">Topic</label><div class="select-field">
          <select class="field" id="support-category" name="category">
            <option value="launcher">Launcher</option><option value="game">Game</option>
            <option value="mods">Mods or modpacks</option><option value="other">Other</option>
          </select>${icon("down", 15)}</div></div>
        <div><label for="support-email">Reply email</label>
          <input class="field" id="support-email" name="email" type="email" autocomplete="email" maxlength="254" required></div>
      </div>
      <label for="support-text">What happened?</label>
      <textarea class="field" id="support-text" name="message" rows="4" required maxlength="2000" placeholder="Include the mod name or error message if you have it."></textarea>
      <div class="support-delivery">
        ${state.data.remoteSupportAvailable ? `<label class="check-item"><input type="checkbox" name="forward" id="support-forward" aria-labelledby="support-forward-label" aria-describedby="support-forward-help">
          <span><strong id="support-forward-label">Send to Juniboot support</strong><small id="support-forward-help">Send your message and reply email via Telegram. Juniboot also saves a copy on this device.</small></span></label>` : `
          <div class="support-local">${icon("folder", 18)}<div><strong>Save on this device</strong><p>You can find the saved request in Juniboot’s logs.</p></div></div>`}
      </div>
      <p class="dialog-error" role="alert" hidden></p>
    </div>
    <div class="dialog-actions support-actions">
      ${state.data.patreonAvailable ? button("Support on Patreon", "", "open-patreon", "", "quiet support-patreon") : ""}
      ${button("Cancel", "", "close-dialog")}
      <button class="button primary" id="support-submit" type="submit">${icon("mail", 17)}<span>Save request</span></button>
    </div>
  </form>`;
  showDialog(dialog);
  dialog.querySelector("#support-heading").focus({ preventScroll: true });
  recordMockEvent({ kind: "support_opened" });
}

function showSupportReceipt(dialog, { id, queued }, forward) {
  const description = queued ? "Your request is queued for delivery. Juniboot retries pending requests while it’s open."
    : forward ? "Your request was saved on this device. Juniboot couldn’t queue it for delivery."
      : "Your request was saved on this device.";
  dialog.innerHTML = `<div class="support-receipt">
    ${supportHeading(queued ? "Request queued" : "Request saved", description, queued || !forward ? "check" : "alert")}
    <div class="dialog-body support-body">
      <label for="support-ticket-id">Request ID</label>
      <div class="path-field"><input class="field" id="support-ticket-id" value="${esc(id)}" readonly>
        ${iconButton("Copy request ID", "copy", "copy-support-id")}</div>
      <p class="support-copy-status" role="status" id="support-copy-status"></p>
    </div>
    <div class="dialog-actions">
      ${button("Open logs", "folder", "open-directory", 'data-target="logs"', "quiet")}
      ${button("Done", "check", "close-dialog", "", "primary")}
    </div>
  </div>`;
  dialog.querySelector("#support-heading").focus({ preventScroll: true });
  motion(dialog.querySelector(".support-icon"), [
    { opacity: .48, transform: "scale(.8)" }, { opacity: 1, transform: "scale(1)" },
  ], 280);
}

function showDialog(dialog) {
  dialog.showModal();
  motion(dialog, [
    { opacity: 0, transform: "translateY(8px) scale(.99)" },
    { opacity: 1, transform: "translateY(0) scale(1)" },
  ], 230);
}

function closeDialog(dialog) {
  if (!dialog.open || dialog.classList.contains("closing")) return;
  const style = getComputedStyle(dialog);
  const dismiss = motion(dialog, [
    { opacity: style.opacity, transform: style.transform },
    { opacity: 0, transform: "translateY(6px) scale(.99)" },
  ], 155);
  if (!dismiss) {
    dialog.close();
    return;
  }
  dialog.classList.add("closing");
  const finish = () => {
    dialog.classList.remove("closing");
    if (dialog.open) dialog.close();
  };
  return dismiss.finished.then(finish, finish);
}

function openProfile(key) {
  const profile = catalog().profiles.find((item) => item.key === key);
  const enabled = new Set(profile?.enabled);
  const selected = {};
  for (const runtime of ["juniboot", "smapi", "compatible"]) {
    selected[runtime] = new Set(catalog().mods
      .filter((item) => enabled.has(item.key) && acceptsPackage(runtime, item.runtime))
      .map((item) => item.key));
  }
  const draft = {
    key: profile?.key || null, runtime: profile?.runtime || launcherPreferences.get("defaultLoader"),
    selected,
  };
  state.draft = draft;
  const dialog = document.querySelector("#profile-dialog");
  dialog.innerHTML = `
    <form id="profile-form">
      <div class="dialog-head"><h2 id="profile-heading">${profile ? "Edit profile" : "New profile"}</h2>${iconButton("Close", "close", "close-dialog")}</div>
      <div class="dialog-body">
        <label for="profile-name">Name</label>
        <input class="field" id="profile-name" maxlength="70" required value="${esc(profile?.name)}" placeholder="For example, Autumn Farm">
        <label for="profile-description">Description <small>optional</small></label>
        <textarea class="field" id="profile-description" rows="2" maxlength="240">${esc(profile?.description)}</textarea>
        <label for="profile-runtime">Loader</label>
        <div class="select-field"><select class="field" id="profile-runtime" data-choice="runtime"><option value="juniboot" ${draft.runtime === "juniboot" ? "selected" : ""}>Juniboot</option><option value="compatible" ${draft.runtime === "compatible" ? "selected" : ""}>Juniboot compatibility (experimental)</option><option value="smapi" ${draft.runtime === "smapi" ? "selected" : ""}>SMAPI (bundled)</option></select>${icon("down", 15)}</div>
        <div id="profile-checklist"></div>
        ${state.data.isolationSupported ? `<label class="check-item isolate"><input type="checkbox" id="profile-isolated" ${(profile?.isolated ?? launcherPreferences.get("separateSaves")) ? "checked" : ""}><span><strong>Separate saves</strong><small>Use a separate save folder for this profile.</small></span></label>` : ""}
        <p class="dialog-error" role="alert" hidden></p>
      </div>
      <div class="dialog-actions">${button("Cancel", "", "close-dialog")}<button type="submit" class="button primary">${icon("check", 17)}<span>Save profile</span></button></div>
    </form>`;
  checklist();
  showDialog(dialog);
  dialog.querySelector("#profile-name").focus();
}

function checklist() {
  const draft = state.draft;
  const items = catalog().mods.filter((item) => acceptsPackage(draft.runtime, item.runtime));
  const node = document.querySelector("#profile-checklist");
  node.innerHTML = `<p class="checklist-title">Enabled mods <span>${draft.selected[draft.runtime].size}</span></p>${items.length ? `<div class="checklist">${items.map((item) => `<label class="check-item"><input type="checkbox" data-choice="draft-mod" data-key="${item.key}" ${draft.selected[draft.runtime].has(item.key) ? "checked" : ""}><span><strong>${esc(item.name)}</strong><small>${esc(item.version)}</small></span></label>`).join("")}</div>` : `<p class="checklist-empty">Your library has no mods for ${runtimeName(draft.runtime)}. Import mods to add them to this profile.</p>`}`;
}

function openConfirm(kind, key) {
  const item = (kind === "mod" ? catalog().mods : catalog().profiles).find((item) => item.key === key);
  if (!item) return;
  state.confirm = { kind, key };
  const dialog = document.querySelector("#confirm-dialog");
  dialog.innerHTML = `<div class="dialog-head"><h2 id="confirm-heading">${kind === "mod" ? "Remove mod" : "Delete profile"}</h2>${iconButton("Close", "close", "close-dialog")}</div>
    <div class="dialog-body"><p><strong>${esc(item.name)}</strong></p><p>${kind === "mod" ? "This removes the mod from your library and every profile." : "The profile’s mods will stay in your library."}</p><p class="dialog-error" role="alert" hidden></p></div>
    <div class="dialog-actions">${button("Cancel", "", "close-dialog")}${button(kind === "mod" ? "Remove mod" : "Delete profile", "trash", "confirm-remove", "", "danger")}</div>`;
  showDialog(dialog);
}

async function reload() {
  const data = await api("snapshot");
  if (!state.data) return;
  state.data = data;
  render();
}

function go(page, section = state.modsSection) {
  if (!Object.hasOwn(pages, page) || (page === "mods" && !Object.hasOwn(modSections, section))) return;
  const sectionOnly = state.page === page;
  if (sectionOnly && (page !== "mods" || section === state.modsSection)) return;
  const focused = document.activeElement;
  const fromContent = focused?.closest(".content");
  const fromSection = focused?.closest(".mods-nav");
  state.page = page;
  if (page === "mods") state.modsSection = section;
  render();
  if ((page === "settings" || page === "farm") && farmProfileData === null) loadFarmProfile(true);
  if (!sectionOnly) root.querySelector("main").scrollTop = 0;
  activatePage(sectionOnly);
  if (sectionOnly && fromSection) {
    document.getElementById(`mods-section-${section}`).focus({ preventScroll: true });
  } else if (fromContent) {
    root.querySelector(".content h1")?.focus({ preventScroll: true });
  }
}

function activatePage(sectionOnly = false) {
  enterPage(sectionOnly);
  const { page, modsSection } = state;
  if (page === "logs") void refreshLog().catch((error) => toast(error, true));
  if (page === "mods" && modsSection === "browse") void enterNexus();
  if (page === "mods" && modsSection === "library") refreshNexusUpdates();
  if (page === "settings") void loadLauncherAccount();
  if (page === "studio") void studio.enter();
  scheduleLog();
}

async function refreshLog() {
  const request = ++state.logRequest;
  const log = await api("read_log");
  if (request !== state.logRequest) return;
  state.log = log;
  const panel = document.querySelector("#log-body");
  if (panel) {
    const text = log || "Launch the game to see its log here.";
    if (panel.textContent !== text) {
      const atEnd = panel.scrollHeight - panel.clientHeight - panel.scrollTop < 30;
      panel.textContent = text;
      if (atEnd) panel.scrollTop = panel.scrollHeight;
    }
    const copy = document.querySelector('[data-action="copy-log"]');
    copy.disabled = !log;
  }
}

function scheduleLog() {
  clearTimeout(state.logTimer);
  if (!state.data || state.page !== "logs" || document.hidden || !isRunning()) return;
  state.logTimer = setTimeout(() => {
    void refreshLog().catch(() => {}).finally(scheduleLog);
  }, 500);
}

function updateStatus(status) {
  const previous = state.status.phase;
  state.status = status;
  syncStatus();
  if (status.phase === previous) return;
  if (status.gameClosed) {
    showSupportNotice("game");
    loadFarmProfile(true);
  }
  if (status.phase === "error") toast(status.message, true);
  if (state.data && state.page === "logs") void refreshLog().catch(() => {});
  scheduleLog();
}

async function importPackage(kind) {
  const origin = currentView();
  const path = await api("choose_path", { kind, name: null });
  if (!path) return;
  toast("Importing packages…");
  const result = await api("import_package", { path, asPack: kind === "pack" });
  await completeImport(result, origin);
}

async function completeImport(result, origin) {
  await reload();
  if (result.profile && currentView() === origin) {
    go("profiles");
    root.querySelector(".content h1").focus({ preventScroll: true });
  }
  toast(result.profile ? `Installed modpack “${result.profile.name}” and selected its launch profile`
    : result.added ? `Added ${countMods(result.added)} to your library` : "Your library already contains these versions");
}

function openNexusDialog(collection = false) {
  const dialog = document.querySelector("#nexus-dialog");
  dialog.innerHTML = `
    <form id="nexus-form" data-collection="${collection}">
      <div class="dialog-head"><h2 id="nexus-heading">${collection ? "Download a Nexus collection" : "Download from a Nexus link"}</h2>${iconButton("Close", "close", "close-dialog")}</div>
      <div class="dialog-body">
        <label for="nexus-link">${collection ? "Stardew Valley collection link" : "Mod, collection, or file link"}</label>
        <input class="field" id="nexus-link" name="link" required autocomplete="off" spellcheck="false"
          placeholder="${collection ? "Paste a collection URL…" : "Nexus Mods page or nxm://…"}" aria-describedby="nexus-help">
        <p id="nexus-help" class="checklist-empty">${collection ? "Juniboot downloads the required Nexus files and selects the new launch profile. Connect a Nexus Mods Premium account to continue." : "Juniboot selects the latest main file from a mod page. Use a file link to download a specific version. Collection downloads require Premium."}</p>
        <div id="nexus-legacy-account"></div>
        <p class="checklist-empty" role="status" id="nexus-progress" hidden></p>
        ${collection ? '<progress id="nexus-collection-progress" aria-label="Collection download progress" hidden></progress>' : ""}
        <p class="dialog-error" role="alert" hidden></p>
      </div>
      <div class="dialog-actions">${button("Cancel", "", "close-dialog")}<button type="submit" id="nexus-legacy-download" class="button primary" disabled>${icon("import", 17)}<span>${collection ? "Install modpack" : "Download and add"}</span></button></div>
    </form>`;
  syncNexusLinkAccount();
  showDialog(dialog);
  dialog.querySelector("#nexus-link").focus();
}

async function importNexus(form) {
  const origin = currentView();
  const collectionOnly = form.dataset.collection === "true";
  const fields = new FormData(form);
  const progress = form.querySelector("#nexus-progress");
  const bar = form.querySelector("#nexus-collection-progress");
  progress.hidden = false;
  progress.textContent = "Checking the Nexus link…";
  let unlisten;
  try {
    unlisten = await window.__TAURI__.event.listen("nexus-progress", ({ payload: [current, total] }) => {
      progress.textContent = `Downloading file ${current} of ${total}…`;
      if (bar && total > 0) {
        bar.max = total;
        bar.value = current - 1;
        bar.hidden = false;
      }
    });
    const result = await api("import_nexus", { link: fields.get("link"), apiKey: null, collectionOnly });
    form.reset();
    await closeDialog(form.closest("dialog"));
    if (result.status === "needsApproval") {
      nexusBrowse.approval = { ...result.file, destination: null, update: null };
      showNexusApproval();
    } else {
      await completeImport(result.result, origin);
      refreshNexusUpdates(true);
    }
  } finally {
    unlisten?.();
    progress.hidden = true;
    if (bar) bar.hidden = true;
  }
}

const actions = {
  ...nexusActions,
  ...accountActions,
  ...farmProfileActions,
  "open-support": openSupport,
  "open-patreon": () => api("open_patreon"),
  "copy-support-id": async () => {
    const field = document.querySelector("#support-ticket-id");
    const status = document.querySelector("#support-copy-status");
    try {
      await navigator.clipboard.writeText(field.value);
      status.textContent = "Request ID copied.";
    } catch {
      field.focus({ preventScroll: true });
      field.select();
      status.textContent = "The ID is selected and ready to copy.";
    }
  },
  "dismiss-support": () => showSupportNotice(null),
  "open-nexus": ({ collection }) => openNexusDialog(collection === "true"),
  "edit-profile": ({ key }) => openProfile(key),
  "confirm-mod": ({ key }) => openConfirm("mod", key),
  "confirm-profile": ({ key }) => openConfirm("profile", key),
  "close-dialog": (_, element) => closeDialog(element.closest("dialog")),
  "confirm-remove": async () => {
    const { kind, key } = state.confirm;
    await api(kind === "mod" ? "remove_mod" : "remove_profile", { key });
    closeDialog(document.querySelector("#confirm-dialog"));
    await reload();
    toast(kind === "mod" ? "Mod removed" : "Profile deleted");
  },
  "select-profile": async ({ key }) => {
    await api("select_profile", { key });
    await reload();
    motion(root.querySelector(".active-profile .profile-mark"), [
      { transform: "scale(.9)" }, { transform: "scale(1.1)", offset: .62 }, { transform: "scale(1)" },
    ], 245);
    toast("Launch profile selected");
  },
  import: ({ kind }) => importPackage(kind),
  "export-pack": async ({ key }) => {
    const profile = catalog().profiles.find((item) => item.key === key);
    const name = profile.name.replace(/[<>:"/\\|?*]/g, "-").replace(/\.+$/, "");
    const path = await api("choose_path", { kind: "export", name: `${name || "Juniboot"}.zip` });
    if (!path) return;
    await api("export_profile", { key, path });
    toast("Modpack exported");
  },
  "choose-game": async () => {
    const path = await api("choose_path", { kind: "folder", name: null });
    if (!path) return;
    state.pathDraft = path;
    const input = document.querySelector("#game-path");
    if (input) input.value = path;
  },
  "detect-game": async () => {
    const draft = state.pathDraft;
    await api("save_install", { path: null });
    if (state.pathDraft === draft) state.pathDraft = null;
    await reload();
    toast("Game found");
  },
  "open-directory": ({ target }) => api("open_directory", { target }),
  "refresh-log": () => refreshLog(),
  "copy-log": async () => {
    const panel = document.querySelector("#log-body");
    try {
      await navigator.clipboard.writeText(state.log);
    } catch {
      if (!panel?.isConnected) throw new Error("Open the log to copy its contents.");
      const selection = window.getSelection();
      const range = document.createRange();
      range.selectNodeContents(panel);
      selection.removeAllRanges();
      selection.addRange(range);
      const copied = document.execCommand("copy");
      selection.removeAllRanges();
      if (!copied) throw new Error("Select the log text and copy it manually.");
    }
    toast("Log copied");
  },
  play: async () => {
    if (!state.data.install) await reload();
    if (!state.data.install) {
      if (state.page === "home") {
        go("settings");
        document.querySelector("#game-path").focus();
      }
      toast("Stardew Valley was not found in Steam.");
      return;
    }
    const previous = state.status;
    updateStatus({ phase: "starting" });
    try {
      await api("play");
    } catch (error) {
      updateStatus(previous);
      throw error;
    }
  },
};

const pendingLabels = {
  "farm-export": "Exporting…",
  "nexus-download": "Downloading…",
  "nexus-apply-update": "Downloading…",
  play: "Checking…",
  import: "Importing…",
  "detect-game": "Searching…",
  "select-profile": "Selecting…",
  "confirm-remove": "Deleting…",
};

async function perform(task, control, pendingText) {
  if (state.busy) return;
  state.busy = true;
  const label = pendingText && control?.querySelector("span");
  const previousLabel = label?.textContent;
  control?.setAttribute("aria-busy", "true");
  if (label) {
    label.textContent = pendingText;
    control.classList.add("pending-action");
  }
  const dialogError = control?.closest("dialog")?.querySelector(".dialog-error")
    || document.querySelector("dialog[open] .dialog-error");
  if (dialogError) dialogError.hidden = true;
  try {
    await task();
  } catch (error) {
    const message = control?.closest("dialog[id^='nexus-']") ? nexusError(error) : String(error?.message || error);
    if (dialogError?.isConnected && dialogError.closest("dialog").open) {
      dialogError.textContent = message;
      dialogError.hidden = false;
      if (dialogError.closest("#support-dialog")) dialogError.scrollIntoView({ block: "nearest" });
    } else {
      toast(message, true);
    }
  } finally {
    state.busy = false;
    control?.removeAttribute("aria-busy");
    if (label) control.classList.remove("pending-action");
    if (label && label.textContent === pendingText) label.textContent = previousLabel;
  }
}

root.addEventListener("click", (event) => {
  const trigger = event.target.closest("[data-action]");
  if (!trigger || trigger.disabled || trigger.getAttribute("aria-disabled") === "true") return;
  const action = trigger.dataset.action;
  if (trigger.closest("dialog.closing")) return;
  if (action === "toggle-theme") {
    appearance.set(appearance.resolved === "dark" ? "light" : "dark");
    return;
  }
  if (action === "toggle-scene") {
    launcherPreferences.set("scenePaused", !launcherPreferences.get("scenePaused"));
    syncSceneVisibility();
    return;
  }
  if (action === "navigate") {
    go(trigger.dataset.page, trigger.dataset.section);
    return;
  }
  if (Object.hasOwn(perfectionActions, action)) {
    perfectionActions[action](trigger, event.detail > 0);
    return;
  }
  if (action === "farm-turn") {
    turnFarmAvatar(trigger, event.detail > 0);
    return;
  }
  if (action.startsWith("studio-")) {
    void perform(() => studio.onAction(action, trigger), trigger);
    return;
  }
  const handler = actions[action];
  if (handler) void perform(() => handler(trigger.dataset, trigger), trigger, pendingLabels[action]);
});

root.addEventListener("keydown", studio.onKey);
document.addEventListener("selectionchange", () => {
  if (document.activeElement?.id === "studio-editor") studio.updateCursor(document.activeElement);
});

root.addEventListener("input", (event) => {
  studio.onInput(event.target);
  if (event.target.id === "perfection-search") searchPerfection(event.target.value);
  if (event.target.id === "mod-search") {
    state.search = event.target.value;
    document.querySelector("#mods-list").innerHTML = modRows();
  }
  if (event.target.id === "game-path") state.pathDraft = event.target.value;
  if (event.target.id === "nexus-search") nexusBrowse.draft = event.target.value;
  if (event.target.id === "nexus-ticket" && !nexusBrowse.incoming) {
    document.querySelector("#nexus-ticket-continue").hidden = !event.target.value.trim();
  }
});

root.addEventListener("error", (event) => {
  if (event.target.matches?.(".nexus-thumb img")) event.target.remove();
}, true);

root.addEventListener("change", (event) => {
  const field = event.target;
  const mode = field.dataset.choice;
  const preference = field.dataset.preference;
  if (preference) {
    const value = field.type === "checkbox" ? field.checked : field.value;
    launcherPreferences.set(preference, value);
    if (preference === "motion" || preference === "scenePaused") syncSceneVisibility();
    if (preference === "autoNexusUpdates") scheduleNexusUpdates();
    if (!value && ((preference === "startupReminder" && state.supportNotice === "startup") ||
      (preference === "gameReminder" && state.supportNotice === "game"))) showSupportNotice(null);
  }
  if (field.id === "support-forward") {
    document.querySelector("#support-submit span").textContent = field.checked ? "Send request" : "Save request";
  }
  if (mode?.startsWith("studio-")) void perform(() => studio.onChange(field), field);
  if (mode === "nexus-sort") void startNexusSearch(nexusBrowse.draft, field.value);
  if (mode === "theme") appearance.set(field.value);
  if (mode === "filter") {
    state.filter = field.value;
    document.querySelector("#mods-list").innerHTML = modRows();
  }
  if (mode === "profile") {
    if (state.busy) {
      field.value = catalog().active || "";
      return;
    }
    void perform(async () => {
      try {
        await api("select_profile", { key: field.value || null });
        await reload();
      } finally {
        field.value = catalog().active || "";
      }
    }, field);
  }
  if (mode === "runtime") {
    state.draft.runtime = field.value;
    checklist();
  }
  if (mode === "draft-mod") {
    const selected = state.draft.selected[state.draft.runtime];
    const item = catalog().mods.find((item) => item.key === field.dataset.key);
    if (field.checked) {
      for (const key of selected) {
        const previous = catalog().mods.find((item) => item.key === key);
        if (previous.id.toLowerCase() === item.id.toLowerCase()) selected.delete(key);
      }
      selected.add(item.key);
    } else {
      selected.delete(item.key);
    }
    checklist();
    document.querySelector(`[data-choice="draft-mod"][data-key="${item.key}"]`)?.focus();
  }
  if (mode === "toggle-mod") {
    if (state.busy) {
      field.checked = active()?.enabled.includes(field.dataset.key) || false;
      return;
    }
    void perform(async () => {
      const profile = active();
      const item = catalog().mods.find((item) => item.key === field.dataset.key);
      const enabled = profile.enabled.filter((key) =>
        catalog().mods.find((item) => item.key === key).id.toLowerCase() !== item.id.toLowerCase());
      if (field.checked) enabled.push(item.key);
      try {
        await api("save_profile", { input: { ...profile, enabled } });
        await reload();
      } finally {
        field.checked = active()?.enabled.includes(item.key) || false;
      }
    }, field);
  }
});

root.addEventListener("submit", (event) => {
  event.preventDefault();
  if (event.target.closest("dialog.closing")) return;
  if (event.target.id === "account-nickname-form") {
    void perform(() => saveAccountNickname(event.target), event.submitter, "Saving…");
  }
  if (event.target.id === "support-form") {
    const form = event.target;
    void perform(async () => {
      const fields = new FormData(form);
      const forward = fields.has("forward");
      const delivery = form.elements.forward;
      if (delivery) delivery.disabled = true;
      try {
        const receipt = await api("mock_submit_support", { input: {
          category: fields.get("category"), email: fields.get("email"), message: fields.get("message"), forward,
        } });
        showSupportReceipt(form.closest("dialog"), receipt, forward);
      } finally {
        if (delivery?.isConnected) delivery.disabled = false;
      }
    }, event.submitter, "Saving…");
  }
  if (event.target.matches("#studio-create-form")) {
    void perform(() => studio.create(event.target), event.submitter, "Creating…");
  }
  if (event.target.id === "nexus-form") {
    void perform(() => importNexus(event.target), event.submitter, "Downloading…");
  }
  if (event.target.id === "nexus-search-form") {
    void startNexusSearch(event.target.elements.query.value, document.querySelector("#nexus-sort").value);
  }
  if (event.target.id === "nexus-account-form") {
    void perform(() => connectNexus(event.target), event.submitter, "Connecting…");
  }
  if (event.target.id === "nexus-ticket-form") {
    const field = event.target.elements.ticket;
    const link = field?.value.trim() || null;
    if (field) field.value = "";
    void perform(() => downloadNexusFile(nexusBrowse.approval, link), event.submitter, "Downloading…");
  }
  if (event.target.id === "install-form") {
    void perform(async () => {
      const draft = state.pathDraft;
      await api("save_install", { path: document.querySelector("#game-path").value.trim() });
      if (state.pathDraft === draft) state.pathDraft = null;
      await reload();
      toast("Game folder saved");
    }, event.submitter, "Saving…");
  }
  if (event.target.id === "profile-form") {
    void perform(async () => {
      const draft = state.draft;
      await api("save_profile", { input: {
        key: draft.key,
        name: document.querySelector("#profile-name").value,
        description: document.querySelector("#profile-description").value,
        runtime: draft.runtime,
        enabled: [...draft.selected[draft.runtime]],
        isolated: document.querySelector("#profile-isolated")?.checked || false,
      } });
      closeDialog(document.querySelector("#profile-dialog"));
      await reload();
      toast("Profile saved");
    }, event.submitter, "Saving…");
  }
});

function syncSceneVisibility() {
  const scenePaused = launcherPreferences.get("scenePaused");
  document.documentElement.toggleAttribute("data-reduced-motion", motionReduced());
  document.documentElement.toggleAttribute("data-ambient-paused", document.hidden || scenePaused);
  const control = document.querySelector("#scene-toggle");
  if (!control) return;
  control.hidden = motionReduced();
  const label = scenePaused ? "Resume background animation" : "Pause background animation";
  if (control.title === label) return;
  control.title = label;
  control.setAttribute("aria-label", label);
  control.innerHTML = icon(scenePaused ? "play" : "pause", 18);
}

document.addEventListener("visibilitychange", () => {
  syncSceneVisibility();
  if (state.data && !document.hidden && state.page === "logs") void refreshLog().catch(() => {});
  scheduleLog();
});
reducedMotion.addEventListener("change", syncSceneVisibility);
syncSceneVisibility();

root.addEventListener("cancel", (event) => {
  event.preventDefault();
  if (!state.busy) closeDialog(event.target);
}, true);

function showStartup(animate) {
  const intro = animate && !motionReduced() && launcherPreferences.get("startupIntro");
  root.innerHTML = `<main class="startup-splash${intro ? " startup-animated" : ""}" aria-labelledby="startup-heading">
    <div class="startup-landscape" aria-hidden="true"></div>
    <div class="startup-content">
      <div class="startup-emblem" aria-hidden="true"><i></i><i></i>
        <div class="startup-tile"><img src="assets/mark.png" width="58" height="58" alt=""></div>
      </div>
      <div class="startup-wordmark"><h1 id="startup-heading">Juniboot</h1><p role="status">Checking your account…</p></div>
      ${launcherSignInCard()}
    </div>
  </main>`;
  return root.querySelector(".startup-wordmark").getAnimations?.()[0]?.finished.catch(() => {});
}

async function start(animate = true) {
  if (!window.__TAURI__) {
    root.innerHTML = '<div class="startup"><img src="assets/mark.png" width="48" height="48" alt=""><h1>Juniboot</h1><p>Open the Juniboot desktop app to use the launcher.</p></div>';
    return;
  }
  const intro = showStartup(animate);
  await loadLauncherAccount();
  if (!canOpenLauncher()) {
    showLauncherSignIn();
    return;
  }
  if (intro) await intro;
  await openLauncher();
}

async function openLauncher() {
  if (!canOpenLauncher()) return;
  root.innerHTML = '<div class="startup" role="status">Opening Juniboot…</div>';
  try {
    state.listen ??= await window.__TAURI__.event.listen("launch-status", ({ payload }) => updateStatus(payload));
    state.listenFarm ??= await window.__TAURI__.event.listen("farm-profile-changed", () => loadFarmProfile(true));
    state.listenSupport ??= await window.__TAURI__.event.listen("support-reminder", () => showSupportNotice("startup"));
    state.listenNexus ??= await window.__TAURI__.event.listen("nexus-link-ready", () => void checkNexusLink());
    state.listenNexusProgress ??= await window.__TAURI__.event.listen("nexus-file-progress", ({ payload }) => showNexusProgress(payload));
    const [status, data] = await Promise.all([api("launch_status"), api("snapshot")]);
    if (state.status.phase === "idle") state.status = status;
    state.data = data;
    render();
    applyAppearance();
    activatePage();
    void checkNexusLink();
    scheduleNexusUpdates();
  } catch (error) {
    root.innerHTML = `<div class="startup"><h1>Juniboot</h1><p>${esc(error?.message || error)}</p>${button("Retry", "refresh", "retry")}</div>`;
    actions.retry = () => start(false);
  }
}

void start();

const nexusBrowse = {
  account: null, opened: false, items: [], total: 0, cursor: null, history: [null], page: 0,
  query: "", draft: "", sort: "endorsed", request: 0, loading: false, error: "",
  selected: null, files: [], approval: null, incoming: null, activeDownload: null,
  intent: "files", update: null,
};

const nexusUpdates = { report: null, loading: false, refreshAfter: false, error: "", checkedAt: 0 };

const nexusNumber = new Intl.NumberFormat("en-US");
const nexusCompact = new Intl.NumberFormat("en-US", { notation: "compact" });
const nexusDate = new Intl.DateTimeFormat("en-US", { dateStyle: "medium" });
const nexusSorts = [["endorsed", "Most endorsed"], ["updated", "Recently updated"],
  ["newest", "Newest"], ["downloads", "Most downloaded"]];

function nexusCatalog() {
  return `
    <div class="section-head mods-toolbar"><h2 id="catalog-heading">Nexus Mods catalog</h2><div class="actions">
      <span id="nexus-account-action">${nexusAccountAction()}</span>
      ${button("Import from link", "import", "open-nexus")}</div></div>
    <section class="panel nexus-library" aria-labelledby="catalog-heading">
      <form class="nexus-controls" id="nexus-search-form">
        <label class="search-field">${icon("search", 19)}<input id="nexus-search" name="query" type="search"
          maxlength="100" aria-label="Search mod names" placeholder="Search Stardew Valley mods…" value="${esc(nexusBrowse.draft)}"></label>
        <button type="submit" class="button primary">Search</button>
        <div class="select-field"><select class="field" id="nexus-sort" aria-label="Sort Nexus Mods" data-choice="nexus-sort">
          ${nexusSorts.map(([id, label]) => `<option value="${id}" ${id === nexusBrowse.sort ? "selected" : ""}>${label}</option>`).join("")}
        </select>${icon("down", 15)}</div>
      </form>
      <div id="nexus-results">${nexusResults()}</div>
    </section>`;
}

function nexusAccountAction() {
  return nexusBrowse.account ? button("Nexus account", "settings", "nexus-account")
    : button("Connect Nexus", "", "nexus-account");
}

function nexusResults() {
  const { items, total, page, cursor, error } = nexusBrowse;
  const loading = !nexusBrowse.opened || nexusBrowse.loading;
  const first = page * 24 + 1;
  const label = loading ? "Loading mods…" : error ? "Nexus Mods catalog"
    : total ? `${nexusNumber.format(first)}–${nexusNumber.format(first + items.length - 1)} of ${nexusNumber.format(total)} mods` : "No matching mods";
  return `<div class="nexus-results-head">
      <h2 tabindex="-1" id="nexus-results-heading" aria-live="polite">${label}</h2>
      ${button("Browse on Nexus", "", "nexus-open", 'data-section="catalog"', "quiet")}
    </div>${loading ? '<div class="nexus-message"><div class="catalog-loading" aria-hidden="true"></div><p>Reading the Nexus Mods catalog…</p></div>'
    : error ? `<div class="nexus-message" role="alert"><p>${esc(error)}</p>${button("Retry", "refresh", "nexus-retry")}</div>`
      : items.length ? `<ul class="nexus-list">${items.map(nexusRow).join("")}</ul>`
        : '<p class="nexus-message">Try another mod name or clear the search.</p>'}
    ${!loading && !error && (page > 0 || cursor) ? `<div class="nexus-pagination" aria-label="Catalog pages">
      ${button("Previous", "", "nexus-page", `data-direction="-1" ${page === 0 ? "disabled" : ""}`)}
      <span>Page ${page + 1}</span>
      ${button("Next", "chevron", "nexus-page", `data-direction="1" ${cursor ? "" : "disabled"}`)}
    </div>` : ""}`;
}

function nexusRow(item) {
  const thumb = item.thumbnail ? `<img loading="lazy" decoding="async" referrerpolicy="no-referrer" src="${esc(item.thumbnail)}" alt="">` : "";
  const metadata = [item.author, item.category, item.version && `v${item.version}`].filter(Boolean).map((text) => `<span>${esc(text)}</span>`).join("");
  const date = new Date(item.updatedAt);
  return `<li class="nexus-row">
    <div class="nexus-thumb" aria-hidden="true">${thumb}</div>
    <div class="nexus-mod-copy"><h3>${esc(item.name)}</h3><div class="nexus-meta">${metadata}</div>
    ${item.summary ? `<p>${esc(item.summary)}</p>` : ""}</div>
    <div class="nexus-row-side"><span>${nexusCompact.format(item.downloads)} downloads</span>
    ${Number.isNaN(date.getTime()) ? "" : `<time datetime="${esc(item.updatedAt)}">${esc(nexusDate.format(date))}</time>`}
    <div class="nexus-row-actions">${button("Files", "", "nexus-files", `data-id="${item.id}" aria-label="Files for ${esc(item.name)}"`, "quiet")}
    ${button("Download", "import", "nexus-files", `data-id="${item.id}" data-latest="true" aria-label="Download ${esc(item.name)}"`, "primary")}</div></div>
  </li>`;
}

function updateNexusResults() {
  const results = document.querySelector("#nexus-results");
  if (results) {
    results.innerHTML = nexusResults();
    motion(results.querySelector(".nexus-list"), [{ opacity: .6 }, { opacity: 1 }], 190);
  }
  const account = document.querySelector("#nexus-account-action");
  if (account && account.innerHTML !== nexusAccountAction()) account.innerHTML = nexusAccountAction();
}

async function loadNexusPage(page, focus = false) {
  const { query, sort, history } = nexusBrowse;
  const request = ++nexusBrowse.request;
  nexusBrowse.loading = true;
  nexusBrowse.error = "";
  nexusBrowse.page = page;
  updateNexusResults();
  try {
    const result = await api("nexus_search", { query, sort, cursor: history[page] });
    if (request !== nexusBrowse.request) return;
    Object.assign(nexusBrowse, { items: result.items, total: result.total, cursor: result.nextCursor });
    nexusBrowse.history[page + 1] = result.nextCursor;
  } catch (error) {
    if (request === nexusBrowse.request) nexusBrowse.error = String(error?.message || error);
  } finally {
    if (request === nexusBrowse.request) {
      nexusBrowse.loading = false;
      updateNexusResults();
      if (focus) document.querySelector("#nexus-results-heading")?.focus();
    }
  }
}

async function enterNexus() {
  if (nexusBrowse.opened) return;
  nexusBrowse.opened = true;
  nexusBrowse.loading = true;
  try {
    nexusBrowse.account = await api("nexus_status");
  } catch (error) {
    toast(error, true);
  }
  if (!nexusBrowse.request) await loadNexusPage(0);
  else updateNexusResults();
}

function startNexusSearch(query, sort) {
  Object.assign(nexusBrowse, { query: query.trim(), draft: query, sort, history: [null] });
  return loadNexusPage(0);
}

function openNexusAccount(trigger) {
  const dialog = document.querySelector("#nexus-account-dialog");
  const linkForm = trigger?.closest("#nexus-form");
  if (linkForm) {
    dialog.addEventListener("close", () => {
      if (trigger.isConnected) return;
      const target = linkForm.querySelector("#nexus-legacy-account button") || linkForm.elements.link;
      target.focus({ preventScroll: true });
    }, { once: true });
  }
  const { account } = nexusBrowse;
  dialog.innerHTML = `<form id="nexus-account-form">
    <div class="dialog-head"><h2 id="nexus-account-heading">${account ? "Nexus Mods account" : "Connect Nexus Mods"}</h2>${iconButton("Close", "close", "close-dialog")}</div>
    <div class="dialog-body">
      ${account ? `<p><strong>${esc(account.name)}</strong> · ${account.isPremium ? "Premium" : "Free account"}</p>` : `
        <label for="nexus-session-key">Personal API key</label>
        <input class="field" name="key" id="nexus-session-key" type="password" autocomplete="off" spellcheck="false" maxlength="512">
        <p>Sign in to Nexus Mods, copy your personal key from the API settings, and paste it here. Juniboot keeps the key until you close the app.</p>
        ${button("Open Nexus API settings", "", "nexus-open", 'data-section="key"', "quiet")}`}
      <p class="dialog-error" role="alert" hidden></p>
    </div>
    <div class="dialog-actions">${button("Close", "", "close-dialog")}
      ${account ? button("Disconnect", "", "nexus-disconnect") : '<button type="submit" class="button primary"><span>Connect</span></button>'}</div>
  </form>`;
  showDialog(dialog);
}

function syncNexusLinkAccount() {
  const form = document.querySelector("#nexus-form");
  if (!form) return;
  const { account } = nexusBrowse;
  const collection = form.dataset.collection === "true";
  form.querySelector("#nexus-legacy-account").innerHTML = account
    ? `<p>Nexus account · ${esc(account.name)} · ${account.isPremium ? "Premium" : "Free"}</p>
      ${collection && !account.isPremium ? button("Manage Nexus account", "settings", "nexus-account", "", "quiet") : ""}`
    : button("Connect Nexus to download", "", "nexus-account");
  form.querySelector("#nexus-legacy-download").disabled = !account || (collection && !account.isPremium);
}

async function updateNexusAccount(account) {
  nexusBrowse.account = account;
  nexusBrowse.history = [null];
  updateNexusResults();
  syncNexusLinkAccount();
  if (document.querySelector("#nexus-ticket-dialog").open && nexusBrowse.approval) {
    showNexusApproval();
  } else if (document.querySelector("#nexus-files-dialog").open && nexusBrowse.selected) {
    await showNexusFiles(nexusBrowse.selected, nexusBrowse.intent, nexusBrowse.update);
  }
  if (nexusBrowse.opened) void loadNexusPage(0);
  refreshNexusUpdates(true);
}

async function connectNexus(form) {
  const key = form.elements.key.value;
  form.elements.key.value = "";
  const account = await api("nexus_connect", { apiKey: key });
  closeDialog(form.closest("dialog"));
  toast(`Connected as ${account.name}`);
  await updateNexusAccount(account);
}

function nexusFileList(files, recommended) {
  if (!files.length) return '<p>No files are available. Check the Files tab on Nexus Mods.</p>';
  return `<ul class="nexus-file-list">${files.map((file) => {
    const size = file.sizeInBytes ? `${(file.sizeInBytes / (1024 * 1024)).toLocaleString("en-US", { maximumFractionDigits: 2 })} MB` : "";
    const date = new Date(file.uploadedTimestamp * 1000);
    const parts = [file.categoryName?.toLowerCase()?.replaceAll("_", " "), file.version && `v${file.version}`, size,
      file.uploadedTimestamp && !Number.isNaN(date.getTime()) && nexusDate.format(date)].filter(Boolean);
    const canImport = !file.fileName || /\.(zip|7z)$/i.test(file.fileName);
    const removed = ["DELETED", "REMOVED"].includes(file.categoryName);
    return `<li class="nexus-file-row"><div><strong>${esc(file.name || file.fileName || `File ${file.fileId}`)}</strong>
      <p>${esc(parts.join(" · "))}${file.fileId === recommended ? ' · Recommended file' : ''}</p></div><div class="nexus-file-actions">
      ${removed ? "<span>Unavailable</span>" : `${canImport ? button("Download and add", "import", "nexus-download", `data-file="${file.fileId}"`, "primary") : ""}
      ${button("Save file", "", "nexus-download", `data-file="${file.fileId}" data-save="true"`, canImport ? "" : "primary")}`}</div></li>`;
  }).join("")}</ul>`;
}

async function showNexusFiles(item, intent = "files", update = null) {
  const id = item.id;
  nexusBrowse.selected = item;
  nexusBrowse.intent = intent;
  nexusBrowse.update = update;
  nexusBrowse.files = [];
  nexusBrowse.approval = null;
  const dialog = document.querySelector("#nexus-files-dialog");
  dialog.innerHTML = `
    <div class="dialog-head"><h2 id="nexus-files-heading">${esc(item.name)}</h2>${iconButton("Close", "close", "close-dialog")}</div>
    <div class="dialog-body nexus-file-body">
      <div id="nexus-file-list" aria-live="polite">${nexusBrowse.account ? "<p>Checking files on Nexus Mods…</p>"
        : `<p>Connect your Nexus Mods account with a personal API key to download through Juniboot. Free accounts are supported.</p>
          ${button("Connect Nexus", "", "nexus-account", "", "primary")}
          <p>You can also download the archive from Nexus and add it through Mods → Import archive.</p>`}</div>
      <p class="nexus-progress" role="status" hidden></p>
      <p class="dialog-error" role="alert" hidden></p>
    </div>
    <div class="dialog-actions">${button("View files on Nexus", "", "nexus-open", `data-section="mod" data-id="${id}"`)}
      ${button("Close", "", "close-dialog")}</div>`;
  if (!dialog.open) showDialog(dialog);
  if (!nexusBrowse.account) return;
  try {
    const { files, recommendedFileId } = await api("nexus_files", { modId: id });
    const updateFileId = update ? await api("nexus_update_choice", { key: update.key }) : null;
    if (dialog.open && nexusBrowse.selected === item) {
      nexusBrowse.files = files;
      const recommended = files.find((file) => file.fileId === (update ? updateFileId : recommendedFileId));
      const canImport = recommended && (!recommended.fileName || /\.(zip|7z)$/i.test(recommended.fileName));
      const recommendation = recommended
        ? `<p>${update ? "Compatible update" : "Latest main version"} <strong>${esc(recommended.version || recommended.name)}</strong>${canImport ? "" : ". You can save this file separately."}</p>`
        : `<p>${update ? "Nexus did not list a compatible update for this variant." : "Nexus did not list a main file. Choose a file below."}</p>`;
      const updateAction = update && canImport
        ? `<p>${update.profile ? "The new version will be enabled in the selected profile." : "The new version will be added to your library."} The previous version will remain in your library.</p>`
          + button("Download update", "import", "nexus-apply-update", `data-file="${recommended.fileId}"`, "primary") : "";
      dialog.querySelector("#nexus-file-list").innerHTML = recommendation + updateAction + nexusFileList(files, recommended?.fileId);
      if (intent === "latest" && canImport) {
        nexusBrowse.intent = "files";
        await downloadNexusFile({ modId: id, fileId: recommended.fileId, destination: null, update: null });
      }
    }
  } catch (error) {
    if (!dialog.open) return;
    if (!nexusBrowse.files.length) {
      dialog.querySelector("#nexus-file-list").innerHTML = button("Retry", "refresh", "nexus-retry-files");
    }
    const message = dialog.querySelector(".dialog-error");
    message.textContent = nexusError(error);
    message.hidden = false;
  }
}

function nexusError(error) {
  const message = String(error?.message || error);
  if (message.includes("rejected the API key")) return "Nexus rejected the API key. Copy your personal key again from the Nexus API settings.";
  if (message.includes("Enter your personal Nexus")) return "Paste your personal Nexus Mods API key.";
  if (message.includes("expired")) return "The download link expired. Open the file on Nexus to request a new link.";
  if (message.includes("selected file")) return "Get a new Mod Manager Download link for the selected file.";
  if (message.includes("recommended update changed")) return "The available version changed. Check for updates again.";
  if (message.includes("rate limit")) return "Nexus has temporarily limited requests. Try again later.";
  if (message.includes("marked this file as unavailable")) return "Nexus marked this file as unavailable for download.";
  return message;
}

function showNexusApproval() {
  const { modId, fileId } = nexusBrowse.approval;
  const received = nexusBrowse.incoming?.modId === modId && nexusBrowse.incoming.fileId === fileId;
  const dialog = document.querySelector("#nexus-ticket-dialog");
  dialog.innerHTML = `<form id="nexus-ticket-form">
    <div class="dialog-head"><h2 id="nexus-ticket-heading">${received ? "Download link received" : "Nexus requires download approval"}</h2>${iconButton("Close", "close", "close-dialog")}</div>
    <div class="dialog-body">
      ${received ? `<p>You can continue the download in Juniboot.</p>` :
        `<p>Nexus provides direct API downloads for Premium accounts and files that allow direct downloads. Free accounts must approve other downloads on the Nexus website.</p>`}
      <details class="nexus-link-fallback"><summary>${received ? "Request a new link" : "Approve download on Nexus"}</summary>
      <p>Open the file and select <strong>Mod Manager Download</strong>. If prompted, select <strong>Slow Download</strong>, then allow your browser to open Juniboot.</p>
      ${button("Open file on Nexus", "", "nexus-open", `data-section="file" data-id="${modId}" data-file="${fileId}"`)}
      <label for="nexus-ticket">Mod Manager Download link</label>
      <input class="field" id="nexus-ticket" name="ticket" type="password" autocomplete="off" spellcheck="false" maxlength="4096">
      <p>Paste a fresh <code>nxm://</code> link, or use Manual Download and add the archive through Mods → Import archive.</p></details>
      <p class="nexus-progress" role="status" hidden></p>
      <p class="dialog-error" role="alert" hidden></p>
    </div>
    <div class="dialog-actions">${button("Cancel", "", "close-dialog")}
      ${nexusBrowse.account
        ? `${received && !nexusBrowse.approval.destination && !nexusBrowse.approval.update ? button("Save file", "", "nexus-ticket-save") : ""}
          <button class="button ${received ? "primary" : ""}" type="submit" id="nexus-ticket-continue" ${received ? "" : "hidden"}><span>Continue download</span></button>`
        : button("Connect Nexus", "", "nexus-account", "", "primary")}</div>
  </form>`;
  if (!dialog.open) showDialog(dialog);
}

async function downloadNexusFile(request, managerLink = null) {
  const progress = document.querySelector("#nexus-ticket-dialog[open] .nexus-progress")
    || document.querySelector("#nexus-files-dialog[open] .nexus-progress");
  nexusBrowse.activeDownload = { ...request, progress };
  let response;
  try {
    response = await api("nexus_download", { ...request, managerLink });
  } finally {
    nexusBrowse.activeDownload = null;
    if (progress) progress.hidden = true;
  }
  if (response.status === "needsApproval") {
    nexusBrowse.approval = request;
    showNexusApproval();
    return;
  }
  closeDialog(document.querySelector("#nexus-ticket-dialog"));
  if (nexusBrowse.incoming?.modId === request.modId && nexusBrowse.incoming.fileId === request.fileId) nexusBrowse.incoming = null;
  nexusBrowse.approval = null;
  if (response.status === "imported") {
    if (request.update) {
      await reload();
      toast(request.update.profile ? "Mod updated in the selected profile" : "New version added to your library");
    } else {
      await reload();
      toast(response.result.added ? "Mod added to your library" : "This version is already in your library");
    }
    refreshNexusUpdates(true);
  }
  if (response.status === "saved") toast("File saved");
}

function showNexusProgress([modId, fileId, received, total]) {
  const active = nexusBrowse.activeDownload;
  if (!active?.progress || active.modId !== modId || active.fileId !== fileId) return;
  const amount = total ? `${Math.floor(received / total * 100)}%`
    : `${(received / (1024 * 1024)).toLocaleString("en-US", { maximumFractionDigits: 1 })} MB`;
  active.progress.hidden = false;
  active.progress.textContent = `Downloading… ${amount}`;
}

async function checkNexusLink() {
  if (!state.data) return;
  try {
    const incoming = await api("nexus_pending");
    if (!incoming) return;
    nexusBrowse.incoming = incoming;
    const pending = nexusBrowse.approval;
    if (pending?.modId !== incoming.modId || pending.fileId !== incoming.fileId) {
      nexusBrowse.approval = { ...incoming, destination: null };
    }
    showNexusApproval();
  } catch (error) {
    toast(error, true);
  }
}

function chooseNexusFile(modId, fileId) {
  const fallback = `nexus-${modId}-${fileId}`;
  const original = nexusBrowse.files.find((item) => item.fileId === fileId)?.fileName || fallback;
  const name = original.replace(/[<>:"/\\|?*\x00-\x1f]/g, "-").replace(/^\.+|[. ]+$/g, "");
  return api("choose_path", { kind: "nexus", name: name || fallback });
}

const nexusActions = {
  "nexus-account": (_, trigger) => openNexusAccount(trigger),
  "nexus-disconnect": async () => {
    await api("nexus_disconnect");
    closeDialog(document.querySelector("#nexus-account-dialog"));
    await updateNexusAccount(null);
    toast("Nexus account disconnected");
  },
  "nexus-open": ({ section, id, file }) => api("nexus_open", {
    section, modId: id ? Number(id) : null, fileId: file ? Number(file) : null,
  }),
  "nexus-retry": () => loadNexusPage(nexusBrowse.page),
  "nexus-page": ({ direction }) => loadNexusPage(nexusBrowse.page + Number(direction), true),
  "nexus-files": ({ id, latest }) => {
    const item = nexusBrowse.items.find((candidate) => candidate.id === Number(id));
    if (item) return showNexusFiles(item, latest === "true" ? "latest" : "files");
  },
  "nexus-retry-files": () => showNexusFiles(nexusBrowse.selected, nexusBrowse.intent, nexusBrowse.update),
  "nexus-check-updates": () => checkNexusUpdates(true),
  "nexus-update": ({ key }) => {
    const installed = catalog().mods.find((item) => item.key === key);
    const update = nexusUpdates.report?.items.find((item) => item.key === key);
    if (installed && update) return showNexusFiles({ name: installed.name, id: update.modId }, "update", {
      key, profile: active()?.enabled.includes(key) ? active().key : null,
    });
  },
  "nexus-apply-update": ({ file }) => downloadNexusFile({
    modId: nexusBrowse.selected.id, fileId: Number(file), destination: null, update: nexusBrowse.update,
  }),
  "nexus-ticket-save": async () => {
    const request = nexusBrowse.approval;
    const destination = await chooseNexusFile(request.modId, request.fileId);
    if (!destination) return;
    const field = document.querySelector("#nexus-ticket");
    const link = field.value.trim() || null;
    field.value = "";
    await downloadNexusFile({ ...request, destination }, link);
  },
  "nexus-download": async ({ file, save }) => {
    const fileId = Number(file);
    const modId = nexusBrowse.selected.id;
    let destination = null;
    if (save === "true") {
      destination = await chooseNexusFile(modId, fileId);
      if (!destination) return;
    }
    await downloadNexusFile({ modId, fileId, destination, update: null });
  },
};

function nexusUpdateStatus() {
  if (nexusUpdates.loading) return "Checking for updates…";
  if (nexusUpdates.error) return esc(nexusUpdates.error);
  const report = nexusUpdates.report;
  if (!report) return "";
  if (report.items.length === 1) return "1 update available";
  if (report.items.length) return `${report.items.length} updates available`;
  if (report.failed) return "Some versions could not be checked. Try again later.";
  return report.checked ? "Your linked mods are up to date" : "Update checks are available for mods linked to Nexus";
}

function refreshNexusUpdates(force = false) {
  if (launcherPreferences.get("autoNexusUpdates")) void checkNexusUpdates(force);
}

function scheduleNexusUpdates() {
  clearInterval(state.nexusUpdateTimer);
  state.nexusUpdateTimer = null;
  if (!launcherPreferences.get("autoNexusUpdates")) return;
  refreshNexusUpdates();
  state.nexusUpdateTimer = setInterval(() => {
    if (!document.hidden) refreshNexusUpdates();
  }, 30 * 60 * 1000);
}

async function checkNexusUpdates(force = false) {
  if (nexusUpdates.loading) {
    nexusUpdates.refreshAfter ||= force;
    return;
  }
  if (!force && Date.now() - nexusUpdates.checkedAt < 30 * 60 * 1000) return;
  const refresh = () => {
    const status = document.querySelector("#nexus-update-status");
    if (status) status.innerHTML = nexusUpdateStatus();
  };
  nexusUpdates.loading = true;
  nexusUpdates.error = "";
  refresh();
  try {
    nexusUpdates.report = await api("nexus_updates");
    nexusUpdates.checkedAt = Date.now();
  } catch (error) {
    nexusUpdates.error = nexusError(error);
  } finally {
    nexusUpdates.loading = false;
    refresh();
    const list = document.querySelector("#mods-list");
    if (list) {
      const focused = list.contains(document.activeElement) ? document.activeElement?.id : null;
      list.innerHTML = modRows();
      if (focused) document.getElementById(focused)?.focus({ preventScroll: true });
    }
    if (nexusUpdates.refreshAfter) {
      nexusUpdates.refreshAfter = false;
      void checkNexusUpdates(true);
    }
  }
}

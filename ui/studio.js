const studio = (() => {
  const files = ["src/lib.rs", "Cargo.toml"];
  const templates = [
    ["starter", "Startup log", "Write to the Juniboot log when Stardew starts."],
    ["morning", "Morning greeting", "Show a HUD message on a new day, with a toggle in F8."],
    ["command", "Chat command", "Add a chat command that gives Wood, with a quantity setting in F8."],
    ["workshop", "Farm Ledger", "Track farm days in the save, localize messages, and react to entering town."],
  ];
  const targets = [
    ["x86_64-apple-darwin", "macOS · Intel"],
    ["aarch64-apple-darwin", "macOS · Apple Silicon"],
    ["x86_64-pc-windows-msvc", "Windows · x64"],
    ["aarch64-pc-windows-msvc", "Windows · ARM64"],
    ["x86_64-unknown-linux-gnu", "Linux · x64"],
    ["aarch64-unknown-linux-gnu", "Linux · ARM64"],
  ];
  let data, selected, target, job, outcome, error, loadError;
  let file = files[0];
  let targetSelected = false;
  const drafts = new Map();
  const project = () => data?.projects.find(({ id }) => id === selected);
  const documents = () => drafts.get(selected);
  const documentState = () => documents()?.get(file);
  const dirty = (doc) => doc && doc.text !== doc.saved;
  const refreshView = () => { if (state.page === "studio") render(); };
  const errorText = (error) => String(error?.message || error);
  const makeDocument = (doc) => ({ ...doc, saved: doc.text });
  const testAllowed = () => Boolean(state.data.isolationSupported && data?.gameTarget && target === data.gameTarget);
  const operation = { check: "Checking…", build: "Building…", play: "Building test mod…", export: "Building ZIP…" };

  async function enter() {
    try {
      loadError = null;
      data = await api("studio_catalog");
      if (!targetSelected) target = data.gameTarget || data.toolchainTarget;
      if (!project() && data.projects.length) await select(data.projects[0].id);
    } catch (error) {
      loadError = errorText(error);
    } finally {
      refreshView();
    }
  }

  async function select(id) {
    selected = id;
    file = files[0];
    outcome = error = null;
    await load(id, file);
  }

  async function load(id, name, replace = false) {
    if (!drafts.has(id)) drafts.set(id, new Map());
    const docs = drafts.get(id);
    if (!replace && docs.has(name)) return;
    const value = await api("studio_read", { id, file: name });
    docs.set(name, makeDocument(value));
  }

  function showCreate() {
    const dialog = root.querySelector("#studio-create-dialog");
    dialog.innerHTML = `<form id="studio-create-form">
      <div class="dialog-head"><h2 id="studio-create-heading">New Rust mod</h2>${iconButton("Close", "close", "close-dialog")}</div>
      <div class="dialog-body">
        <label for="studio-name">Name</label>
        <input id="studio-name" class="field" name="name" required maxlength="80" placeholder="Farm Notes">
        <label for="studio-id">Mod ID</label>
        <input id="studio-id" class="field" name="id" required maxlength="64" pattern="[a-z][a-z0-9._\\-]*" placeholder="author.farm-notes" autocapitalize="off" spellcheck="false">
        <fieldset class="studio-templates">
          <legend>Template</legend>
          ${templates.map(([value, name, help], index) => `<label class="studio-template">
            <input type="radio" name="template" value="${value}" ${index === 0 ? "checked" : ""}>
            <span><strong>${name}</strong><small>${help}</small></span>
          </label>`).join("")}
        </fieldset>
        <p class="dialog-error" role="alert" hidden></p>
      </div>
      <div class="dialog-actions">${button("Cancel", "", "close-dialog")}<button class="button primary" type="submit"><span>Create project</span></button></div>
    </form>`;
    showDialog(dialog);
    dialog.querySelector("#studio-name").focus();
  }

  async function create(form) {
    const fields = Object.fromEntries(new FormData(form));
    const created = await api("studio_create", fields);
    data = await api("studio_catalog");
    if (!targetSelected) target = data.gameTarget || data.toolchainTarget;
    await select(created.id);
    closeDialog(form.closest("dialog"));
    refreshView();
    root.querySelector("#studio-editor")?.focus({ preventScroll: true });
  }

  async function saveAll(id) {
    for (const [file, doc] of drafts.get(id) || []) {
      if (!dirty(doc)) continue;
      const text = doc.text;
      const saved = await api("studio_save", { id, file, text, revision: doc.revision });
      Object.assign(doc, { revision: saved.revision, saved: saved.text });
    }
  }

  async function build(mode) {
    const id = selected;
    if (job || !id) return;
    job = mode;
    error = null;
    refreshView();
    try {
      let destination = null;
      if (mode === "export") {
        destination = await api("choose_path", { kind: "export", name: `${id}-${target}.zip` });
        if (!destination) return;
      }
      await saveAll(id);
      outcome = { ...await api("studio_build", { id, target, mode, destination }), mode, destination };
    } catch (problem) {
      error = errorText(problem);
    } finally {
      job = null;
      refreshView();
    }
  }

  function commandName(id) { return id.replace(/[.-]/g, "_"); }

  function view() {
    const heading = pageHeading("Mod Studio", button("New Rust mod", "plus", "studio-create", data ? "" : "disabled", "primary"));
    if (!data) return `${heading}<section class="studio-empty" role="status">${loadError
      ? `<p>${esc(loadError)}</p>${button("Retry", "", "studio-retry")}` : "<p>Loading projects…</p>"}</section>`;
    if (!project()) return `${heading}<section class="studio-empty panel">
      <h2>Create a native Rust mod</h2>
      <p>Start from a working template, edit the source, then test the mod in a separate Stardew save.</p>
      ${button("Create a project", "plus", "studio-create", "", "primary")}
    </section>`;

    const activeProject = project();
    const doc = documentState();
    const disabled = job ? "disabled" : "";
    const action = (label, graphic, mode, off, variant) => button(
      job === mode ? operation[mode] : label, graphic, "studio-build",
      `data-mode="${mode}" ${off ? "disabled" : ""}`, variant
    );
    const runHelp = !state.data.isolationSupported ? "Isolated test play is available on macOS and Linux."
      : !data.gameTarget ? "Choose your Stardew installation in Settings to enable test play."
      : target !== data.gameTarget ? `Test play requires ${data.gameTarget}.` : "";
    return `${heading}
      <section class="studio-workspace" aria-label="Rust project">
        <div class="studio-controls">
          <label for="studio-project">Project<select id="studio-project" class="field" data-choice="studio-project" ${disabled}>
            ${data.projects.map((item) => `<option value="${esc(item.id)}" ${item.id === selected ? "selected" : ""}>${esc(item.name)} · ${esc(item.id)}</option>`).join("")}
          </select></label>
          <label for="studio-target">Build target<select id="studio-target" class="field" data-choice="studio-target" ${disabled}>
            ${targets.map(([value, name]) => `<option value="${value}" ${target === value ? "selected" : ""}>${name}${data.gameTarget === value ? " · installed game" : ""}</option>`).join("")}
          </select></label>
          <div class="studio-toolbar">
            ${action("Check", "check", "check", job, "")}
            ${action("Build", "", "build", job, "")}
            ${action("Export ZIP", "export", "export", job, "")}
            ${action("Build &amp; play", "play", "play", job || !testAllowed() || isRunning(), "primary")}
          </div>
          ${runHelp ? `<p class="studio-note">${esc(runHelp)}${!data.gameTarget && state.data.isolationSupported ? ` ${button("Settings", "", "navigate", 'data-page="settings"', "quiet")}` : ""}</p>` : ""}
        </div>

        <section class="studio-source" aria-label="Source editor">
          <div class="studio-filebar">
            <div class="studio-files" aria-label="Project files">${files.map((name) =>
              button(name, "", "studio-file", `data-file="${name}" aria-pressed="${name === file}" ${disabled}`, "quiet")
            ).join("")}</div>
            <div class="studio-file-actions">
              ${button("Reload file", "", "studio-reload", disabled, "quiet")}
              ${button("Save", "", "studio-save", disabled, "quiet")}
              ${button("Open folder", "folder", "studio-open", disabled, "quiet")}
            </div>
          </div>
          ${doc ? `<textarea id="studio-editor" aria-label="Edit ${file}" spellcheck="false" autocapitalize="off" autocorrect="off" wrap="off" ${job ? "readonly" : ""}>\n${esc(doc.text)}</textarea>`
            : `<p class="studio-note" role="status">${error ? "File unavailable" : "Loading source…"}</p>`}
          <div class="studio-file-status"><span id="studio-dirty">${!doc ? "" : dirty(doc) ? "Unsaved changes" : "Saved"}</span><span id="studio-cursor">Line 1, column 1</span></div>
        </section>

        <section class="studio-output" aria-labelledby="studio-output-heading">
          <div class="studio-output-heading"><h2 id="studio-output-heading">Build output</h2>
            <div class="studio-toolbar">${jumpLocation() ? button("Go to error", "", "studio-jump", disabled, "quiet") : ""}
            ${button("Game log", "terminal", "navigate", 'data-page="logs"', "quiet")}</div>
          </div>
          <div aria-live="polite">${output()}</div>
        </section>

        <details class="studio-reference">
          <summary>Rust SDK quick reference</summary>
          <dl>
            <dt><code>Mod::initialize</code></dt><dd>Register settings and chat commands. Players edit settings in F8.</dd>
            <dt><code>Mod::EVENTS</code></dt><dd>Subscribe with <code>listen::SAVE_LOADED</code>, <code>listen::DAY_STARTED</code> or another SDK event. Subscribe to <code>listen::TICK</code> only if the mod needs it.</dd>
            <dt><code>Game::snapshot()</code></dt><dd>Capture screen, world, player, day, time, money, and tile in one call.</dd>
            <dt><code>Game::read_save()</code></dt><dd>Read or write your mod’s data in the host farm save with <code>Game::write_save()</code>.</dd>
            <dt><code>Game::hud()</code> and <code>Game::give_item()</code></dt><dd>Show a message or give an item by its qualified ID, such as <code>(O)388</code> for Wood.</dd>
          </dl>
          ${["command", "workshop"].includes(activeProject.template) ? `<p>In a loaded save, open Stardew chat and enter <code>/${esc(commandName(selected))}</code>.</p>` : ""}
          <p>Open the project folder for the full SDK in <code>sdk/src/lib.rs</code>. Set the release version in <code>Cargo.toml</code>.</p>
        </details>
      </section>`;
  }

  function output() {
    if (job) return `<p class="studio-note" role="status">${operation[job]}</p>`;
    if (error) return `<p class="studio-note studio-error" role="alert">${esc(error)}</p>`;
    if (!outcome) return '<p class="studio-note">Run Check to see Cargo diagnostics.</p>';
    let label = !outcome.ok ? "Cargo reported errors" : {
      check: "Check passed", build: "Native package built", play: "Test launch requested", export: "ZIP exported",
    }[outcome.mode];
    return `<p class="studio-note ${outcome.ok ? "" : "studio-error"}"><strong>${label}</strong> · <code>${esc(outcome.target)}</code></p>
      ${outcome.diagnostics ? `<pre tabindex="0">${esc(outcome.diagnostics)}</pre>` : ""}
      ${outcome.destination && outcome.ok ? `<p class="studio-note"><code>${esc(outcome.destination)}</code></p>` : ""}`;
  }

  function jumpLocation() {
    const result = outcome?.diagnostics.match(/--> (src\/lib\.rs|Cargo\.toml):(\d+):(\d+)/);
    return result && [result[1], Number(result[2]), Number(result[3])];
  }

  async function onAction(action, trigger) {
    if (job) return;
    try {
      switch (action) {
        case "studio-create": showCreate(); break;
        case "studio-retry": await enter(); break;
        case "studio-build": await build(trigger.dataset.mode); break;
        case "studio-open": await api("studio_open", { id: selected }); break;
        case "studio-file":
          file = trigger.dataset.file;
          error = null;
          refreshView();
          await load(selected, file);
          refreshView();
          break;
        case "studio-reload":
          if (dirty(documentState()) && !window.confirm("Discard your unsaved edits and reload this file from disk?")) break;
          await load(selected, file, true);
          error = null;
          refreshView();
          break;
        case "studio-save":
          await saveAll(selected);
          error = null;
          updateDirty();
          toast("Project saved");
          break;
        case "studio-jump": {
          const [name, row, column] = jumpLocation();
          file = name;
          await load(selected, file);
          refreshView();
          const editor = root.querySelector("#studio-editor");
          const lines = editor.value.split("\n");
          const position = lines.slice(0, row - 1).reduce((total, line) => total + line.length + 1, 0) + column - 1;
          editor.focus();
          editor.setSelectionRange(position, position);
          editor.scrollTop = Math.max(0, row - 4) * parseFloat(getComputedStyle(editor).lineHeight);
          updateCursor(editor);
          break;
        }
      }
    } catch (problem) {
      error = errorText(problem);
      toast(error, true);
      refreshView();
    }
  }

  async function onChange(field) {
    if (job) return;
    if (field.dataset.choice === "studio-target") {
      target = field.value;
      targetSelected = true;
      outcome = error = null;
      refreshView();
      return;
    }
    try { await select(field.value); }
    catch (problem) { error = errorText(problem); }
    refreshView();
  }

  function updateDirty() {
    const label = root.querySelector("#studio-dirty");
    if (label) label.textContent = dirty(documentState()) ? "Unsaved changes" : "Saved";
  }

  function updateCursor(editor) {
    const value = editor.value.slice(0, editor.selectionStart);
    const line = value.split("\n").length;
    const column = value.length - value.lastIndexOf("\n");
    const cursor = root.querySelector("#studio-cursor");
    if (cursor) cursor.textContent = `Line ${line}, column ${column}`;
  }

  function onInput(editor) {
    if (editor.id !== "studio-editor" || !documentState()) return;
    documentState().text = editor.value;
    updateDirty();
    updateCursor(editor);
  }

  function onKey(event) {
    if (state.page !== "studio" || !project()) return;
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
      event.preventDefault();
      if (!state.busy && !job) void perform(() => onAction("studio-save"));
    }
    const editor = event.target;
    if (editor.id !== "studio-editor" || editor.readOnly) return;
    if (event.key === "Tab" && !event.shiftKey && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      editor.setRangeText("    ", editor.selectionStart, editor.selectionEnd, "end");
      onInput(editor);
    }
  }

  function syncStatus() {
    const control = root.querySelector('[data-action="studio-build"][data-mode="play"]');
    if (control) {
      control.disabled = Boolean(job || !testAllowed() || isRunning());
      const label = control.querySelector("span");
      if (label) label.textContent = job === "play" ? operation.play
        : isRunning() ? "Game running" : "Build & play";
    }
    const editor = root.querySelector("#studio-editor");
    if (editor) updateCursor(editor);
  }

  window.addEventListener("beforeunload", (event) => {
    if ([...drafts.values()].some((docs) => [...docs.values()].some(dirty))) event.preventDefault();
  });

  return { view, enter, create, onAction, onChange, onInput, onKey, syncStatus, updateCursor };
})();

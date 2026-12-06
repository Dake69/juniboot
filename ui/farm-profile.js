let farmProfileData;
let farmProfileRequest;
let farmProfileRefreshQueued = false;
let farmSceneData;
let farmSceneRevision;
let farmSceneRequest;
let farmerFacingAway = false;

function farmPlaytime(milliseconds) {
  const minutes = Math.floor(milliseconds / 60000);
  if (minutes === 0) return "<1 min";
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)}h ${minutes % 60}m`;
}

function farmGold(value) {
  return value == null ? "Unavailable" : `${value.toLocaleString("en-US")} g`;
}

function farmAge(daysElapsed) {
  if (daysElapsed == null) return "Unavailable";
  const years = Math.floor(daysElapsed / 112);
  const days = daysElapsed % 112;
  return `${years} ${years === 1 ? "year" : "years"} · ${days} ${days === 1 ? "day" : "days"}`;
}

function farmPortrait(avatar, size) {
  return avatar?.portraitPng
    ? `<img src="data:image/png;base64,${esc(avatar.portraitPng)}" width="${size}" height="${size}" alt="">`
    : icon("profile", Math.round(size / 2));
}

function farmSidebarIdentity() {
  const avatar = farmProfileData?.summary?.avatar;
  return `<span class="sidebar-portrait">${farmPortrait(avatar, 32)}</span>
    <span class="sidebar-profile__label">Farm profile${avatar ? `<small>${esc(avatar.name)}</small>` : ""}</span>`;
}

function farmStage(summary, revision) {
  const { farm } = summary;
  const scene = farmSceneData;
  const map = scene ? `data:image/png;base64,${esc(scene.mapPng)}` : "";
  const date = farm.date ? `<p>${esc(farm.date.season)} ${esc(farm.date.day)}, Year ${esc(farm.date.year)}</p>` : "";
  const partner = farm.household?.partner;
  const stats = [
    ["sun", "In-game time", farmAge(farm.daysElapsed)],
    ["check", "Achievements", farm.achievements ?? "Unavailable"],
    ["profile", "Farmhands", farm.household?.farmhands.join(", ") || (farm.household ? "Solo farm" : "Unavailable")],
    ["profile", partner?.roommate ? "Roommate" : "Spouse", partner?.name ?? (farm.household ? "Single" : "Unavailable")],
  ];
  const ground = scene
    ? `<img class="farm-stage__map" src="${map}" width="${esc(scene.width)}" height="${esc(scene.height)}" alt="Full map of ${esc(farm.name)}">
      <button type="button" class="farm-stage__farmer" data-action="farm-turn" aria-label="Turn farmer around" aria-pressed="${farmerFacingAway}">
        <span class="farm-stage__sprite"><img src="data:image/png;base64,${esc(farmerFacingAway ? scene.walkAwayPng : scene.walkPng)}" width="128" height="48" alt=""></span>
        <span class="farm-stage__turn">${icon("refresh", 14)} Turn</span>
      </button>`
    : revision && farmSceneData === undefined
      ? '<p class="farm-stage__empty" role="status">Loading the farm scene…</p>'
      : `<div class="farm-stage__empty"><p>Stardew Valley briefly opens a copy of this save to draw the scene.</p>
        ${button("Render farm", "game", "farm-render", isRunning() ? "disabled" : "", "primary")}</div>`;

  return `<section class="farm-stage" aria-labelledby="farm-stage-title">
    ${scene ? `<img class="farm-stage__backdrop" src="${map}" alt="" aria-hidden="true">` : ""}
    <header class="farm-stage__top">
      <div class="farm-plaque farm-plaque--name">${icon("home", 22)}<div><h1 id="farm-stage-title" tabindex="-1">${esc(farm.name)}</h1>${date}</div></div>
      <div class="farm-plaque farm-plaque--gold"><i class="farm-gold-coin" aria-hidden="true"></i>
        <div><span>${farm.separateWallets ? "Personal gold" : "Farm gold"}</span><strong>${farmGold(farm.balance)}</strong></div>
      </div>
    </header>
    <div class="farm-stage__ground">${ground}</div>
    <dl class="farm-stage__stats">${stats.map(([glyph, label, value]) => `<div class="farm-plaque">${icon(glyph, 20)}
      <div><dt>${label}</dt><dd>${esc(value)}</dd></div></div>`).join("")}</dl>
  </section>`;
}

function farmProfileContents() {
  if (farmProfileData === undefined) return '<p class="account-detail" role="status">Reading Stardew Valley saves…</p>';
  if (!farmProfileData) return '<p class="account-error" role="alert">Could not read the farm profile. Reopen Settings to try again.</p>';
  const { summary, webAvailable, sceneRevision } = farmProfileData;
  if (!summary) return '<p class="account-detail">Once you save a day in Stardew Valley, your farmer and farm will appear here.</p>';
  const { avatar, farm } = summary;
  const date = farm.date ? `${farm.date.season} ${farm.date.day}, Year ${farm.date.year}` : "Unavailable";
  const actions = `<div class="actions">
    ${webAvailable ? button("Open web profile", "chevron", "farm-web-profile", "", "primary") : ""}
    ${button("Export farm profile", "export", "farm-export")}
  </div>`;
  if (state.page === "farm") {
    return `${farmStage(summary, sceneRevision)}
      <div class="farm-scene-footer"><p class="account-detail">${esc(avatar.name)} · ${esc(farmPlaytime(farm.playedMilliseconds))} played
        · ${farmGold(farm.lifetimeEarnings)} earned</p>${actions}</div>`;
  }
  return `<div class="farm-summary">
    <div>
      <div>
        <p class="account-detail">Farmer</p>
        <p class="account-name">${esc(avatar.name)}</p>
        <p class="account-detail">${esc(farmPlaytime(avatar.playedMilliseconds))} played</p>
      </div>
    </div>
    <div class="farm-summary__farm">
      <p class="account-detail">Highest-earning farm</p>
      <h3 class="account-name">${esc(farm.name)}</h3>
      <dl>
        <div><dt>In-game date</dt><dd>${esc(date)}</dd></div>
        <div><dt>Time played</dt><dd>${esc(farmPlaytime(farm.playedMilliseconds))}</dd></div>
        <div><dt>Gold balance</dt><dd>${farmGold(farm.balance)}</dd></div>
        <div><dt>Lifetime earnings</dt><dd>${farmGold(farm.lifetimeEarnings)}</dd></div>
      </dl>
    </div>
  </div>${actions}`;
}

function farmProfilePanel(inSettings = true) {
  return `<section ${inSettings ? 'class="panel settings-panel account-panel" aria-labelledby="farm-profile-heading"' : 'aria-label="Save summary"'}>
    ${inSettings ? settingHeader("farm-profile-heading", "Farm profile", "profile") : ""}
    <div id="farm-profile-contents">${farmProfileContents()}</div>
  </section>`;
}

function resetFarmProfile() {
  farmProfileRequest = undefined;
  farmProfileData = undefined;
  farmProfileRefreshQueued = false;
  farmSceneData = undefined;
  farmSceneRevision = undefined;
  farmSceneRequest = undefined;
  farmerFacingAway = false;
}

function loadFarmScene() {
  const revision = farmProfileData?.sceneRevision;
  if (state.page !== "farm" || !revision || farmSceneRequest || farmSceneData !== undefined) return;
  const request = api("read_farm_scene");
  farmSceneRequest = request;
  void request.catch(() => null).then(result => {
    if (farmSceneRequest !== request) return;
    farmSceneRequest = undefined;
    farmSceneData = result;
    const contents = document.querySelector("#farm-profile-contents");
    if (contents && state.page === "farm") contents.innerHTML = farmProfileContents();
  });
}

function loadFarmProfile(refresh = false) {
  if (!document.querySelector("#sidebar-farm-profile")) return;
  if (farmProfileRequest) {
    farmProfileRefreshQueued ||= refresh;
    return;
  }
  if (!refresh && farmProfileData !== undefined) return;
  const request = api("farm_profile");
  farmProfileRequest = request;
  void request.catch(() => null).then(result => {
    if (farmProfileRequest !== request) return;
    farmProfileData = result;
    farmProfileRequest = undefined;
    if (result?.sceneRevision !== farmSceneRevision) {
      farmSceneRevision = result?.sceneRevision;
      farmSceneData = undefined;
      farmSceneRequest = undefined;
      farmerFacingAway = false;
    }
    const sidebarProfile = document.querySelector("#sidebar-farm-profile");
    if (sidebarProfile) sidebarProfile.innerHTML = farmSidebarIdentity();
    const contents = document.querySelector("#farm-profile-contents");
    if (contents) contents.innerHTML = farmProfileContents();
    loadFarmScene();
    if (farmProfileRefreshQueued) {
      farmProfileRefreshQueued = false;
      loadFarmProfile(true);
    }
  });
}

const farmProfileActions = {
  "farm-turn": (_, control) => {
    if (!farmSceneData?.walkAwayPng) return;
    farmerFacingAway = !farmerFacingAway;
    control.setAttribute("aria-pressed", String(farmerFacingAway));
    control.querySelector("img").src = `data:image/png;base64,${farmerFacingAway ? farmSceneData.walkAwayPng : farmSceneData.walkPng}`;
  },
  "farm-render": () => api("render_farm_scene"),
  "farm-web-profile": () => api("open_farm_profile"),
  "farm-export": async () => {
    if (await api("export_farm_profile")) toast("Farm profile exported");
  },
};

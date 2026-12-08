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

function farmPortrait(avatar, size) {
  return avatar?.portraitPng
    ? `<img src="data:image/png;base64,${esc(avatar.portraitPng)}" width="${size}" height="${size}" alt="" draggable="false">`
    : icon("profile", Math.round(size / 2));
}

function farmSidebarIdentity() {
  const avatar = farmProfileData?.summary?.avatar;
  return `<span class="sidebar-portrait">${farmPortrait(avatar, 32)}</span>
    <span class="sidebar-profile__label">Farm profile${avatar ? `<small>${esc(avatar.name)}</small>` : ""}</span>`;
}

const farmResidentRoles = {
  farmhand: "Farmhand",
  playerSpouse: "Spouse · Player",
  playerRoommate: "Roommate · Player",
  spouse: "Spouse",
  roommate: "Roommate",
  pet: "Pet",
};

function farmRoster(residents) {
  if (!residents?.length) return "";
  return `<aside class="farm-roster" aria-labelledby="farm-roster-title">
    <header class="farm-roster__heading">
      <h3 id="farm-roster-title">On the farm</h3>
      <span>${residents.length} ${residents.length === 1 ? "resident" : "residents"}</span>
    </header>
    <ul class="farm-roster__list" role="list" tabindex="0" aria-labelledby="farm-roster-title">
      ${residents.map(resident => `<li class="farm-resident" data-role="${esc(resident.role)}">
        <span class="farm-resident__portrait" aria-hidden="true">${resident.portraitPng
          ? `<img src="data:image/png;base64,${esc(resident.portraitPng)}" width="32" height="32" alt="" draggable="false">`
          : resident.role === "pet" ? '<i class="farm-glyph farm-glyph--paw"></i>' : esc(Array.from(resident.name)[0])}</span>
        <div><strong>${esc(resident.name)}</strong><small>${farmResidentRoles[resident.role]}</small></div>
      </li>`).join("")}
    </ul>
  </aside>`;
}

function farmStage(summary, revision) {
  const { farm } = summary;
  const scene = farmSceneData;
  const map = scene ? `data:image/png;base64,${esc(scene.mapPng)}` : "";
  const date = farm.date ? `<p>${esc(farm.date.season)} ${esc(farm.date.day)}, Year ${esc(farm.date.year)}</p>` : "";
  const partner = farm.household?.partner;
  const stats = [
    ["clock", "Time on this farm", farmPlaytime(farm.playedMilliseconds)],
    ["medal", "Achievements", farm.achievements ?? "Unavailable"],
    ["people", "Farmhands", farm.household?.farmhands.join(", ") || (farm.household ? "Solo farm" : "Unavailable")],
    ["heart", partner?.roommate ? "Roommate" : "Spouse", partner?.name ?? (farm.household ? "Single" : "Unavailable")],
  ];
  const ground = scene
    ? `<div class="farm-stage__portrait" data-season="${esc(farm.date?.season.toLowerCase() ?? "")}">
        <div class="farm-stage__field" aria-hidden="true"></div>
        <button type="button" class="farm-stage__farmer" data-action="farm-turn" aria-label="Turn farmer around" aria-pressed="${farmerFacingAway}">
          <span class="farm-stage__sprite"><img src="data:image/png;base64,${esc(farmerFacingAway ? scene.walkAwayPng : scene.walkPng)}" width="128" height="48" alt="" draggable="false"></span>
          <span class="farm-stage__turn">Turn</span>
        </button>
      </div>
      <figure class="farm-stage__map-frame">
        <img class="farm-stage__map" src="${map}" width="${esc(scene.width)}" height="${esc(scene.height)}" alt="Full map of ${esc(farm.name)}">
      </figure>`
    : revision && farmSceneData === undefined
      ? '<p class="farm-stage__empty" role="status">Loading the farm scene…</p>'
      : `<div class="farm-stage__empty"><p>Stardew Valley briefly opens a copy of this save to draw the scene.</p>
        ${button("Render farm", "game", "farm-render", isRunning() ? "disabled" : "", "primary")}</div>`;

  return `<section class="farm-stage" aria-labelledby="farm-stage-title">
    <header class="farm-stage__top">
      <div class="farm-plaque farm-plaque--name"><i class="farm-glyph farm-glyph--sprout" aria-hidden="true"></i><div><h1 id="farm-stage-title" tabindex="-1">${esc(farm.name)}</h1>${date}</div></div>
      <div class="farm-plaque farm-plaque--gold"><i class="farm-gold-coin" aria-hidden="true"></i>
        <div><span>${farm.separateWallets ? "Personal gold" : "Farm gold"}</span><strong>${farmGold(farm.balance)}</strong></div>
      </div>
    </header>
    <div class="farm-stage__ground">${ground}${farmRoster(farm.household?.residents)}</div>
    <dl class="farm-stage__stats">${stats.map(([glyph, label, value]) => `<div class="farm-plaque"><i class="farm-glyph farm-glyph--${glyph}" aria-hidden="true"></i>
      <div><dt>${label}</dt><dd>${esc(value)}</dd></div></div>`).join("")}</dl>
  </section>`;
}

function farmProfileContents() {
  if (farmProfileData === undefined) return '<p class="account-detail" role="status">Reading Stardew Valley saves…</p>';
  if (!farmProfileData) return '<p class="account-error" role="alert">Could not read the farm profile. Reopen Settings to try again.</p>';
  const { summary, sceneRevision, perfection } = farmProfileData;
  if (!summary) return '<p class="account-detail">Once you save a day in Stardew Valley, your farmer and farm will appear here.</p>';
  const { avatar, farm } = summary;
  const sync = farmProfileData.sync;
  const date = farm.date ? `${farm.date.season} ${farm.date.day}, Year ${farm.date.year}` : "Unavailable";
  const exportAction = button("Export farm profile", "export", "farm-export");
  if (state.page === "farm") {
    return `${farmStage(summary, sceneRevision)}
      ${farmPerfectionSection(perfection)}
      <footer class="farm-scene-footer">
        <p class="account-detail">${perfectionPixel("coin")} <span>${esc(avatar.name)} · ${farmGold(farm.lifetimeEarnings)} earned</span></p>
        <div class="actions">
          ${sync ? button(sync.enabled ? "Pause farm sync" : "Sync this farm", "", "farm-sync", `data-farm="${esc(sync.farm)}" data-enable="${!sync.enabled}" title="${sync.enabled ? "Pause future uploads of this farm" : "Upload this farm, its household, and Perfection to your Juniboot profile"}"`) : ""}
          <button type="button" class="button quiet" data-action="farm-perfection-jump">${perfectionPixel("up")} <span>Perfection</span></button>
          <button type="button" class="button" data-action="farm-export">${perfectionPixel("export")} <span>Export farm profile</span></button>
        </div>
      </footer>`;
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
      <p class="account-detail">Best local save</p>
      <h3 class="account-name">${esc(farm.name)}</h3>
      <dl>
        <div><dt>In-game date</dt><dd>${esc(date)}</dd></div>
        <div><dt>Time played</dt><dd>${esc(farmPlaytime(farm.playedMilliseconds))}</dd></div>
        <div><dt>Gold balance</dt><dd>${farmGold(farm.balance)}</dd></div>
        <div><dt>Lifetime earnings</dt><dd>${farmGold(farm.lifetimeEarnings)}</dd></div>
      </dl>
    </div>
  </div><div class="actions">${exportAction}</div>`;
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

function enterFarmProfile(contents, sceneOnly = false) {
  watchPerfectionProgress(contents);
  if (motionReduced()) return;
  const scene = ".farm-stage__portrait, .farm-stage__map-frame";
  const targets = sceneOnly ? scene : `.farm-stage__top, ${scene}, .farm-roster, .farm-stage__stats > div`;
  contents.querySelectorAll(targets).forEach((element, index) => {
    motion(element, [
      { opacity: .52, transform: "translateY(7px)" },
      { opacity: 1, transform: "translateY(0)" },
    ], 215, Math.min(index * 24, 96));
  });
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
    if (contents && state.page === "farm") {
      contents.innerHTML = farmProfileContents();
      enterFarmProfile(contents, true);
    }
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
    if (contents) {
      const entering = state.page === "farm" && !contents.querySelector(".farm-stage");
      contents.innerHTML = farmProfileContents();
      if (entering) enterFarmProfile(contents);
      else watchPerfectionProgress(contents);
    }
    loadFarmScene();
    if (farmProfileRefreshQueued) {
      farmProfileRefreshQueued = false;
      loadFarmProfile(true);
    }
  });
}

function turnFarmAvatar(control, withMotion) {
  if (!farmSceneData?.walkAwayPng) return;
  farmerFacingAway = !farmerFacingAway;
  control.setAttribute("aria-pressed", String(farmerFacingAway));
  const sprite = control.querySelector(".farm-stage__sprite");
  sprite.querySelector("img").src = `data:image/png;base64,${farmerFacingAway ? farmSceneData.walkAwayPng : farmSceneData.walkPng}`;
  if (withMotion) motion(sprite, [
    { opacity: .72, transform: "scaleX(.82) translateY(3px)" },
    { opacity: 1, transform: "scaleX(1) translateY(0)" },
  ], 175);
  else animations.get(sprite)?.cancel();
}

const farmProfileActions = {
  "farm-render": () => api("render_farm_scene"),
  "farm-sync": async ({ farm, enable }, control) => {
    const enabled = enable === "true";
    control.disabled = true;
    try {
      await api("set_farm_sync", { farm, enabled });
      loadFarmProfile(true);
      toast(enabled ? "Cloud sync enabled for this farm" : "Future uploads of this farm are paused");
    } finally {
      control.disabled = false;
    }
  },
  "farm-perfection-jump": () => {
    const section = document.querySelector("#farm-perfection");
    section?.querySelector("h2").focus({ preventScroll: true });
    section?.scrollIntoView({ behavior: motionReduced() ? "instant" : "smooth" });
  },
  "farm-export": async () => {
    if (await api("export_farm_profile")) toast("Farm profile exported");
  },
};

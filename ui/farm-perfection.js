const perfectionGraphics = {
  "Produce & forage shipped": ["leaf", "moss"],
  "Obelisks": ["obelisk", "violet"],
  "Gold Clock": ["clock", "amber"],
  "Monster Slayer Hero": ["sword", "rose"],
  "Great Friends": ["heart", "rose"],
  "Farmer Level": ["sprout", "moss"],
  "Stardrops": ["star", "violet"],
  "Cooking recipes": ["cook", "amber"],
  "Crafting recipes": ["hammer", "clay"],
  "Fish caught": ["fish", "blue"],
  "Golden Walnuts": ["nut", "amber"],
  "Achievements": ["trophy", "amber"],
  "Museum donations": ["gem", "violet"],
  "Secret Notes": ["note", "blue"],
  "Journal Scraps": ["book", "blue"],
  "Island Upgrades": ["island", "moss"],
  "Earth Obelisk": ["leaf", "moss"],
  "Water Obelisk": ["wave", "blue"],
  "Desert Obelisk": ["sun", "amber"],
  "Island Obelisk": ["island", "moss"],
  "Farming": ["sprout", "moss"],
  "Mining": ["pick", "clay"],
  "Foraging": ["leaf", "moss"],
  "Fishing": ["fish", "blue"],
  "Combat": ["sword", "rose"],
};

let perfectionCategory = "";
let perfectionQuery = "";
let perfectionFilter = "all";

function farmPercent(basisPoints) {
  return `${(basisPoints / 100).toLocaleString("en-US", { maximumFractionDigits: 2 })}%`;
}

const perfectionFilters = [
  ["all", "All", "layers"],
  ["missing", "Missing", "alert"],
  ["done", "Completed", "check"],
];

function perfectionPixel(name, size = 16) {
  return `<svg class="perfection-pixel" aria-hidden="true" width="${size}" height="${size}"><use href="./assets/perfection-icons.svg#${name}"></use></svg>`;
}

function perfectionImage(png, loading = "eager") {
  return `<img src="data:image/png;base64,${esc(png)}" alt="" width="32" height="32" loading="${loading}">`;
}

function perfectionIcon(title, png = null, size = 20) {
  const [name, tone] = Object.hasOwn(perfectionGraphics, title) ? perfectionGraphics[title] : ["star", "amber"];
  return `<span class="perfection-icon" data-tone="${tone}">${png ? perfectionImage(png) : perfectionPixel(name, size)}</span>`;
}

function perfectionGoalCard(goal, selected) {
  const complete = goal.progress === 10000;
  return `<button type="button" class="perfection-card" data-action="farm-goal" data-title="${esc(goal.title)}" aria-pressed="${selected}" aria-controls="perfection-detail">
    <span class="perfection-card-top">${perfectionIcon(goal.title, goal.icon)}${perfectionPixel(complete ? "check" : "chevron", 16)}</span>
    <strong>${esc(goal.title)}</strong>
    <span class="perfection-card-meta"><span>${esc(goal.count ?? "")}</span><span>${goal.weight ? `${goal.weight}% of total` : farmPercent(goal.progress)}</span></span>
    <progress value="${goal.progress}" max="10000" aria-label="${esc(goal.title)} progress"></progress>
  </button>`;
}

function perfectionEntries(goal) {
  const query = perfectionQuery.trim().toLowerCase();
  return goal.entries.filter(entry =>
    (perfectionFilter === "all" || (perfectionFilter === "done" ? entry.done : entry.required && !entry.done))
    && (!query || `${entry.name} ${entry.detail ?? ""}`.toLowerCase().includes(query)));
}

function perfectionEntryList(goal, entries) {
  if (!entries.length) {
    const message = perfectionQuery.trim() ? "No entries match your search." :
      perfectionFilter === "missing" ? "Nothing missing in this collection." : "No completed entries yet.";
    return `<li class="perfection-empty">${perfectionPixel(perfectionQuery.trim() ? "search" : perfectionFilter === "missing" ? "check" : "archive", 21)}<span>${message}</span></li>`;
  }
  return entries.map(entry => {
    const [status, image] = entry.done ? ["Done", "check"] : entry.required ? ["Missing", "alert"] : ["Optional", "plus"];
    return `<li data-complete="${entry.done}">
      <span class="perfection-entry-icon">${(entry.icon || goal.icon) ? perfectionImage(entry.icon ?? goal.icon, "lazy") : perfectionIcon(Object.hasOwn(perfectionGraphics, entry.name) ? entry.name : goal.title, null, 16)}</span>
      <div><strong>${esc(entry.name)}</strong>${entry.detail ? `<small>${esc(entry.detail)}</small>` : ""}</div>
      <span class="perfection-status" data-status="${status.toLowerCase()}">${perfectionPixel(image, 13)} ${status}</span>
    </li>`;
  }).join("");
}

function perfectionGoalDetail(goal) {
  if (!goal) return "";
  const entries = perfectionEntries(goal);
  const completed = goal.entries.filter(entry => entry.done).length;
  const missing = goal.entries.filter(entry => entry.required && !entry.done).length;
  const totals = { all: goal.entries.length, missing, done: completed };
  const fullGoal = goal.title === "Stardrops" || goal.title === "Monster Slayer Hero";
  return `<header class="perfection-detail-header">
    ${perfectionIcon(goal.title, goal.icon)}
    <div><h3 id="perfection-detail-title" tabindex="-1">${esc(goal.title)}</h3>
      <p>${goal.weight ? `${goal.weight}% of total Perfection` : "Collection"}${goal.farmer ? ` · ${esc(goal.farmer)}` : ""}</p>
    </div>
    <button type="button" class="perfection-return" data-action="farm-goal-back">${perfectionPixel("chevron", 16)} Categories</button>
    ${fullGoal ? '<p class="perfection-rule">Complete every requirement to earn this goal’s score.</p>' : ""}
  </header>
  <div class="perfection-toolbar">
    <div class="perfection-filters" role="group" aria-label="Filter by completion">
      ${perfectionFilters.map(([value, name, image]) => `<button type="button" data-action="farm-goal-filter" data-filter="${value}" aria-pressed="${perfectionFilter === value}">
        ${perfectionPixel(image, 15)}<span>${name}</span><small>${totals[value]}</small></button>`).join("")}
    </div>
    <label class="perfection-search">${perfectionPixel("search", 17)}<input type="search" id="perfection-search" aria-label="Search collection" placeholder="Search collection" value="${esc(perfectionQuery)}"></label>
  </div>
  <p class="perfection-result" id="perfection-result" role="status">${entries.length} of ${goal.entries.length} entries</p>
  <ul class="perfection-entries" id="perfection-entries" role="list">${perfectionEntryList(goal, entries)}</ul>`;
}

function selectPerfectionGoal(title, withMotion, filter = "all") {
  const goal = farmProfileData?.perfection?.categories.find(category => category.title === title);
  const detail = document.querySelector("#perfection-detail");
  if (!goal || !detail) return;
  if (perfectionCategory !== title || filter === "missing") perfectionQuery = "";
  perfectionCategory = title;
  perfectionFilter = filter;
  for (const card of document.querySelectorAll(".perfection-card")) {
    card.setAttribute("aria-pressed", String(card.dataset.title === title));
  }
  detail.innerHTML = perfectionGoalDetail(goal);
  detail.querySelector("h3").focus({ preventScroll: true });
  detail.scrollIntoView({ block: "start", behavior: withMotion && !motionReduced() ? "smooth" : "instant" });
  if (withMotion) motion(detail.querySelector(".perfection-detail-header"), [
    { opacity: .56, transform: "translateY(5px)" }, { opacity: 1, transform: "translateY(0)" },
  ], 205);
}

const perfectionActions = {
  "farm-goal": (control, withMotion) => selectPerfectionGoal(control.dataset.title, withMotion),
  "farm-goal-review": (control, withMotion) => selectPerfectionGoal(control.dataset.title, withMotion, "missing"),
  "farm-goal-back": (_, withMotion) => {
    const selected = document.querySelector('.perfection-card[aria-pressed="true"]');
    selected?.focus({ preventScroll: true });
    selected?.scrollIntoView({ block: "center", behavior: withMotion && !motionReduced() ? "smooth" : "instant" });
  },
  "farm-goal-filter": (control, withMotion) => {
    perfectionFilter = control.dataset.filter;
    for (const item of control.parentElement.querySelectorAll("button")) {
      item.setAttribute("aria-pressed", String(item === control));
    }
    updatePerfectionResults(withMotion);
  },
};

function updatePerfectionResults(withMotion = false) {
  const goal = farmProfileData?.perfection?.categories.find(category => category.title === perfectionCategory);
  const list = document.querySelector("#perfection-entries");
  if (!goal || !list) return;
  const entries = perfectionEntries(goal);
  list.innerHTML = perfectionEntryList(goal, entries);
  document.querySelector("#perfection-result").textContent = `${entries.length} of ${goal.entries.length} entries`;
  if (withMotion) motion(list, [{ opacity: .6 }, { opacity: 1 }], 145);
}

function searchPerfection(query) {
  perfectionQuery = query;
  updatePerfectionResults();
}

let observedPerfectionScore;
const visitedPerfectionHeroes = new WeakSet();
const perfectionObserver = typeof IntersectionObserver === "function" ? new IntersectionObserver(records => {
  for (const record of records) {
    if (!record.isIntersecting) continue;
    const ring = record.target.querySelector(".perfection-score-fill");
    const length = ring.getAttribute("stroke-dasharray");
    motion(ring, [{ strokeDasharray: "0 10000" }, { strokeDasharray: length }], 280);
    visitedPerfectionHeroes.add(record.target);
    perfectionObserver.unobserve(record.target);
  }
}, { threshold: .6 }) : null;

function watchPerfectionProgress(container) {
  const score = container?.querySelector(".perfection-score");
  if (score === observedPerfectionScore) return;
  if (observedPerfectionScore) perfectionObserver?.unobserve(observedPerfectionScore);
  observedPerfectionScore = score;
  if (score && !visitedPerfectionHeroes.has(score)) perfectionObserver?.observe(score);
}

function farmPerfectionSection(report) {
  const goals = report?.categories ?? [];
  const selected = goals.find(goal => goal.title === perfectionCategory) ?? goals[0];
  perfectionCategory = selected?.title ?? "";
  const requirements = goals.filter(goal => goal.weight);
  const complete = requirements.filter(goal => goal.progress === 10000).length;
  const missingWeight = goal => goal.weight * (10000 - goal.progress);
  const next = requirements
    .filter(goal => goal.progress < 10000 && goal.entries.some(entry => entry.required && !entry.done))
    .sort((left, right) => missingWeight(right) - missingWeight(left))[0];
  const group = (name, image, categories) => categories.length ? `
    <div class="perfection-group">
      <h3>${perfectionPixel(image, 20)} ${name}</h3>
      <div class="perfection-cards">${categories.map(goal => perfectionGoalCard(goal, goal === selected)).join("")}</div>
    </div>` : "";
  return `<section class="farm-perfection" id="farm-perfection" aria-labelledby="farm-perfection-title">
    <header class="perfection-hero">
      <div class="perfection-intro">
        <h2 id="farm-perfection-title" tabindex="-1">${perfectionIcon("Stardrops", goals.find(goal => goal.title === "Stardrops")?.icon)} Perfection</h2>
        ${report ? `<p>${esc(report.catalog ?? "Stardew Valley")} <span aria-hidden="true">·</span> Best local save</p>
        ${next ? `<button type="button" class="perfection-review" data-action="farm-goal-review" data-title="${esc(next.title)}">${perfectionPixel("search")} Review missing entries ${perfectionPixel("chevron", 12)}</button>` : ""}`
        : "<p>Perfection data couldn’t be read from this save.</p>"}
      </div>
      ${report ? `<dl class="perfection-overview">
        <div>${perfectionPixel("check")}<dt>Goals complete</dt><dd>${complete}/${requirements.length}</dd></div>
        <div>${perfectionPixel("layers")}<dt>Base progress</dt><dd>${farmPercent(report.baseScore)}</dd></div>
        <div>${perfectionPixel("archive")}<dt>Waivers</dt><dd>${report.waivers}</dd></div>
      </dl>` : ""}
      ${report ? `<div class="perfection-score" aria-label="Total Perfection ${farmPercent(report.score)}">
        <svg viewBox="0 0 120 120" aria-hidden="true"><circle cx="60" cy="60" r="51"/><circle class="perfection-score-fill" cx="60" cy="60" r="51" pathLength="10000" stroke-dasharray="${report.score} 10000"/></svg>
        <strong>${farmPercent(report.score)}</strong><small>Total</small></div>` : ""}
    </header>
    ${report ? `
      ${group("Perfection goals", "star", requirements)}
      ${group("Collections", "archive", goals.filter(goal => !goal.weight))}
      ${selected ? `<div id="perfection-detail" class="perfection-detail" aria-labelledby="perfection-detail-title">${perfectionGoalDetail(selected)}</div>` : ""}
    ` : ""}
  </section>`;
}

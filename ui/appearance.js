const appearance = (() => {
  const key = "juniboot.theme";
  const themes = new Set(["system", "light", "dark"]);
  const system = matchMedia("(prefers-color-scheme: dark)");
  let preference = "system";

  try {
    const saved = localStorage.getItem(key);
    if (themes.has(saved)) preference = saved;
  } catch {
    // The launcher can still change its appearance for this session.
  }

  const resolved = () => preference === "system" ? (system.matches ? "dark" : "light") : preference;

  function apply() {
    document.documentElement.dataset.theme = resolved();
    document.dispatchEvent(new Event("juniboot:theme"));
  }

  system.addEventListener("change", () => {
    if (preference === "system") apply();
  });
  apply();

  return {
    get preference() { return preference; },
    get resolved() { return resolved(); },
    set(value) {
      if (!themes.has(value) || value === preference) return;
      preference = value;
      try {
        localStorage.setItem(key, value);
      } catch {
        // Keep the current preference when storage is unavailable.
      }
      apply();
    },
  };
})();

const launcherPreferences = (() => {
  const key = "juniboot.launcher-preferences";
  const defaults = {
    motion: "system", scenePaused: false, startupIntro: true, startPage: "home",
    startupReminder: true, gameReminder: true, autoNexusUpdates: true,
    defaultLoader: "juniboot", separateSaves: false,
  };
  const choices = {
    motion: ["system", "reduced"],
    startPage: ["home", "mods", "profiles", "logs"],
    defaultLoader: ["juniboot", "compatible", "smapi"],
  };
  const valid = (name, value) => choices[name]?.includes(value) ?? (typeof defaults[name] === "boolean" && typeof value === "boolean");
  const values = { ...defaults };

  try {
    values.scenePaused = localStorage.getItem("juniboot.scene-paused") === "true";
    const saved = JSON.parse(localStorage.getItem(key)) || {};
    for (const name of Object.keys(defaults)) {
      if (valid(name, saved[name])) values[name] = saved[name];
    }
  } catch {
    // Keep defaults if storage is unavailable or the saved preferences are invalid.
  }

  return {
    get: (name) => values[name],
    set(name, value) {
      if (!Object.hasOwn(defaults, name) || !valid(name, value)) return;
      values[name] = value;
      try { localStorage.setItem(key, JSON.stringify(values)); } catch {
        // The current session can still use the new preference.
      }
    },
  };
})();

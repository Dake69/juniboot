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

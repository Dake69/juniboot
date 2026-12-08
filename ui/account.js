const providerLabels = { steam: "Steam", google: "Google", twitch: "Twitch", discord: "Discord" };
const launcherProviders = ["discord", "twitch", "google"];
const launcherAccount = { status: null, guest: false, reading: false, signing: false, checking: false, error: "", message: "" };
let launcherAccountRetry;

function hasLauncherAccount() {
  return launcherProviders.includes(launcherAccount.status?.account?.provider);
}

function canOpenLauncher() {
  return launcherAccount.guest || hasLauncherAccount();
}

function launcherSignInOptions() {
  const { status, reading, signing, error } = launcherAccount;
  const preview = status?.preview;
  const available = preview ? ["discord"] : status?.providers ?? [];
  const choices = launcherProviders.map((provider) => {
    const enabled = available.includes(provider);
    const disabled = !enabled || reading || signing;
    return `<button type="button" class="button sign-in-provider"
      data-action="account-sign-in" data-provider="${provider}" ${disabled ? "disabled" : ""}>
      <img src="assets/${provider}.png" width="20" height="20" alt="">
      <span>${enabled ? `Continue with ${providerLabels[provider]}` : providerLabels[provider]}</span>
    </button>`;
  }).join("");
  const message = signing ? (preview ? "Opening Juniboot…" : "Complete sign-in in your browser.")
    : reading ? "Connecting to the account server…"
      : status && !available.length ? "No sign-in providers are available." : "";
  return `<div class="sign-in-providers">${choices}</div>
    ${message ? `<p class="sign-in-message" role="status">${message}</p>` : ""}
    ${error ? `<p class="account-error" role="alert">${esc(error)}</p>` : ""}
    ${signing && !preview ? button("Cancel sign-in", "close", "account-cancel", "", "quiet") : ""}`;
}

function launcherSignInCard() {
  return `<section class="sign-in-card" aria-labelledby="launcher-sign-in-heading" hidden>
    <h1 id="launcher-sign-in-heading" tabindex="-1">Sign in to Juniboot</h1>
    <p id="launcher-sign-in-description"></p>
    <label class="sign-in-remember" for="remember-account">
      <input id="remember-account" type="checkbox">
      <span>Remember this account on this device</span>
    </label>
    <div id="launcher-sign-in-options"></div>
  </section>`;
}

function showLauncherSignIn() {
  resetFarmProfile();
  state.data = null;
  state.page = launcherPreferences.get("startPage");
  clearInterval(state.nexusUpdateTimer);
  clearTimeout(state.logTimer);
  sceneVisibility?.disconnect();
  if (!root.querySelector(".startup-splash")) showStartup(false);
  const splash = root.querySelector(".startup-splash");
  splash.setAttribute("data-sign-in", "");
  splash.setAttribute("aria-labelledby", "launcher-sign-in-heading");
  splash.querySelector(".startup-wordmark").hidden = true;
  splash.querySelector(".sign-in-card").hidden = false;
  syncLauncherAccount();
  splash.querySelector("#launcher-sign-in-heading").focus();
}

function accountContents() {
  const { status, guest, reading, signing, checking, error, message } = launcherAccount;
  if (guest) return `<div class="account-overview">
    <div class="account-identity">
      <span class="account-avatar" aria-hidden="true">${icon("profile", 22)}</span>
      <div><p class="account-name">Guest session</p><p class="account-detail">Juniboot preview</p></div>
    </div>
    ${button("Back to welcome", "", "account-logout", "", "quiet")}
  </div>`;
  const account = status?.account;
  const method = status?.verificationMethod;
  const alert = error ? `<p class="account-error" role="alert">${esc(error)}</p>` : "";
  if (!account) return `${reading ? '<p role="status">Connecting to the account server…</p>' : ""}${alert}`;

  const initial = Array.from(account.name.trim())[0]?.toUpperCase() || "?";
  const persistence = status.remembered === true ? "Saved on this device"
    : status.remembered === false ? "Until Juniboot closes" : "";
  const steamHelp = !account.steamLinked && method ? "Connect Steam to check your Stardew Valley library."
    : !account.steamLinked ? "You can link your Steam account here."
      : method === "public_library" ? "For library checks, set Game details to Public in Steam Privacy Settings."
        : !method ? "Library checks are unavailable on this account server." : "";
  const steamActions = signing ? button("Cancel sign-in", "close", "account-cancel") : `
    ${account.steamLinked && method ? button(checking ? "Checking…" : "Check license", "check", "account-check", reading || checking ? "disabled" : "", "primary") : ""}
    ${button(account.steamLinked ? "Change Steam account" : "Connect Steam", "", "account-sign-in", `data-provider="steam" data-link="true" ${reading || checking ? "disabled" : ""}`)}`;

  return `<div class="account-overview">
    <div class="account-identity">
      <span class="account-avatar" aria-hidden="true">${esc(initial)}</span>
      <div>
        <p class="account-name">${esc(account.name)}</p>
        <p class="account-detail">Signed in with ${esc(providerLabels[account.provider])}${persistence ? ` · ${persistence}` : ""}</p>
      </div>
    </div>
    ${button("Sign out", "", "account-logout", reading || checking || signing ? "disabled" : "", "quiet")}
  </div>
  <form id="account-nickname-form" class="account-nickname">
    <label for="account-nickname">Nickname
      <input id="account-nickname" name="nickname" class="field" minlength="1" maxlength="48" value="${esc(account.name)}" required>
    </label>
    <button type="submit" class="button">Save nickname</button>
  </form>
  <div class="account-steam">
    <div class="account-steam-info">
      <h3>Steam <span class="account-steam-status${account.steamLinked ? " linked" : ""}">${account.steamLinked ? "Linked" : "Optional"}</span></h3>
      ${signing ? '<p class="account-detail" role="status">Finish linking Steam in your browser.</p>' : steamHelp ? `<p class="account-detail">${steamHelp}</p>` : ""}
    </div>
    <div class="actions">${steamActions}</div>
  </div>
  ${message ? `<p class="account-success" role="status">${icon("check", 17)}${esc(message)}</p>` : ""}
  ${alert}`;
}

function accountSettings() {
  return `<section class="panel settings-panel account-panel" aria-labelledby="account-heading">
    ${settingHeader("account-heading", "Account", "profile")}
    <div id="account-status">${accountContents()}</div>
  </section>`;
}

function syncLauncherAccount() {
  const signIn = document.querySelector(".startup-splash[data-sign-in] #launcher-sign-in-options");
  if (signIn) {
    if (canOpenLauncher() && !launcherAccount.reading && !launcherAccount.signing) void openLauncher();
    else {
      const preview = launcherAccount.status?.preview === true;
      document.querySelector("#launcher-sign-in-heading").textContent = preview ? "Welcome to Juniboot" : "Sign in to Juniboot";
      document.querySelector("#launcher-sign-in-description").textContent = preview
        ? "Preview mode. Continue with Discord to open a guest session."
        : launcherAccount.status?.providers?.length > 1
          ? "Choose a provider to sign in through your browser."
          : "Continue with Discord to sign in through your browser.";
      const remember = document.querySelector("#remember-account");
      remember.disabled = launcherAccount.signing;
      remember.closest("label").hidden = preview;
      signIn.innerHTML = launcherSignInOptions();
    }
    return;
  }
  if (state.data && launcherAccount.status && !canOpenLauncher()) {
    showLauncherSignIn();
    return;
  }
  const panel = document.querySelector("#account-status");
  if (panel) panel.innerHTML = accountContents();
}

async function loadLauncherAccount() {
  if (launcherAccount.reading || launcherAccount.signing) return;
  clearTimeout(launcherAccountRetry);
  launcherAccount.reading = true;
  launcherAccount.error = "";
  syncLauncherAccount();
  try {
    launcherAccount.status = await api("account_status");
  } catch (error) {
    launcherAccount.error = String(error?.message || error);
    if (!launcherAccount.status) {
      launcherAccountRetry = setTimeout(() => {
        if (root.querySelector(".startup-splash[data-sign-in]")) void loadLauncherAccount();
      }, 7500);
    }
  } finally {
    launcherAccount.reading = false;
    syncLauncherAccount();
  }
}

async function signInLauncher({ provider, link }) {
  if (launcherAccount.reading || launcherAccount.signing) return;
  const linkSteam = link === "true";
  const available = launcherAccount.status?.preview ? ["discord"] : launcherAccount.status?.providers ?? [];
  if (linkSteam ? provider !== "steam" || !hasLauncherAccount() : !available.includes(provider)) return;
  const preview = launcherAccount.status?.preview === true && !linkSteam;
  const remember = !linkSteam && Boolean(document.querySelector("#remember-account")?.checked);
  launcherAccount.signing = true;
  launcherAccount.error = launcherAccount.message = "";
  syncLauncherAccount();
  try {
    if (preview) {
      await api("account_enter_preview");
      launcherAccount.guest = true;
    } else {
      launcherAccount.status = await api("account_sign_in", { provider, link: linkSteam, remember });
    }
  } catch (error) {
    launcherAccount.error = String(error?.message || error);
  } finally {
    launcherAccount.signing = false;
    syncLauncherAccount();
  }
}

async function saveAccountNickname(form) {
  const account = await api("account_rename", { name: form.elements.nickname.value.trim() });
  launcherAccount.status.account = account;
  launcherAccount.error = "";
  launcherAccount.message = "Nickname saved.";
  syncLauncherAccount();
  document.querySelector("#account-nickname")?.focus({ preventScroll: true });
}

async function checkLauncherLicense() {
  launcherAccount.checking = true;
  launcherAccount.error = launcherAccount.message = "";
  syncLauncherAccount();
  try {
    const result = await api("account_check");
    if (result === "owned") launcherAccount.message = "Steam confirmed that Stardew Valley is in your library.";
    else launcherAccount.error = {
      not_owned: "Steam did not confirm Stardew Valley ownership for this account.",
      steam_required: "Connect the Steam account that owns Stardew Valley.",
      library_unavailable: "Steam did not share this library. Check the game’s visibility and try again.",
    }[result] || "The Steam license could not be verified.";
  } catch (error) {
    launcherAccount.error = String(error?.message || error);
  } finally {
    launcherAccount.checking = false;
    syncLauncherAccount();
  }
}

const accountActions = {
  "account-sign-in": (data) => { void signInLauncher(data); },
  "account-cancel": () => api("account_cancel"),
  "account-check": () => checkLauncherLicense(),
  "account-logout": async () => {
    await api("account_logout");
    launcherAccount.guest = false;
    if (launcherAccount.status) launcherAccount.status.account = null;
    launcherAccount.error = launcherAccount.message = "";
    showLauncherSignIn();
  },
};

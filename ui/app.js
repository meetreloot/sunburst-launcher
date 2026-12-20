// BS: Sunburst Launcher — UI logic.
// Talks to Rust through a tiny promise-based IPC bridge (no dependencies).

const pending = new Map();
let nextId = 1;

window.__ipcReply = ({ id, ok, data, error }) => {
  const entry = pending.get(id);
  if (!entry) return;
  pending.delete(id);
  ok ? entry.resolve(data) : entry.reject(new Error(error));
};

function invoke(cmd, payload = {}) {
  return new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    window.ipc.postMessage(JSON.stringify({ id, cmd, payload }));
  });
}

const $ = (id) => document.getElementById(id);
const titlebar = $("titlebar");
const toast = $("toast");
const btnMinimize = $("btnMinimize");
const btnMaximize = $("btnMaximize");
const btnClose = $("btnClose");
const btnDownload = $("btnDownload");
const btnPlay = $("btnPlay");
const btnSettings = $("btnSettings");
const btnFolder = $("btnFolder");
const settingsOverlay = $("settingsOverlay");
const btnCloseSettings = $("btnCloseSettings");
const toggleCloseOnPlay = $("toggleCloseOnPlay");
const closeOnLaunchState = $("closeOnLaunchState");
const versionLabel = $("versionLabel");
const pathStatus = $("pathStatus");

const GITHUB_RELEASES_API =
  "https://api.github.com/repos/meetreloot/sunburst-launcher/releases/latest";

let appVersion = "0.0.0";
let toastTimer = null;
let isLaunching = false;
let isUpdating = false;
let isPicking = false;

// Settings are persisted by Rust in %APPDATA%\SunburstLauncher\settings.json.
let settings = { game_path: "", close_on_launch: true };

function showToast(msg) {
  toast.textContent = msg;
  toast.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => toast.classList.remove("show"), 2600);
}

function renderPathStatus() {
  if (settings.game_path) {
    pathStatus.textContent = "Path set";
    pathStatus.title = settings.game_path;
    pathStatus.classList.add("ready");
  } else {
    pathStatus.textContent = "Path not set";
    pathStatus.title = "";
    pathStatus.classList.remove("ready");
  }
}

function renderCloseToggle() {
  toggleCloseOnPlay.classList.toggle("on", settings.close_on_launch);
  toggleCloseOnPlay.setAttribute("aria-pressed", String(settings.close_on_launch));
  closeOnLaunchState.textContent = settings.close_on_launch ? "On" : "Off";
}

async function persistSettings() {
  try {
    await invoke("save_settings", settings);
  } catch (err) {
    showToast(err.message);
  }
}

// --- Window controls (real native window) ---
btnMinimize.addEventListener("click", () => invoke("window_minimize"));
btnMaximize.addEventListener("click", () => invoke("window_maximize"));
btnClose.addEventListener("click", () => invoke("window_close"));

// Drag the window by the title bar; double-click toggles maximize.
titlebar.addEventListener("mousedown", (e) => {
  if (e.button === 0 && !e.target.closest(".window-controls")) {
    invoke("window_drag");
  }
});
titlebar.addEventListener("dblclick", (e) => {
  if (!e.target.closest(".window-controls")) invoke("window_maximize");
});

// --- Folder button: native dialog, .exe only ---
btnFolder.addEventListener("click", async () => {
  if (isPicking) return;
  isPicking = true;
  try {
    const { path } = await invoke("pick_game_exe");
    if (path) {
      settings.game_path = path; // already saved by Rust
      renderPathStatus();
      showToast("Selected: " + path.split(/[\\/]/).pop());
    }
  } catch (err) {
    showToast(err.message);
  } finally {
    isPicking = false;
  }
});

// --- Play ---
const playDefaultHTML = btnPlay.innerHTML;

function resetPlayButton() {
  btnPlay.classList.remove("launching");
  btnPlay.innerHTML = playDefaultHTML;
  isLaunching = false;
}

btnPlay.addEventListener("click", async () => {
  if (isLaunching) return;
  if (!settings.game_path) {
    showToast("Select BS Sunburst.exe first");
    return;
  }
  isLaunching = true;
  btnPlay.classList.add("launching");
  btnPlay.innerHTML = '<span class="spinner"></span><span>Launching...</span>';
  try {
    await invoke("launch_game");
    if (settings.close_on_launch) {
      await invoke("window_close");
    } else {
      showToast("Running BS: Sunburst");
      resetPlayButton();
    }
  } catch (err) {
    showToast(err.message);
    resetPlayButton();
  }
});

// --- Update check against GitHub releases ---
function normalizeVersion(tag) {
  return String(tag || "").trim().replace(/^[vV]/, "");
}

function compareVersions(a, b) {
  const pa = normalizeVersion(a).split(".").map((n) => parseInt(n, 10) || 0);
  const pb = normalizeVersion(b).split(".").map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const na = pa[i] || 0;
    const nb = pb[i] || 0;
    if (na > nb) return 1;
    if (na < nb) return -1;
  }
  return 0;
}

btnDownload.addEventListener("click", async () => {
  if (isUpdating) return;
  isUpdating = true;
  btnDownload.classList.add("spin");
  showToast("Checking GitHub releases...");
  try {
    const res = await fetch(GITHUB_RELEASES_API, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!res.ok) throw new Error("HTTP " + res.status);
    const data = await res.json();
    const latest = normalizeVersion(data.tag_name || data.name);
    if (!latest) {
      showToast("No release found");
    } else if (compareVersions(latest, appVersion) > 0) {
      showToast("Update available: " + latest + " — opening releases...");
      await invoke("open_releases");
    } else {
      showToast("Up to date (" + appVersion + ")");
    }
  } catch (_) {
    showToast("Could not reach GitHub releases");
  } finally {
    btnDownload.classList.remove("spin");
    isUpdating = false;
  }
});

// --- Settings modal ---
function openSettings() {
  settingsOverlay.classList.add("open");
  settingsOverlay.setAttribute("aria-hidden", "false");
}

function closeSettings() {
  settingsOverlay.classList.remove("open");
  settingsOverlay.setAttribute("aria-hidden", "true");
}

btnSettings.addEventListener("click", openSettings);
btnCloseSettings.addEventListener("click", closeSettings);
settingsOverlay.addEventListener("click", (e) => {
  if (e.target === settingsOverlay) closeSettings();
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && settingsOverlay.classList.contains("open")) {
    closeSettings();
  }
});

toggleCloseOnPlay.addEventListener("click", () => {
  settings.close_on_launch = !settings.close_on_launch;
  renderCloseToggle();
  persistSettings();
});

// --- Fallback to inline sunburst SVG if the logo cannot load ---
[
  ["titleLogoImg", "titleLogoFallback"],
  ["mainLogoImg", "mainLogoFallback"],
].forEach(([imgId, fallbackId]) => {
  const img = $(imgId);
  const fb = $(fallbackId);
  if (img && fb) {
    img.addEventListener("error", () => {
      img.style.display = "none";
      fb.style.display = "block";
    });
  }
});

// --- Init ---
(async () => {
  try {
    settings = await invoke("get_settings");
  } catch (_) {}
  renderPathStatus();
  renderCloseToggle();
  try {
    appVersion = await invoke("app_version");
    versionLabel.textContent = appVersion;
  } catch (_) {
    versionLabel.textContent = "";
  }
})();
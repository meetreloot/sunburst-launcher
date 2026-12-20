// BS: Sunburst Launcher — UI logic.
// Talks to Rust through a tiny promise-based IPC bridge (no frameworks).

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

// --- i18n ---
const I18N = {
  en: {
    launcher: "Launcher",
    minimize: "Minimize",
    maximize: "Maximize",
    close: "Close",
    play: "Play",
    launching: "Launching...",
    settings: "Settings",
    select_exe: "Select BS Sunburst.exe",
    check_updates: "Check for updates",
    path_set: "Path set",
    path_not_set: "Path not set",
    close_on_launch: "Close on launch",
    close_on_launch_desc: "Automatically close the launcher when the game starts",
    auto_update: "Auto-update",
    auto_update_desc: "Check for launcher updates on startup",
    auto_detect: "Auto-detect game",
    auto_detect_desc: "Search Steam libraries when no game path is set",
    language: "Language",
    language_desc: "Interface language",
    on: "On",
    off: "Off",
    later: "Later",
    update_now: "Update now",
    update_available: "Update available",
    checking_updates: "Checking for updates...",
    up_to_date: "Up to date",
    no_release: "No release found",
    update_failed: "Update check failed",
    installing_update: "Installing update, the launcher will restart...",
    select_exe_first: "Select BS Sunburst.exe first",
    selected: "Selected",
    game_found: "Game found",
    running_game: "Running BS: Sunburst",
    only_exe: "Only .exe files are allowed",
  },
  ru: {
    launcher: "Лаунчер",
    minimize: "Свернуть",
    maximize: "Развернуть",
    close: "Закрыть",
    play: "Играть",
    launching: "Запуск...",
    settings: "Настройки",
    select_exe: "Выбрать BS Sunburst.exe",
    check_updates: "Проверить обновления",
    path_set: "Путь указан",
    path_not_set: "Путь не указан",
    close_on_launch: "Закрывать при запуске",
    close_on_launch_desc: "Автоматически закрывать лаунчер после старта игры",
    auto_update: "Автообновление",
    auto_update_desc: "Проверять обновления лаунчера при запуске",
    auto_detect: "Автопоиск игры",
    auto_detect_desc: "Искать игру в библиотеках Steam, если путь не указан",
    language: "Язык",
    language_desc: "Язык интерфейса",
    on: "Вкл",
    off: "Выкл",
    later: "Позже",
    update_now: "Обновить",
    update_available: "Доступно обновление",
    checking_updates: "Проверка обновлений...",
    up_to_date: "Установлена последняя версия",
    no_release: "Релизы не найдены",
    update_failed: "Не удалось проверить обновления",
    installing_update: "Установка обновления, лаунчер перезапустится...",
    select_exe_first: "Сначала выберите BS Sunburst.exe",
    selected: "Выбрано",
    game_found: "Игра найдена",
    running_game: "BS: Sunburst запущен",
    only_exe: "Разрешены только .exe файлы",
  },
};

let lang = "en";
const t = (key) => I18N[lang][key] ?? I18N.en[key] ?? key;

function applyLanguage() {
  document.documentElement.lang = lang;
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  document.querySelectorAll("[data-i18n-title]").forEach((el) => {
    el.title = t(el.dataset.i18nTitle);
  });
  renderPathStatus();
  renderToggles();
}

const $ = (id) => document.getElementById(id);
const titlebar = $("titlebar");
const toast = $("toast");
const btnDownload = $("btnDownload");
const btnPlay = $("btnPlay");
const btnFolder = $("btnFolder");
const settingsOverlay = $("settingsOverlay");
const updateOverlay = $("updateOverlay");
const releaseNotes = $("releaseNotes");
const versionLabel = $("versionLabel");
const pathStatus = $("pathStatus");
const langSelect = $("langSelect");
const btnUpdateNow = $("btnUpdateNow");

let appVersion = "0.0.0";
let toastTimer = null;
let isLaunching = false;
let isUpdating = false;
let isPicking = false;

// Settings are persisted by Rust in %APPDATA%\SunburstLauncher\settings.json.
let settings = {
  game_path: "",
  close_on_launch: true,
  auto_update: true,
  auto_detect: true,
  language: "en",
};

function showToast(msg) {
  toast.textContent = msg;
  toast.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => toast.classList.remove("show"), 2600);
}

function renderPathStatus() {
  if (settings.game_path) {
    pathStatus.textContent = t("path_set");
    pathStatus.title = settings.game_path;
    pathStatus.classList.add("ready");
  } else {
    pathStatus.textContent = t("path_not_set");
    pathStatus.title = "";
    pathStatus.classList.remove("ready");
  }
}

const TOGGLES = [
  ["toggleCloseOnPlay", "closeOnLaunchState", "close_on_launch"],
  ["toggleAutoUpdate", "autoUpdateState", "auto_update"],
  ["toggleAutoDetect", "autoDetectState", "auto_detect"],
];

function renderToggles() {
  for (const [btnId, stateId, key] of TOGGLES) {
    const on = Boolean(settings[key]);
    $(btnId).classList.toggle("on", on);
    $(btnId).setAttribute("aria-pressed", String(on));
    $(stateId).textContent = on ? t("on") : t("off");
  }
}

async function persistSettings() {
  try {
    await invoke("save_settings", settings);
  } catch (err) {
    showToast(err.message);
  }
}

for (const [btnId, , key] of TOGGLES) {
  $(btnId).addEventListener("click", () => {
    settings[key] = !settings[key];
    renderToggles();
    persistSettings();
  });
}

langSelect.addEventListener("change", () => {
  lang = langSelect.value;
  settings.language = lang;
  applyLanguage();
  persistSettings();
});

// --- Window controls (real native window) ---
$("btnMinimize").addEventListener("click", () => invoke("window_minimize"));
$("btnMaximize").addEventListener("click", () => invoke("window_maximize"));
$("btnClose").addEventListener("click", () => invoke("window_close"));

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
      showToast(t("selected") + ": " + path.split(/[\\/]/).pop());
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
    showToast(t("select_exe_first"));
    return;
  }
  isLaunching = true;
  btnPlay.classList.add("launching");
  btnPlay.innerHTML =
    '<span class="spinner"></span><span>' + t("launching") + "</span>";
  try {
    await invoke("launch_game");
    if (settings.close_on_launch) {
      await invoke("window_close");
    } else {
      showToast(t("running_game"));
      resetPlayButton();
    }
  } catch (err) {
    showToast(err.message);
    resetPlayButton();
  }
});

// --- Updates: check, show markdown release notes, install ---
function openUpdateModal(version, notes) {
  $("updateTitle").textContent = t("update_available") + ": " + version;
  // Markdown from GitHub release notes, sanitized before insertion.
  releaseNotes.innerHTML = DOMPurify.sanitize(marked.parse(notes || ""));
  updateOverlay.classList.add("open");
  updateOverlay.setAttribute("aria-hidden", "false");
}

function closeUpdateModal() {
  updateOverlay.classList.remove("open");
  updateOverlay.setAttribute("aria-hidden", "true");
}

// Links in release notes open in the external browser (GitHub only).
releaseNotes.addEventListener("click", (e) => {
  const a = e.target.closest("a");
  if (a) {
    e.preventDefault();
    invoke("open_url", a.href).catch(() => {});
  }
});

async function checkForUpdates(interactive) {
  if (isUpdating) return;
  isUpdating = true;
  btnDownload.classList.add("spin");
  if (interactive) showToast(t("checking_updates"));
  try {
    const info = await invoke("check_update");
    if (info.available) {
      openUpdateModal(info.version, info.notes);
    } else if (interactive) {
      showToast(info.version ? t("up_to_date") + " (" + appVersion + ")" : t("no_release"));
    }
  } catch (_) {
    if (interactive) showToast(t("update_failed"));
  } finally {
    btnDownload.classList.remove("spin");
    isUpdating = false;
  }
}

btnDownload.addEventListener("click", () => checkForUpdates(true));
$("btnCloseUpdate").addEventListener("click", closeUpdateModal);
$("btnUpdateLater").addEventListener("click", closeUpdateModal);
updateOverlay.addEventListener("click", (e) => {
  if (e.target === updateOverlay) closeUpdateModal();
});

btnUpdateNow.addEventListener("click", async () => {
  btnUpdateNow.disabled = true;
  showToast(t("installing_update"));
  try {
    await invoke("install_update"); // downloads, verifies SHA-256, runs setup
    await invoke("window_close"); // installer relaunches the launcher
  } catch (err) {
    showToast(err.message);
    btnUpdateNow.disabled = false;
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

$("btnSettings").addEventListener("click", openSettings);
$("btnCloseSettings").addEventListener("click", closeSettings);
settingsOverlay.addEventListener("click", (e) => {
  if (e.target === settingsOverlay) closeSettings();
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    if (updateOverlay.classList.contains("open")) closeUpdateModal();
    else if (settingsOverlay.classList.contains("open")) closeSettings();
  }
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
  lang = settings.language === "ru" ? "ru" : "en";
  langSelect.value = lang;
  applyLanguage();

  try {
    appVersion = await invoke("app_version");
    versionLabel.textContent = appVersion;
  } catch (_) {
    versionLabel.textContent = "";
  }

  // Auto-detect the game when no path is set.
  if (!settings.game_path && settings.auto_detect) {
    try {
      const path = await invoke("find_game");
      if (path) {
        settings.game_path = path;
        await persistSettings();
        renderPathStatus();
        showToast(t("game_found") + ": " + path.split(/[\\/]/).pop());
      }
    } catch (_) {}
  }

  // Silent update check on startup.
  if (settings.auto_update) {
    checkForUpdates(false);
  }
})();
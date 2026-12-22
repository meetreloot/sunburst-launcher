// BS: Sunburst Launcher — UI logic.
// Talks to Rust through a tiny promise-based IPC bridge (no frameworks).

const pending = new Map();
let nextId = 1;

window.__ipcReply = ({ id, ok, data, code, detail }) => {
  const entry = pending.get(id);
  if (!entry) return;
  pending.delete(id);
  ok ? entry.resolve(data) : entry.reject(Object.assign(new Error(code), { code, detail }));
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
    restore: "Restore",
    close: "Close",
    play: "Play",
    launching: "Launching...",
    settings: "Settings",
    select_exe: "Select BS Sunburst.exe",
    check_updates: "Check for updates",
    path_set: "Path set",
    path_not_set: "Path not set",
    path_missing: "Game file not found",
    launcher_version: "Launcher version",
    close_on_launch: "Close on launch",
    close_on_launch_desc: "Automatically close the launcher when the game starts",
    auto_update: "Auto-update",
    auto_update_desc: "Check for launcher updates on startup",
    auto_detect: "Auto-detect game",
    auto_detect_desc: "Search common folders when the game path is not set or no longer valid",
    language: "Language",
    language_desc: "Interface language",
    on: "On",
    off: "Off",
    later: "Later",
    update_now: "Update now",
    update_available: "Update available",
    checking_updates: "Checking for updates...",
    up_to_date: "Up to date",
    installing_update: "Installing update, the launcher will restart...",
    selected: "Selected",
    game_found: "Game found",
    running_game: "Running BS: Sunburst",
    err_internal: "Internal error",
    err_settings_save: "Failed to save settings",
    err_open_browser: "Failed to open the browser",
    err_only_exe: "Only .exe files are allowed",
    err_game_not_set: "Select BS Sunburst.exe first",
    err_game_missing: "Game file not found",
    err_game_start: "Failed to start the game",
    err_admin_denied: "The game needs administrator rights, but the request was declined",
    err_network: "Could not reach the update server",
    err_no_release: "No release found",
    err_up_to_date: "Up to date",
    err_update_data: "The release is missing a required file",
    err_update_checksum: "The downloaded file is damaged, update cancelled",
    err_update_write: "Failed to save the update",
    err_update_start: "Failed to start the update",
  },
  ru: {
    launcher: "Лаунчер",
    minimize: "Свернуть",
    maximize: "Развернуть",
    restore: "Восстановить",
    close: "Закрыть",
    play: "Играть",
    launching: "Запуск...",
    settings: "Настройки",
    select_exe: "Выбрать BS Sunburst.exe",
    check_updates: "Проверить обновления",
    path_set: "Путь указан",
    path_not_set: "Путь не указан",
    path_missing: "Файл игры не найден",
    launcher_version: "Версия лаунчера",
    close_on_launch: "Закрывать при запуске",
    close_on_launch_desc: "Автоматически закрывать лаунчер после старта игры",
    auto_update: "Автообновление",
    auto_update_desc: "Проверять обновления лаунчера при запуске",
    auto_detect: "Автопоиск игры",
    auto_detect_desc: "Искать игру в обычных папках, если путь не указан или файл пропал",
    language: "Язык",
    language_desc: "Язык интерфейса",
    on: "Вкл",
    off: "Выкл",
    later: "Позже",
    update_now: "Обновить",
    update_available: "Доступно обновление",
    checking_updates: "Проверка обновлений...",
    up_to_date: "Установлена последняя версия",
    installing_update: "Установка обновления, лаунчер перезапустится...",
    selected: "Выбрано",
    game_found: "Игра найдена",
    running_game: "BS: Sunburst запущен",
    err_internal: "Внутренняя ошибка",
    err_settings_save: "Не удалось сохранить настройки",
    err_open_browser: "Не удалось открыть браузер",
    err_only_exe: "Разрешены только .exe файлы",
    err_game_not_set: "Сначала выберите BS Sunburst.exe",
    err_game_missing: "Файл игры не найден",
    err_game_start: "Не удалось запустить игру",
    err_admin_denied: "Игре нужны права администратора, но запрос отклонён",
    err_network: "Нет связи с сервером обновлений",
    err_no_release: "Релизы не найдены",
    err_up_to_date: "Установлена последняя версия",
    err_update_data: "В релизе не хватает нужного файла",
    err_update_checksum: "Скачанный файл повреждён, обновление отменено",
    err_update_write: "Не удалось сохранить обновление",
    err_update_start: "Не удалось запустить обновление",
  },
};

let lang = "en";
const t = (key) => I18N[lang][key] ?? I18N.en[key] ?? key;

// Rust reports an error code (translated here) and optional details.
function errorText(err) {
  const text = t("err_" + (err.code || "internal"));
  return err.detail ? text + ": " + err.detail : text;
}

function applyLanguage() {
  document.documentElement.lang = lang;
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  document.querySelectorAll("[data-i18n-title]").forEach((el) => {
    el.title = t(el.dataset.i18nTitle);
    el.setAttribute("aria-label", el.title);
  });
  document.querySelectorAll("[data-i18n-label]").forEach((el) => {
    el.setAttribute("aria-label", t(el.dataset.i18nLabel));
  });
  renderPathStatus();
  renderToggles();
  renderPlayButton();
  renderVersion();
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

let appVersion = "";
let gameReady = false; // the saved path points to an existing file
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

function showToast(msg, duration = 2600) {
  toast.textContent = msg;
  toast.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => toast.classList.remove("show"), duration);
}

function showError(err) {
  showToast(errorText(err), 6000);
}

function renderVersion() {
  versionLabel.textContent = appVersion ? t("launcher_version") + ": " + appVersion : "";
}

function renderPathStatus() {
  const missing = Boolean(settings.game_path) && !gameReady;
  pathStatus.textContent = t(missing ? "path_missing" : gameReady ? "path_set" : "path_not_set");
  pathStatus.title = settings.game_path;
  pathStatus.classList.toggle("ready", gameReady);
  pathStatus.classList.toggle("missing", missing);
}

// The game may be moved or deleted at any time: ask Rust whether it still exists.
async function refreshGameStatus() {
  try {
    gameReady = await invoke("game_ready");
  } catch (_) {
    gameReady = false;
  }
  renderPathStatus();
}

window.addEventListener("focus", refreshGameStatus);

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
    showError(err);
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

// The native window has no borders of its own: edges and corners are resized from here.
document.querySelectorAll("[data-resize]").forEach((el) => {
  el.addEventListener("mousedown", (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    invoke("window_resize", el.dataset.resize).catch(() => {});
  });
});

// Called by Rust when the window is maximized or restored.
window.__windowState = (maximized) => {
  document.body.classList.toggle("maximized", maximized);
  const btn = $("btnMaximize");
  btn.dataset.i18nTitle = maximized ? "restore" : "maximize";
  btn.title = t(btn.dataset.i18nTitle);
  btn.setAttribute("aria-label", btn.title);
};

// --- Folder button: native dialog, .exe only ---
btnFolder.addEventListener("click", async () => {
  if (isPicking) return;
  isPicking = true;
  try {
    const { path } = await invoke("pick_game_exe");
    if (path) {
      settings.game_path = path; // already saved by Rust
      await refreshGameStatus();
      showToast(t("selected") + ": " + path.split(/[\\/]/).pop());
    }
  } catch (err) {
    showError(err);
  } finally {
    isPicking = false;
  }
});

// --- Play ---
function renderPlayButton() {
  btnPlay.classList.toggle("launching", isLaunching);
  const label = document.createElement("span");
  label.textContent = t(isLaunching ? "launching" : "play");
  btnPlay.replaceChildren(label);
  if (isLaunching) {
    const spinner = document.createElement("span");
    spinner.className = "spinner";
    btnPlay.prepend(spinner);
  }
}

function setLaunching(value) {
  isLaunching = value;
  renderPlayButton();
}

btnPlay.addEventListener("click", async () => {
  if (isLaunching) return;
  setLaunching(true);
  try {
    await invoke("launch_game");
    if (settings.close_on_launch) {
      await invoke("window_close");
      return;
    }
    showToast(t("running_game"));
  } catch (err) {
    showError(err);
    refreshGameStatus();
  }
  setLaunching(false);
});

// --- Modals ---
// While a modal is open the rest of the UI is inert, so Tab stays inside it.
// Closed modals are hidden with `visibility` and cannot be focused.
const background = document.querySelectorAll(".titlebar, .content, .bottom-bar");
let focusBeforeModal = null;

function openModal(overlay) {
  if (overlay.classList.contains("open")) return;
  if (!document.querySelector(".modal-overlay.open")) focusBeforeModal = document.activeElement;
  overlay.classList.add("open");
  overlay.setAttribute("aria-hidden", "false");
  background.forEach((el) => (el.inert = true));
  overlay.querySelector(".modal").focus();
}

function closeModal(overlay) {
  if (!overlay.classList.contains("open")) return;
  overlay.classList.remove("open");
  overlay.setAttribute("aria-hidden", "true");
  if (document.querySelector(".modal-overlay.open")) return;
  background.forEach((el) => (el.inert = false));
  focusBeforeModal?.focus();
}

// --- Updates: check, show markdown release notes, install ---
function openUpdateModal(version, notes) {
  $("updateTitle").textContent = t("update_available") + ": " + version;
  // Markdown from GitHub release notes, sanitized before insertion.
  releaseNotes.innerHTML = DOMPurify.sanitize(marked.parse(notes || ""));
  toast.classList.remove("show"); // "Checking for updates..." is over
  closeModal(settingsOverlay);
  openModal(updateOverlay);
}

const closeUpdateModal = () => closeModal(updateOverlay);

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
      showToast(t("up_to_date") + " (" + appVersion + ")");
    }
  } catch (err) {
    if (interactive) showError(err);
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
  showToast(t("installing_update"), 60000);
  try {
    await invoke("install_update"); // downloads, verifies SHA-256, starts the new version
    await invoke("window_close"); // the updated launcher opens by itself
  } catch (err) {
    showError(err);
    btnUpdateNow.disabled = false;
  }
});

// --- Settings modal ---
const closeSettings = () => closeModal(settingsOverlay);

$("btnSettings").addEventListener("click", () => openModal(settingsOverlay));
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
  invoke("window_state").catch(() => {});
  try {
    appVersion = await invoke("app_version");
  } catch (_) {}
  applyLanguage();
  await refreshGameStatus();

  // Silent update check on startup; does not wait for the game search below.
  if (settings.auto_update) {
    checkForUpdates(false);
  }

  // Auto-detect the game when the path is not set or no longer valid.
  if (!gameReady && settings.auto_detect) {
    try {
      const path = await invoke("find_game");
      // The user may have picked the file manually during the search.
      if (path && !gameReady) {
        settings.game_path = path;
        await persistSettings();
        await refreshGameStatus();
        showToast(t("game_found") + ": " + path.split(/[\\/]/).pop());
      }
    } catch (_) {}
  }
})();

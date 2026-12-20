// Минимальный IPC-мост к Rust без зависимостей.
// invoke(cmd, payload) -> Promise<data>; ответ приходит через window.__ipcReply.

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
const statusEl = $("status");
const pathEl = $("game-path");
const playBtn = $("play");

function setStatus(text, kind = "") {
  statusEl.textContent = text;
  statusEl.className = `status ${kind}`;
}

// Путь к игре запоминаем локально.
pathEl.value = localStorage.getItem("gamePath") ?? "";
pathEl.addEventListener("change", () => localStorage.setItem("gamePath", pathEl.value));

playBtn.addEventListener("click", async () => {
  playBtn.disabled = true;
  setStatus("Запуск…");
  try {
    const { pid } = await invoke("launch_game", { path: pathEl.value.trim() });
    setStatus(`Игра запущена (PID ${pid})`, "ok");
  } catch (err) {
    setStatus(err.message, "error");
  } finally {
    playBtn.disabled = false;
  }
});

invoke("app_version")
  .then((v) => ($("version").textContent = `v${v}`))
  .catch(() => ($("version").textContent = ""));
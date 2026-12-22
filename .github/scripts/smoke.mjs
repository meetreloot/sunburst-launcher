// Smoke test for the real launcher .exe (Windows only).
// Starts it with an isolated profile, controls the UI through the DevTools
// protocol and resizes the window with a real mouse drag.
// Usage: node .github/scripts/smoke.mjs <path to sunburst-launcher.exe>
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const PORT = 9333;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const root = fs.mkdtempSync(path.join(os.tmpdir(), "sunburst-smoke-"));
const exe = path.join(root, "sunburst-launcher.exe");
const game = path.join(root, "game", "BS Sunburst.exe");
fs.copyFileSync(process.argv[2], exe);
fs.mkdirSync(path.dirname(game));
fs.copyFileSync("C:\\Windows\\System32\\where.exe", game); // starts and exits at once

const env = {
  ...process.env,
  APPDATA: root,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
};
const processes = [];
function start(...args) {
  const child = spawn(exe, args, { env, stdio: "ignore" });
  processes.push(child);
  return child;
}

async function until(what, check, timeout = 45000) {
  const deadline = Date.now() + timeout;
  for (;;) {
    const value = await Promise.resolve(check()).catch(() => null);
    if (value) return value;
    if (Date.now() > deadline) throw new Error(`Timed out: ${what}`);
    await sleep(250);
  }
}

// Connects to the launcher page and returns an `evaluate(js)` function.
async function connect() {
  const target = await until("launcher UI is loaded", async () => {
    const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
    return targets.find((t) => t.type === "page" && t.url.includes("sunburst"));
  });
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = () => reject(new Error("DevTools connection failed"));
  });
  const waiting = new Map();
  let id = 0;
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    waiting.get(message.id)?.(message);
    waiting.delete(message.id);
  };
  const evaluate = async (expression) => {
    const { result } = await new Promise((resolve) => {
      waiting.set(++id, resolve);
      const params = { expression, awaitPromise: true, returnByValue: true };
      socket.send(JSON.stringify({ id, method: "Runtime.evaluate", params }));
    });
    if (result.exceptionDetails) {
      const { exception, text } = result.exceptionDetails;
      throw new Error(`${expression}: ${exception?.description ?? text}`);
    }
    return result.result.value;
  };
  return evaluate;
}

// Drags a window edge with the mouse; returns sizes before and after.
function dragEdge(pid, edge, dx, dy) {
  const script = `
$ErrorActionPreference = "Stop"
Add-Type @"
using System; using System.Runtime.InteropServices;
public struct RECT { public int L, T, R, B; }
public struct POINT { public int X, Y; }
public static class W {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
}
"@
[void][W]::SetProcessDPIAware()
$h = (Get-Process -Id ${pid}).MainWindowHandle
[void][W]::SetForegroundWindow($h)
$r = New-Object RECT; [void][W]::GetClientRect($h, [ref]$r)
$p = New-Object POINT; [void][W]::ClientToScreen($h, [ref]$p)
$x = $p.X + ${{ right: "$r.R - 2", bottom: "[int]($r.R / 2)", top: "[int]($r.R / 2)", corner: "$r.R - 2" }[edge]}
$y = $p.Y + ${{ right: "[int]($r.B / 2)", bottom: "$r.B - 2", top: "1", corner: "$r.B - 2" }[edge]}
[void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300
[W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
for ($i = 1; $i -le 10; $i++) {
  [void][W]::SetCursorPos($x + [int](${dx} * $i / 10), $y + [int](${dy} * $i / 10)); Start-Sleep -Milliseconds 40
}
[W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
$a = New-Object RECT; [void][W]::GetClientRect($h, [ref]$a)
"$($a.R - $r.R) $($a.B - $r.B)"`;
  const file = path.join(root, "drag.ps1");
  fs.writeFileSync(file, script);
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", file];
  return execFileSync("powershell", args).toString().trim();
}

try {
  fs.writeFileSync(`${exe}.old`, "left by a portable update");
  const first = start();
  let evaluate = await connect();
  await until("UI is initialised", () => evaluate(`appVersion !== "" && gameReady`));

  const version = await evaluate("appVersion");
  assert.ok((await evaluate("versionLabel.textContent")).endsWith(version));
  assert.equal(await evaluate("settings.game_path"), game, "auto-detected game path");
  assert.equal(await evaluate(`invoke("launch_game")`), true);
  await until("old .exe is removed", () => !fs.existsSync(`${exe}.old`));
  console.log(`Launcher ${version}: UI, auto-detect and game launch work`);

  // A rate limit answer (HTTP 403/429) still proves that HTTPS works.
  const update = await evaluate(
    `invoke("check_update").then((info) => info.version, (e) => e.code + " " + e.detail)`,
  );
  assert.match(update, /^\d+\.\d+|status code (403|429)/, `update check: ${update}`);
  console.log(`Update check: ${update}`);

  for (const [edge, dx, dy] of [
    ["right", 60, 0],
    ["bottom", 0, 40],
    ["corner", -30, -20],
    ["top", 0, -20],
  ]) {
    const [w, h] = dragEdge(first.pid, edge, dx, dy).split(" ").map(Number);
    console.log(`Resize ${edge}: ${w}x${h}`);
    assert.ok(Math.abs(w - dx) <= 4, `${edge}: width changed by ${w}, expected ${dx}`);
    const expected = edge === "top" ? -dy : dy;
    assert.ok(Math.abs(h - expected) <= 4, `${edge}: height changed by ${h}, expected ${expected}`);
  }

  await evaluate(`invoke("window_maximize")`);
  await until("UI knows it is maximized", () =>
    evaluate(`document.body.classList.contains("maximized")`),
  );
  await evaluate(`invoke("window_maximize")`);
  await until("UI knows it is restored", () =>
    evaluate(`!document.body.classList.contains("maximized")`),
  );
  console.log("Maximize state is reported");

  // A second copy exits; one started after a portable update waits for its turn.
  const second = start();
  await until("second instance exits", () => second.exitCode !== null, 10000);
  const updated = start("--after-update");
  await sleep(1500);
  assert.equal(updated.exitCode, null, "updated launcher waits for the old one");
  evaluate(`invoke("window_close")`).catch(() => {});
  await until("old launcher closes", () => first.exitCode !== null, 10000);
  evaluate = await connect();
  await until("updated launcher is ready", () => evaluate(`appVersion !== "" && gameReady`));
  console.log("Restart after a portable update works");

  const saved = JSON.parse(fs.readFileSync(path.join(root, "SunburstLauncher", "settings.json")));
  assert.equal(saved.game_path, game);
  assert.ok(saved.window_w > 0 && saved.window_x > -32000, "window geometry is saved");
  console.log(`::notice title=Smoke test::Passed, update check answered: ${update}`);
} catch (err) {
  // What was on the screen: windows of the launcher and WebView2 command lines.
  const script = `
Get-Process sunburst-launcher -ErrorAction SilentlyContinue | % { "$($_.Id) '$($_.MainWindowTitle)' responding=$($_.Responding)" }
Get-CimInstance Win32_Process -Filter "name='msedgewebview2.exe'" | select -First 1 | % { $_.CommandLine }
Get-ItemProperty "HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue | % { "WebView2 $($_.pv)" }`;
  const state = execFileSync("powershell", ["-NoProfile", "-Command", script]).toString();
  const exits = processes.map((child) => child.exitCode).join();
  console.log(`::notice title=State::exit codes: ${exits}%0A${state.replaceAll(/\r?\n/g, "%0A")}`);
  console.log(`::error title=Smoke test::${String(err.message).replaceAll("\n", "%0A")}`);
  process.exitCode = 1;
} finally {
  for (const child of processes) child.kill();
}
process.exit();

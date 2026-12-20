//! IPC bridge.
//!
//! JS sends `window.ipc.postMessage(JSON.stringify({id, cmd, payload}))`,
//! Rust answers via `window.__ipcReply({id, ok, data|error})`.
//!
//! Add new commands in `dispatch`. Handlers must be fast; long operations
//! (like the native file dialog) run on a worker thread and reply through
//! the EventLoopProxy when done.

use serde::Deserialize;
use serde_json::{json, Value};
use tao::event_loop::EventLoopProxy;

use crate::settings::{self, Settings};
use crate::{UserEvent, WindowOp};

const RELEASES_URL: &str = "https://github.com/meetreloot/sunburst-launcher/releases/latest";

#[derive(Deserialize)]
struct IpcRequest {
    id: u64,
    cmd: String,
    #[serde(default)]
    payload: Value,
}

pub fn handle_message(body: &str, proxy: &EventLoopProxy<UserEvent>) {
    let request: IpcRequest = match serde_json::from_str(body) {
        Ok(request) => request,
        Err(err) => {
            let reply = json!({ "id": 0, "ok": false, "error": format!("Malformed request: {err}") });
            let _ = proxy.send_event(UserEvent::IpcReply(reply.to_string()));
            return;
        }
    };

    match dispatch(&request, proxy) {
        Some(result) => {
            let _ = proxy.send_event(UserEvent::IpcReply(reply_json(request.id, result)));
        }
        None => {} // async command: the worker thread will reply later
    }
}

fn reply_json(id: u64, result: Result<Value, String>) -> String {
    match result {
        Ok(data) => json!({ "id": id, "ok": true, "data": data }).to_string(),
        Err(error) => json!({ "id": id, "ok": false, "error": error }).to_string(),
    }
}

/// Returns Some(result) for synchronous commands, None for async ones.
fn dispatch(request: &IpcRequest, proxy: &EventLoopProxy<UserEvent>) -> Option<Result<Value, String>> {
    let payload = &request.payload;
    let result = match request.cmd.as_str() {
        "app_version" => Ok(json!(env!("CARGO_PKG_VERSION"))),

        "get_settings" => Ok(json!(settings::load())),

        "save_settings" => serde_json::from_value::<Settings>(payload.clone())
            .map_err(|e| format!("Invalid settings: {e}"))
            .and_then(|s| settings::save(&s).map(|_| json!(true))),

        "launch_game" => return Some(launch_game()),

        "open_releases" => open::that(RELEASES_URL)
            .map(|_| json!(true))
            .map_err(|e| format!("Failed to open browser: {e}")),

        "pick_game_exe" => {
            pick_game_exe_async(request.id, proxy.clone());
            return None;
        }

        "window_minimize" => send_window_op(proxy, WindowOp::Minimize),
        "window_maximize" => send_window_op(proxy, WindowOp::ToggleMaximize),
        "window_close" => send_window_op(proxy, WindowOp::Close),
        "window_drag" => send_window_op(proxy, WindowOp::Drag),

        _ => Err(format!("Unknown command: {}", request.cmd)),
    };
    Some(result)
}

fn send_window_op(proxy: &EventLoopProxy<UserEvent>, op: WindowOp) -> Result<Value, String> {
    proxy
        .send_event(UserEvent::Window(op))
        .map(|_| json!(true))
        .map_err(|e| e.to_string())
}

/// Native "Select BS Sunburst.exe" dialog; accepts only .exe files.
/// Runs on a worker thread so the UI stays responsive.
fn pick_game_exe_async(id: u64, proxy: EventLoopProxy<UserEvent>) {
    std::thread::spawn(move || {
        let file = rfd::FileDialog::new()
            .set_title("Select BS Sunburst.exe")
            .add_filter("BS Sunburst (*.exe)", &["exe"])
            .pick_file();

        let result = match file {
            Some(path) => {
                let path = path.to_string_lossy().into_owned();
                if path.to_lowercase().ends_with(".exe") {
                    let mut settings = settings::load();
                    settings.game_path = path.clone();
                    settings::save(&settings).map(|_| json!({ "path": path }))
                } else {
                    Err("Only .exe files are allowed".into())
                }
            }
            None => Ok(json!({ "path": null })), // user cancelled
        };

        let _ = proxy.send_event(UserEvent::IpcReply(reply_json(id, result)));
    });
}

/// Launch the game using the saved path.
fn launch_game() -> Result<Value, String> {
    let settings = settings::load();
    let path = settings.game_path.trim().to_string();

    if path.is_empty() {
        return Err("Select BS Sunburst.exe first".into());
    }
    if !path.to_lowercase().ends_with(".exe") {
        return Err("Only .exe files are allowed".into());
    }
    let exe = std::path::Path::new(&path);
    if !exe.is_file() {
        return Err(format!("File not found: {path}"));
    }

    let mut command = std::process::Command::new(exe);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }

    let child = command
        .spawn()
        .map_err(|e| format!("Failed to start the game: {e}"))?;

    Ok(json!({ "pid": child.id() }))
}
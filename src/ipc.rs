//! IPC bridge.
//!
//! JS sends `window.ipc.postMessage(JSON.stringify({id, cmd, payload}))`,
//! Rust answers via `window.__ipcReply({id, ok, data})` or
//! `window.__ipcReply({id, ok: false, code, detail})` (see error.rs).
//!
//! Add new commands in `dispatch`. Handlers must be fast; long operations
//! (file dialog, network, disk scans) run on a worker thread and reply
//! through the EventLoopProxy when done.

use std::path::Path;

use serde::Deserialize;
use serde_json::{json, Value};
use tao::{event_loop::EventLoopProxy, window::ResizeDirection};

use crate::error::{AppError, Result};
use crate::settings::{self, Settings};
use crate::{detect, update, UserEvent, WindowOp};

const RELEASES_URL: &str = "https://github.com/meetreloot/sunburst-launcher/releases/latest";

/// CreateProcess refuses to start programs that ask for administrator rights.
#[cfg(windows)]
const ERROR_ELEVATION_REQUIRED: i32 =
    windows_sys::Win32::Foundation::ERROR_ELEVATION_REQUIRED as i32;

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
            let reply = reply_json(0, Err(AppError::new("internal", err)));
            let _ = proxy.send_event(UserEvent::IpcReply(reply));
            return;
        }
    };

    // Async commands reply later from their worker thread (dispatch returns None).
    if let Some(result) = dispatch(&request, proxy) {
        let _ = proxy.send_event(UserEvent::IpcReply(reply_json(request.id, result)));
    }
}

fn reply_json(id: u64, result: Result<Value>) -> String {
    match result {
        Ok(data) => json!({ "id": id, "ok": true, "data": data }).to_string(),
        Err(e) => json!({ "id": id, "ok": false, "code": e.code, "detail": e.detail }).to_string(),
    }
}

/// Run a blocking operation on a worker thread and reply when it finishes.
fn spawn_async(
    id: u64,
    proxy: &EventLoopProxy<UserEvent>,
    task: impl FnOnce() -> Result<Value> + Send + 'static,
) {
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        let _ = proxy.send_event(UserEvent::IpcReply(reply_json(id, task())));
    });
}

/// Returns Some(result) for synchronous commands, None for async ones.
fn dispatch(request: &IpcRequest, proxy: &EventLoopProxy<UserEvent>) -> Option<Result<Value>> {
    let payload = &request.payload;
    let result = match request.cmd.as_str() {
        "app_version" => Ok(json!(env!("CARGO_PKG_VERSION"))),

        "get_settings" => Ok(json!(settings::load())),

        "save_settings" => serde_json::from_value::<Settings>(payload.clone())
            .map_err(|e| AppError::new("internal", e))
            .and_then(|s| settings::save(&s).map(|_| json!(true))),

        // Does the saved path still point to an existing file?
        "game_ready" => Ok(json!(Path::new(&settings::load().game_path).is_file())),

        "open_releases" => open_browser(RELEASES_URL),

        // Only GitHub links from release notes may be opened externally.
        "open_url" => {
            let url = payload.as_str().unwrap_or_default();
            if url.starts_with("https://github.com/") {
                open_browser(url)
            } else {
                Err(AppError::new("internal", "blocked non-GitHub URL"))
            }
        }

        // Worker thread: the UAC prompt may block for a long time.
        "launch_game" => {
            spawn_async(request.id, proxy, launch_game);
            return None;
        }

        "pick_game_exe" => {
            spawn_async(request.id, proxy, pick_game_exe);
            return None;
        }

        "find_game" => {
            spawn_async(request.id, proxy, || {
                Ok(json!(
                    detect::find_game().map(|p| p.to_string_lossy().into_owned())
                ))
            });
            return None;
        }

        "check_update" => {
            spawn_async(request.id, proxy, update::check);
            return None;
        }

        "install_update" => {
            spawn_async(request.id, proxy, update::install);
            return None;
        }

        "window_minimize" => send_window_op(proxy, WindowOp::Minimize),
        "window_maximize" => send_window_op(proxy, WindowOp::ToggleMaximize),
        "window_close" => send_window_op(proxy, WindowOp::Close),
        "window_drag" => send_window_op(proxy, WindowOp::Drag),
        "window_state" => send_window_op(proxy, WindowOp::ReportState),
        "window_resize" => match resize_direction(payload.as_str().unwrap_or_default()) {
            Some(direction) => send_window_op(proxy, WindowOp::Resize(direction)),
            None => Err(AppError::new("internal", "bad resize direction")),
        },

        _ => Err(AppError::new("internal", &request.cmd)),
    };
    Some(result)
}

fn send_window_op(proxy: &EventLoopProxy<UserEvent>, op: WindowOp) -> Result<Value> {
    proxy
        .send_event(UserEvent::Window(op))
        .map(|_| json!(true))
        .map_err(|e| AppError::new("internal", e))
}

/// Window edge or corner grabbed in the UI (compass notation).
fn resize_direction(edge: &str) -> Option<ResizeDirection> {
    Some(match edge {
        "n" => ResizeDirection::North,
        "s" => ResizeDirection::South,
        "e" => ResizeDirection::East,
        "w" => ResizeDirection::West,
        "ne" => ResizeDirection::NorthEast,
        "nw" => ResizeDirection::NorthWest,
        "se" => ResizeDirection::SouthEast,
        "sw" => ResizeDirection::SouthWest,
        _ => return None,
    })
}

fn open_browser(url: &str) -> Result<Value> {
    open::that(url)
        .map(|_| json!(true))
        .map_err(|e| AppError::new("open_browser", e))
}

/// Native "Select BS Sunburst.exe" dialog; accepts only .exe files.
fn pick_game_exe() -> Result<Value> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(settings::tr(
            "Select BS Sunburst.exe",
            "Выберите BS Sunburst.exe",
        ))
        .add_filter("BS Sunburst (*.exe)", &["exe"]);

    // Start in the game's directory if a path is already known.
    let current = settings::load().game_path;
    if let Some(dir) = Path::new(&current).parent() {
        if dir.is_dir() {
            dialog = dialog.set_directory(dir);
        }
    }

    let Some(path) = dialog.pick_file() else {
        return Ok(json!({ "path": null })); // user cancelled
    };
    let path = path.to_string_lossy().into_owned();
    let mut settings = settings::load();
    settings.game_path = path.clone();
    settings::save(&settings)?; // rejects anything but .exe
    Ok(json!({ "path": path }))
}

/// Launch the game using the saved path.
fn launch_game() -> Result<Value> {
    let path = settings::load().game_path;
    if path.is_empty() {
        return Err(AppError::code("game_not_set"));
    }
    if !settings::is_exe(&path) {
        return Err(AppError::code("only_exe"));
    }
    let exe = Path::new(&path);
    if !exe.is_file() {
        return Err(AppError::new("game_missing", &path));
    }
    let dir = exe.parent().unwrap_or(exe);

    match std::process::Command::new(exe).current_dir(dir).spawn() {
        Ok(_) => Ok(json!(true)),
        #[cfg(windows)]
        Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED) => {
            crate::win::launch_elevated(exe, dir).map(|_| json!(true))
        }
        Err(e) => Err(AppError::new("game_start", e)),
    }
}

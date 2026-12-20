//! IPC: JS шлёт `window.ipc.postMessage(JSON.stringify({id, cmd, payload}))`,
//! Rust отвечает через `window.__ipcReply({id, ok, data|error})`.
//!
//! Добавляйте новые команды в `dispatch`. Обработчики должны быть быстрыми;
//! для долгих операций запускайте поток и шлите результат через EventLoopProxy.

use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct IpcRequest {
    id: u64,
    cmd: String,
    #[serde(default)]
    payload: Value,
}

/// Разбирает сообщение из JS и возвращает JSON-ответ для window.__ipcReply.
pub fn handle_message(body: &str) -> String {
    let request: IpcRequest = match serde_json::from_str(body) {
        Ok(request) => request,
        Err(err) => {
            return json!({ "id": 0, "ok": false, "error": format!("некорректный запрос: {err}") })
                .to_string();
        }
    };

    match dispatch(&request.cmd, &request.payload) {
        Ok(data) => json!({ "id": request.id, "ok": true, "data": data }).to_string(),
        Err(error) => json!({ "id": request.id, "ok": false, "error": error }).to_string(),
    }
}

fn dispatch(cmd: &str, payload: &Value) -> Result<Value, String> {
    match cmd {
        "app_version" => Ok(json!(env!("CARGO_PKG_VERSION"))),
        "launch_game" => launch_game(payload),
        _ => Err(format!("неизвестная команда: {cmd}")),
    }
}

/// Запуск игры. payload: { "path": "C:\\path\\to\\game.exe", "args": ["..."] }
fn launch_game(payload: &Value) -> Result<Value, String> {
    let path = payload
        .get("path")
        .and_then(Value::as_str)
        .filter(|p| !p.trim().is_empty())
        .ok_or("не указан путь к игре (payload.path)")?;

    let args: Vec<&str> = payload
        .get("args")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    let mut command = std::process::Command::new(path);
    command.args(&args);
    if let Some(dir) = std::path::Path::new(path).parent() {
        command.current_dir(dir);
    }

    let child = command
        .spawn()
        .map_err(|err| format!("не удалось запустить игру: {err}"))?;

    Ok(json!({ "pid": child.id() }))
}
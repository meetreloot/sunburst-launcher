// Do not open a console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod detect;
mod ipc;
mod settings;
mod update;

use std::path::PathBuf;

use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize, Position, Size},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Window, WindowBuilder},
};
use wry::{BackgroundThrottlingPolicy, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

/// Chromium flags inside WebView2 that reduce memory usage.
/// Note: wry passes `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`
/// by default; when using with_additional_browser_args they must be re-added manually.
const BROWSER_ARGS: &str = concat!(
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ",
    "--renderer-process-limit=1 ", // one renderer process instead of several
    "--process-per-site ",
    "--disable-background-networking ",
    "--disable-component-update ",
    "--disable-sync ",
    "--disable-default-apps ",
    "--no-first-run ",
    "--metrics-recording-only ",
    "--js-flags=--max-old-space-size=96", // JS heap cap: the launcher UI is tiny
);

/// Window operations requested from the UI (custom title bar).
pub enum WindowOp {
    Minimize,
    ToggleMaximize,
    Close,
    Drag,
}

/// Events sent to the main thread, where the window and WebView live.
pub enum UserEvent {
    IpcReply(String),
    Window(WindowOp),
}

/// WebView2 data directory (cache, cookies), kept separate and under control.
fn webview_data_dir() -> PathBuf {
    settings::app_data_dir().join("webview")
}

/// Named mutex: a second launcher instance exits immediately.
/// The handle is intentionally kept for the whole process lifetime.
#[cfg(windows)]
fn ensure_single_instance() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = "Local\\SunburstLauncher.SingleInstance\0"
        .encode_utf16()
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return true; // cannot create the mutex: do not block the app
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return false;
    }
    // The raw handle is never closed; the OS releases the mutex on process exit.
    true
}

/// Restore saved window size/position (skips positions outside all monitors).
fn restore_geometry(window: &Window, s: &settings::Settings) {
    if let (Some(w), Some(h)) = (s.window_w, s.window_h) {
        if w >= 560 && h >= 400 {
            window.set_inner_size(Size::Physical(PhysicalSize::new(w, h)));
        }
    }
    if let (Some(x), Some(y)) = (s.window_x, s.window_y) {
        let on_screen = window.available_monitors().any(|m| {
            let p = m.position();
            let sz = m.size();
            x > p.x - w_margin(sz.width)
                && x < p.x + sz.width as i32
                && y > p.y - 32
                && y < p.y + sz.height as i32
        });
        if on_screen {
            window.set_outer_position(Position::Physical(PhysicalPosition::new(x, y)));
        }
    }
    if s.window_maximized {
        window.set_maximized(true);
    }
}

fn w_margin(width: u32) -> i32 {
    // allow the window to hang slightly off the left edge, but keep it grabbable
    (width as i32 / 2).min(200)
}

/// Persist current geometry so the next launch restores it.
fn save_geometry(window: &Window) {
    let mut s = settings::load();
    s.window_maximized = window.is_maximized();
    if !s.window_maximized {
        if let Ok(pos) = window.outer_position() {
            s.window_x = Some(pos.x);
            s.window_y = Some(pos.y);
        }
        let size = window.inner_size();
        s.window_w = Some(size.width);
        s.window_h = Some(size.height);
    }
    let _ = settings::save(&s);
}

fn main() -> wry::Result<()> {
    #[cfg(windows)]
    if !ensure_single_instance() {
        return Ok(());
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Frameless: the UI draws its own Fluent-style title bar.
    let window = WindowBuilder::new()
        .with_title("BS: Sunburst Launcher")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(780.0, 500.0))
        .with_min_inner_size(LogicalSize::new(560.0, 400.0))
        .build(&event_loop)
        .expect("failed to create window");

    restore_geometry(&window, &settings::load());

    let mut web_context = WebContext::new(Some(webview_data_dir()));

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        // The UI is embedded in the binary and served via a custom protocol:
        // on Windows this becomes http://sunburst.localhost/
        .with_url("sunburst://localhost/")
        .with_custom_protocol("sunburst".into(), |_id, request| assets::serve(&request))
        .with_ipc_handler(move |request| {
            ipc::handle_message(request.body(), &proxy);
        })
        // Navigation is locked to our own UI; everything else is blocked.
        .with_navigation_handler(|url| {
            url.starts_with("http://sunburst.localhost") || url.starts_with("sunburst://")
        })
        // Disable browser subsystems the launcher does not need.
        .with_browser_accelerator_keys(false)
        .with_hotkeys_zoom(false)
        .with_autoplay(false)
        .with_general_autofill_enabled(false)
        .with_default_context_menus(cfg!(debug_assertions))
        .with_devtools(cfg!(debug_assertions))
        // Fully suspend WebView tasks while the window is minimized.
        .with_background_throttling(BackgroundThrottlingPolicy::Suspend)
        .with_additional_browser_args(BROWSER_ARGS)
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        // Wait instead of Poll: zero CPU usage while idle.
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                save_geometry(&window);
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::IpcReply(json)) => {
                // JSON is valid JS; hand the reply to window.__ipcReply.
                let _ = webview.evaluate_script(&format!("window.__ipcReply({json});"));
            }
            Event::UserEvent(UserEvent::Window(op)) => match op {
                WindowOp::Minimize => window.set_minimized(true),
                WindowOp::ToggleMaximize => window.set_maximized(!window.is_maximized()),
                WindowOp::Close => {
                    save_geometry(&window);
                    *control_flow = ControlFlow::Exit;
                }
                WindowOp::Drag => {
                    let _ = window.drag_window();
                }
            },
            _ => {}
        }
    });
}

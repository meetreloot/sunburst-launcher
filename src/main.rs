// Do not open a console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod ipc;
mod settings;

use std::path::PathBuf;

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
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

fn main() -> wry::Result<()> {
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
            } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::IpcReply(json)) => {
                // JSON is valid JS; hand the reply to window.__ipcReply.
                let _ = webview.evaluate_script(&format!("window.__ipcReply({json});"));
            }
            Event::UserEvent(UserEvent::Window(op)) => match op {
                WindowOp::Minimize => window.set_minimized(true),
                WindowOp::ToggleMaximize => window.set_maximized(!window.is_maximized()),
                WindowOp::Close => *control_flow = ControlFlow::Exit,
                WindowOp::Drag => {
                    let _ = window.drag_window();
                }
            },
            _ => {}
        }
    });
}
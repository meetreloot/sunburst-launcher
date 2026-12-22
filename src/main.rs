// Do not open a console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod detect;
mod error;
mod ipc;
mod settings;
mod update;
#[cfg(windows)]
mod win;

use std::path::PathBuf;

use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize, Position, Size},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{ResizeDirection, Window, WindowBuilder},
};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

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
    Resize(ResizeDirection),
    /// Tell the UI whether the window is maximized.
    ReportState,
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

/// Named mutex: a second launcher instance exits immediately. After a portable
/// update the new process waits for the old one to exit instead.
/// The handle is intentionally kept for the whole process lifetime.
#[cfg(windows)]
fn ensure_single_instance(wait_for_exit: bool) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name = win::wide("Local\\SunburstLauncher.SingleInstance");
    let mut attempts = if wait_for_exit { 150 } else { 1 };
    loop {
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            // Acquired, or the mutex cannot be created: do not block the app.
            // The raw handle is never closed; the OS releases it on process exit.
            return true;
        }
        unsafe { CloseHandle(handle) };
        attempts -= 1;
        if attempts == 0 {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// The UI cannot be shown: explain why and offer to download the WebView2 Runtime.
#[cfg(windows)]
fn report_webview_error(err: &wry::Error) {
    const DOWNLOAD_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";
    let reason = if wry::webview_version().is_err() {
        settings::tr(
            "Microsoft Edge WebView2 Runtime is not installed. The launcher cannot run without it.",
            "Не установлен Microsoft Edge WebView2 Runtime. Без него лаунчер не работает.",
        )
    } else {
        settings::tr(
            "Microsoft Edge WebView2 could not start. Reinstalling it may help.",
            "Не удалось запустить Microsoft Edge WebView2. Может помочь его переустановка.",
        )
    };
    let question = settings::tr("Open the download page?", "Открыть страницу загрузки?");
    let text = format!("{reason}\n\n{err}\n\n{question}");
    if win::ask_error("BS: Sunburst Launcher", &text) {
        let _ = open::that(DOWNLOAD_URL);
    }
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
/// A minimized window reports bogus values, so the last saved ones are kept.
fn save_geometry(window: &Window) {
    if window.is_minimized() {
        return;
    }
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

fn report_state(webview: &WebView, maximized: bool) {
    let _ = webview.evaluate_script(&format!("window.__windowState?.({maximized});"));
}

fn main() -> wry::Result<()> {
    #[cfg(windows)]
    if !ensure_single_instance(std::env::args().any(|arg| arg == update::AFTER_UPDATE_ARG)) {
        return Ok(());
    }
    update::remove_old_exe();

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
        .with_additional_browser_args(BROWSER_ARGS)
        .build(&window)
        .inspect_err(|_err| {
            #[cfg(windows)]
            report_webview_error(_err);
        })?;

    let mut maximized = window.is_maximized();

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
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                if maximized != window.is_maximized() {
                    maximized = !maximized;
                    report_state(&webview, maximized);
                }
            }
            Event::UserEvent(UserEvent::IpcReply(json)) => {
                // JSON is valid JS; hand the reply to window.__ipcReply.
                let _ = webview.evaluate_script(&format!("window.__ipcReply({json});"));
            }
            Event::UserEvent(UserEvent::Window(op)) => match op {
                WindowOp::Minimize => {
                    save_geometry(&window);
                    window.set_minimized(true);
                }
                WindowOp::ToggleMaximize => window.set_maximized(!window.is_maximized()),
                WindowOp::Close => {
                    save_geometry(&window);
                    *control_flow = ControlFlow::Exit;
                }
                WindowOp::Drag => {
                    let _ = window.drag_window();
                }
                WindowOp::Resize(direction) => {
                    let _ = window.drag_resize_window(direction);
                }
                WindowOp::ReportState => report_state(&webview, window.is_maximized()),
            },
            _ => {}
        }
    });
}

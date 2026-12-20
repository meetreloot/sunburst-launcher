// Не открывать консольное окно в release-сборке.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod ipc;

use std::path::PathBuf;

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{BackgroundThrottlingPolicy, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

/// Аргументы Chromium внутри WebView2, снижающие потребление памяти.
/// Важно: wry по умолчанию передаёт `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`,
/// и при использовании with_additional_browser_args их нужно вернуть вручную.
const BROWSER_ARGS: &str = concat!(
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ",
    "--renderer-process-limit=1 ", // один renderer-процесс вместо нескольких
    "--process-per-site ",         // не плодить процессы на каждый сайт
    "--disable-background-networking ",
    "--disable-component-update ",
    "--disable-sync ",
    "--disable-default-apps ",
    "--no-first-run ",
    "--metrics-recording-only ",
    "--js-flags=--max-old-space-size=96", // лимит JS-кучи: UI лаунчера крошечный
);

/// События, которые фоновые обработчики шлют в главный поток (там живёт WebView).
enum UserEvent {
    IpcReply(String),
}

/// Каталог данных WebView2 (кеш, cookies). Держим его отдельно и под контролем,
/// чтобы не использовать разрастающийся профиль по умолчанию.
fn webview_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("SunburstLauncher").join("webview")
}

fn main() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("BS: Sunburst Launcher")
        .with_inner_size(LogicalSize::new(980.0, 620.0))
        .with_min_inner_size(LogicalSize::new(720.0, 480.0))
        .build(&event_loop)
        .expect("не удалось создать окно");

    let mut web_context = WebContext::new(Some(webview_data_dir()));

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        // UI вшит в бинарник и отдаётся через собственный протокол:
        // на Windows это http://sunburst.localhost/
        .with_url("sunburst://localhost/")
        .with_custom_protocol("sunburst".into(), |_id, request| assets::serve(&request))
        .with_ipc_handler(move |request| {
            let reply = ipc::handle_message(request.body());
            let _ = proxy.send_event(UserEvent::IpcReply(reply));
        })
        // Навигация только внутри нашего UI, всё остальное блокируем.
        .with_navigation_handler(|url| {
            url.starts_with("http://sunburst.localhost") || url.starts_with("sunburst://")
        })
        // Отключаем лишние браузерные подсистемы.
        .with_browser_accelerator_keys(false)
        .with_hotkeys_zoom(false)
        .with_autoplay(false)
        .with_general_autofill_enabled(false)
        .with_default_context_menus(cfg!(debug_assertions))
        .with_devtools(cfg!(debug_assertions))
        // Когда окно свёрнуто (например, запущена игра) — полностью приостанавливаем задачи WebView.
        .with_background_throttling(BackgroundThrottlingPolicy::Suspend)
        .with_additional_browser_args(BROWSER_ARGS)
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        // Wait вместо Poll: нулевая нагрузка на CPU в простое.
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::IpcReply(json)) => {
                // JSON — валидный JS, отдаём ответ в window.__ipcReply.
                let _ = webview.evaluate_script(&format!("window.__ipcReply({json});"));
            }
            _ => {}
        }
    });
}
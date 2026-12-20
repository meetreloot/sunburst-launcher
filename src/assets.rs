//! Serves the UI embedded in the binary via include_str!/include_bytes!.
//! No files on disk and no HTTP server — minimal overhead.

use std::borrow::Cow;

use wry::http::{header, Request, Response, StatusCode};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const STYLE_CSS: &str = include_str!("../ui/style.css");
const APP_JS: &str = include_str!("../ui/app.js");
const LOGO_WEBP: &[u8] = include_bytes!("../ui/logo.webp");
const MARKED_JS: &str = include_str!("../ui/vendor/marked.min.js");
const PURIFY_JS: &str = include_str!("../ui/vendor/purify.min.js");

pub fn serve(request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let (body, mime): (&'static [u8], &str) = match request.uri().path() {
        "/" | "/index.html" => (INDEX_HTML.as_bytes(), "text/html; charset=utf-8"),
        "/style.css" => (STYLE_CSS.as_bytes(), "text/css; charset=utf-8"),
        "/app.js" => (APP_JS.as_bytes(), "text/javascript; charset=utf-8"),
        "/logo.webp" => (LOGO_WEBP, "image/webp"),
        "/vendor/marked.min.js" => (MARKED_JS.as_bytes(), "text/javascript; charset=utf-8"),
        "/vendor/purify.min.js" => (PURIFY_JS.as_bytes(), "text/javascript; charset=utf-8"),
        _ => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Cow::Borrowed(b"not found".as_slice()))
                .unwrap();
        }
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Cow::Borrowed(body))
        .unwrap()
}

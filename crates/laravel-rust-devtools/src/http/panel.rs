//! `/_devtools`: the panel's page, which the launcher opens in a frame. It holds no data: the panel
//! reads the API once it runs.

use laravel::http::{Response, header};

use super::PREFIX;
use super::assets::{PANEL_SCRIPT, PANEL_STYLES};

/// Only the panel's own files, only in a frame of the application's own pages. The page has no
/// inline script or style, so it needs no nonce, and what a trace holds can't run as code even
/// where the panel would show it as markup.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                      connect-src 'self'; font-src 'self'; frame-ancestors 'self'; base-uri 'none'; \
                      form-action 'self'";

/// `GET /_devtools`: the panel's page.
pub(crate) async fn show() -> Response {
    let page = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"color-scheme\" content=\"light dark\"><title>DevTools</title>\
         <link rel=\"stylesheet\" href=\"{PREFIX}/panel.css?v={}\">\
         <script type=\"module\" src=\"{PREFIX}/panel.js?v={}\"></script>\
         </head><body><div id=\"root\"></div></body></html>",
        PANEL_STYLES.version(),
        PANEL_SCRIPT.version(),
    );

    Response::new(page).with_headers([
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CONTENT_SECURITY_POLICY, POLICY),
        (header::X_FRAME_OPTIONS, "SAMEORIGIN"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::CACHE_CONTROL, "private, no-cache"),
    ])
}

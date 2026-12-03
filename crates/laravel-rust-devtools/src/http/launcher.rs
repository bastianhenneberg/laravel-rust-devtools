//! `/_devtools/launcher.js`: the script that shows the toolbar on a page.

use std::sync::LazyLock;

use laravel::http::{Request, Response, StatusCode, header};

/// The launcher, as `frontend/` builds it from its lockfile.
const SCRIPT: &[u8] = include_bytes!("../../dist/launcher.js");

/// The script's version, which each new build changes: FNV-1a of its bytes, in hex.
pub(crate) static VERSION: LazyLock<String> = LazyLock::new(|| {
    let hash = SCRIPT.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
});

/// `GET /_devtools/launcher.js`: the script, or `304` for a browser that holds this version.
pub(crate) async fn show(request: Request) -> Response {
    let tag = format!("\"{}\"", *VERSION);
    let held = request.header(header::IF_NONE_MATCH).is_some_and(|tags| {
        tags.split(',')
            .any(|held| matches!(held.trim(), "*") || held.trim() == tag)
    });
    let response = if held {
        Response::new(StatusCode::NOT_MODIFIED)
    } else {
        Response::new(SCRIPT)
    };

    // The browser asks each time whether it still holds the newest build; the script exists only
    // for those let in, so no shared cache keeps it.
    response.with_headers([
        (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
        (header::CACHE_CONTROL, "private, no-cache"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::ETAG, tag.as_str()),
    ])
}

//! The middleware that marks each page with its trace and adds the toolbar to it.

use std::fmt::Write as _;

use axum::body::{Body, HttpBody};
use laravel::http::{Middleware, Next, Request, Response, StatusCode, header};

use super::access::Access;
use crate::collector::{Running, running};

/// The largest HTML page the toolbar is added to; a larger one passes untouched.
const MAX_PAGE: u64 = 5 * 1024 * 1024;

/// The header that names a response's trace.
pub(crate) const TRACE_HEADER: &str = "x-devtools-trace";

/// Adds `x-devtools-trace` and `Server-Timing` to each response of someone who may see the
/// developer tools, and the toolbar's script to each HTML page among them.
pub(crate) struct Toolbar {
    pub(crate) access: Access,
    /// The key of the collector whose traces the responses name.
    pub(crate) collector: u64,
}

impl Middleware for Toolbar {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let path = request.path();
        if path == super::PREFIX
            || path.starts_with(&format!("{}/", super::PREFIX))
            || path.starts_with("/vendor/devtools/")
        {
            return Ok(next.run(request).await);
        }
        if !self.access.allows(&request).await {
            return Ok(next.run(request).await);
        }
        let head = request.method() == laravel::http::Method::HEAD;

        let response = next.run(request).await;
        let Some(running) = running(self.collector) else {
            return Ok(response);
        };
        let response = marked(response, running);
        if head {
            return Ok(response);
        }

        Ok(with_toolbar(response, running).await)
    }
}

/// The response with its trace's ID and what the trace measured so far.
fn marked(mut response: Response, running: Running) -> Response {
    let mut timing = format!(
        "db;dur={:.1};desc=\"{} {}\"",
        running.query_time.as_secs_f64() * 1000.0,
        running.queries,
        if running.queries == 1 { "query" } else { "queries" }
    );
    let _ = write!(timing, ", app;dur={:.1}", running.elapsed.as_secs_f64() * 1000.0);

    let headers = response.headers_mut();
    if let Ok(value) = running.id.to_string().parse() {
        headers.insert(TRACE_HEADER, value);
    }
    if let Ok(value) = timing.parse() {
        headers.append("server-timing", value);
    }

    response
}

/// The response with the toolbar's script before `</body>`, if it's an HTML page the toolbar can
/// be added to without waiting for a stream or changing a download.
async fn with_toolbar(response: Response, running: Running) -> Response {
    if !takes_toolbar(&response) {
        return response;
    }
    let (mut parts, body) = response.into_http().into_parts();
    // The body is gone once it couldn't be read; there is no page left to send.
    let Ok(page) = axum::body::to_bytes(body, usize::MAX).await else {
        return Response::new(StatusCode::INTERNAL_SERVER_ERROR);
    };
    let Some(at) = closing_body(&page) else {
        return Response::new(axum::http::Response::from_parts(parts, Body::from(page)));
    };

    let script = format!(
        "<script type=\"module\" src=\"/vendor/devtools/launcher.js\" data-trace=\"{}\"></script>",
        running.id
    );
    let page = [&page[..at], script.as_bytes(), &page[at..]].concat();
    // The page is no longer the one its length and entity tag describe.
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.remove(header::ETAG);

    Response::new(axum::http::Response::from_parts(parts, Body::from(page)))
}

/// Whether `response` is a whole HTML page, small enough, sent as it is.
fn takes_toolbar(response: &Response) -> bool {
    let headers = response.headers();
    let html = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.trim_start().to_ascii_lowercase().starts_with("text/html"));
    let download = headers
        .get(header::CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.trim_start().to_ascii_lowercase().starts_with("attachment"));
    let sized = response.body().size_hint().exact().is_some_and(|size| size <= MAX_PAGE);

    html && !download
        && sized
        && !headers.contains_key(header::CONTENT_ENCODING)
        && !matches!(response.status().as_u16(), 100..=199 | 204 | 206 | 304)
}

/// Where the page's last `</body>` starts, in any case.
fn closing_body(page: &[u8]) -> Option<usize> {
    const TAG: &[u8] = b"</body";
    page.windows(TAG.len())
        .rposition(|window| window.eq_ignore_ascii_case(TAG))
}

#[cfg(test)]
mod tests {
    use super::closing_body;

    #[test]
    fn the_script_goes_before_the_last_closing_body() {
        assert_eq!(closing_body(b"<body>a</body>"), Some(7));
        assert_eq!(closing_body(b"<BODY>a</BODY >"), Some(7));
        assert_eq!(closing_body(b"<p>&lt;/body&gt;</p></body></body>"), Some(27));
        assert_eq!(closing_body(b"<p>no body</p>"), None);
        assert_eq!(closing_body(b""), None);
    }
}

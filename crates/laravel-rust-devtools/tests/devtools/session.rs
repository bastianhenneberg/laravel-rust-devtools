//! What the developer tools leave in the application's session: none of their requests becomes
//! the page `Redirect::back()` returns to when the browser sends no `Referer`.
// Test code: `clippy.toml`'s `allow-expect-in-tests` reaches a helper only inside `cfg(test)`.
#![cfg(test)]

use axum::http::Method;
use laravel::http::middleware::PreventRequestForgery;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel_rust_devtools::DevtoolsServiceProvider;

use crate::app::{KEY, No, STRANGER, create_with};
use crate::harness::Root;

#[tokio::test]
async fn back_returns_to_the_application_s_page_not_to_the_developer_tools() {
    let root = Root::named("session-back");
    let app = create_with(
        &root,
        &[("DEVTOOLS_KEY", KEY)],
        DevtoolsServiceProvider::new(),
        |route| {
            route
                .post("/back", async || Redirect::back())
                .without_middleware::<PreventRequestForgery>();
        },
    );

    let page = app.get("/page").await;
    page.assert_ok();
    app.post("/back")
        .with_cookies_from(&page)
        .await
        .assert_redirect_to("http://localhost:8000/page");

    // The trace routes answer `404` for a trace the history doesn't hold, but they are routes all
    // the same, which is what the session goes by.
    let trace = "0123456789abcdef0123456789abcdef";
    for (path, status) in [
        ("/_devtools".to_owned(), 200),
        ("/_devtools/login".to_owned(), 200),
        ("/_devtools/launcher.js".to_owned(), 200),
        ("/_devtools/panel.js".to_owned(), 200),
        ("/_devtools/panel.css".to_owned(), 200),
        ("/_devtools/api/traces".to_owned(), 200),
        (format!("/_devtools/api/traces/{trace}"), 404),
        (format!("/_devtools/api/traces/{trace}/summary"), 404),
    ] {
        let devtools = app.get(&path).with_cookies_from(&page).await;
        assert_eq!(devtools.status().as_u16(), status, "{path}");
        app.post("/back")
            .with_cookies_from(&devtools)
            .await
            .assert_redirect_to("http://localhost:8000/page");
    }
}

#[tokio::test]
async fn the_mark_changes_nothing_but_what_the_session_remembers() {
    let root = Root::named("session-answers");
    let app = create_with(&root, &[("DEVTOOLS_KEY", KEY)], DevtoolsServiceProvider::new(), |_| {});

    // As a `<script>` tag or a `fetch` without headers asks: for anything.
    let launcher = app.get("/_devtools/launcher.js").header("accept", "*/*").await;
    launcher.assert_ok();
    launcher.assert_header("content-type", "text/javascript; charset=utf-8");
    launcher.assert_cookie_present("laravel_session");

    let traces = app.get("/_devtools/api/traces").header("accept", "*/*").await;
    traces.assert_ok();
    traces.assert_header("content-type", "application/json");

    // An error stays the application's HTML error page, as for a request that isn't marked.
    let missing = app
        .get("/_devtools/api/traces/0123456789abcdef0123456789abcdef")
        .header("accept", "*/*")
        .await;
    missing.assert_not_found();
    missing.assert_header("content-type", "text/html; charset=utf-8");
    let unknown = app.get("/nothing").header("accept", "*/*").await;
    unknown.assert_not_found();
    assert_eq!(missing.text(), unknown.text());

    // The login form still goes back with its error, not with JSON.
    let login = app.get("/_devtools/login").await;
    login.assert_ok();
    app.post("/_devtools/login")
        .with_cookies_from(&login)
        .header("referer", "http://localhost:8000/_devtools/login")
        .form([("key", "")])
        .await
        .assert_redirect_to("http://localhost:8000/_devtools/login");
}

/// Where `Redirect::back()` without a `Referer` goes after `path`, asked from `ip` after `/page`.
async fn back_after(app: &Application, ip: [u8; 4], path: &str) -> String {
    back_after_asking(app, ip, |page| app.get(path).with_ip(ip).with_cookies_from(page)).await
}

/// The same, after `ask`ing the way it builds the request after `/page`.
async fn back_after_asking(app: &Application, ip: [u8; 4], ask: impl FnOnce(&TestResponse) -> TestRequest) -> String {
    let page = app.get("/page").with_ip(ip).await;
    let asked = ask(&page).await;
    let back = app.post("/back").with_ip(ip).with_cookies_from(&asked).await;
    back.header("location").unwrap_or_default().to_owned()
}

#[tokio::test]
async fn whom_they_turn_away_the_session_treats_as_on_a_path_no_route_takes() {
    let root = Root::named("session-turned-away");
    for provider in [
        DevtoolsServiceProvider::new(),
        DevtoolsServiceProvider::new().with_admitting_gate(No),
    ] {
        let app = create_with(&root, &[("DEVTOOLS_KEY", KEY)], provider, |route| {
            route
                .fallback(async || laravel::abort(404))
                .without_middleware::<PreventRequestForgery>();
            route
                .post("/back", async || Redirect::back())
                .without_middleware::<PreventRequestForgery>();
        });

        // A path no route takes is the page the session remembers, for everyone.
        for path in ["/nothing", "/_devtools/nothing", "/_devtools-routes/launcher.js"] {
            for ip in [STRANGER, [127, 0, 0, 1]] {
                assert_eq!(
                    back_after(&app, ip, path).await,
                    format!("http://localhost:8000{path}"),
                    "{path}"
                );
            }
        }
        // Neither is an `XMLHttpRequest` nor a `HEAD`, on a route of the developer tools or not.
        for path in ["/nothing", "/_devtools/launcher.js"] {
            let ajax = back_after_asking(&app, STRANGER, |page| {
                app.get(path)
                    .with_ip(STRANGER)
                    .header("x-requested-with", "XMLHttpRequest")
                    .with_cookies_from(page)
            });
            assert_eq!(ajax.await, "http://localhost:8000/page", "{path}");
            let head = back_after_asking(&app, STRANGER, |page| {
                app.request(Method::HEAD, path)
                    .with_ip(STRANGER)
                    .with_cookies_from(page)
            });
            assert_eq!(head.await, "http://localhost:8000/page", "{path}");
        }
        // So is a route of the developer tools for whom they turn away, and for whom they let in,
        // it isn't.
        for path in ["/_devtools", "/_devtools/launcher.js", "/_devtools/api/traces"] {
            assert_eq!(
                back_after(&app, STRANGER, path).await,
                format!("http://localhost:8000{path}"),
                "{path}"
            );
            assert_eq!(
                back_after(&app, [127, 0, 0, 1], path).await,
                "http://localhost:8000/page",
                "{path}"
            );
        }
    }
}

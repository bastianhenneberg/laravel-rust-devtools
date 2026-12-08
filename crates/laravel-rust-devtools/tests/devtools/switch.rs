//! The switch: off, the developer tools are gone for everyone, and record nothing.
// Test code: `clippy.toml`'s `allow-expect-in-tests` reaches a helper only inside `cfg(test)`.
#![cfg(test)]

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_rust_devtools::{DevtoolsGate, DevtoolsServiceProvider};

use crate::app::{KEY, STRANGER, create};
use crate::harness::Root;

fn root(test: &str) -> Root {
    Root::named(&format!("switch-{test}"))
}

/// Lets everyone in, wherever their browser is.
struct Everyone;

impl DevtoolsGate for Everyone {
    fn allows(&self, _request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }
}

/// Every path of the developer tools, each for a method its route has.
const PATHS: [(&str, &str); 6] = [
    ("GET", "/_devtools"),
    ("GET", "/_devtools/launcher.js"),
    ("GET", "/_devtools/api/traces"),
    ("DELETE", "/_devtools/api/traces"),
    ("GET", "/_devtools/login"),
    ("POST", "/_devtools/login"),
];

async fn send(app: &Application, method: &str, path: &str, ip: Option<[u8; 4]>) -> TestResponse {
    let request = match method {
        "GET" => app.get(path),
        "DELETE" => app.delete(path),
        _ => app.post(path).form([("key", KEY)]),
    };
    match ip {
        Some(ip) => request.with_ip(ip).await,
        None => request.await,
    }
}

#[tokio::test]
async fn switched_off_they_are_gone_for_everyone() {
    let root = root("off");
    let app = create(
        &root,
        &[("DEVTOOLS_KEY", KEY)],
        DevtoolsServiceProvider::new().with_admitting_gate(Everyone),
    );
    app.get("/_devtools/api/traces").await.assert_ok();
    assert!(app.scope(laravel_rust_devtools::is_active).await.unwrap());

    app.scope(laravel_rust_devtools::deactivate).await.unwrap();

    assert!(!app.scope(laravel_rust_devtools::is_active).await.unwrap());
    // This machine, a gate that lets everyone in and the key's login page alike.
    for ip in [None, Some(STRANGER)] {
        for (method, path) in PATHS {
            let gone = send(&app, method, path, ip).await;
            gone.assert_not_found();
            gone.assert_cookie_missing("devtools_key");
        }
    }
    app.get("/page").await.assert_ok();

    app.scope(laravel_rust_devtools::activate).await.unwrap();

    app.get("/_devtools/api/traces").await.assert_ok();
    app.get("/_devtools/api/traces").with_ip(STRANGER).await.assert_ok();
    app.get("/_devtools/login").with_ip(STRANGER).await.assert_ok();
}

/// A switch the store can't give counts as off, rather than as the default.
#[tokio::test]
async fn a_switch_that_cannot_be_read_is_off() {
    let root = root("unreadable");
    let app = create(
        &root,
        &[("FEATURE_STORE", "database"), ("DB_FEATURE_TABLE", "nowhere")],
        DevtoolsServiceProvider::new(),
    );

    let unreadable = app.scope(laravel_rust_devtools::is_active).await.unwrap_err();
    assert!(unreadable.to_string().contains("nowhere"), "{unreadable}");
    app.get("/_devtools/api/traces").await.assert_not_found();
    app.get("/page").await.assert_ok();
}

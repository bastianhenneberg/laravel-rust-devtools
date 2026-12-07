//! Whom the developer tools turn away can't tell them from a path no route takes: each request is
//! compared with its twin under `/_xdevtools`, which no route takes, in its status, its body, its
//! header names and the page `Redirect::back()` returns to after it.
// Test code: `clippy.toml`'s `allow-expect-in-tests` reaches a helper only inside `cfg(test)`.
#![cfg(test)]

use axum::http::Method;
use laravel::http::middleware::PreventRequestForgery;
use laravel::testing::prelude::*;
use laravel_rust_devtools::DevtoolsServiceProvider;

use crate::app::{Developer, KEY, No, STRANGER, create_with};
use crate::harness::Root;

const THIS_MACHINE: [u8; 4] = [127, 0, 0, 1];

const ID: &str = "0123456789abcdef0123456789abcdef";

/// What a request got, and where `Redirect::back()` without a `Referer` went after it.
#[derive(Debug, PartialEq)]
struct Seen {
    status: u16,
    body: String,
    header_names: Vec<String>,
    back: String,
}

/// Who asks: from where, and whether signed in, which the gate `Developer` lets in.
#[derive(Clone, Copy)]
struct Asker {
    name: &'static str,
    ip: [u8; 4],
    signed_in: bool,
}

const ASKERS: [Asker; 3] = [
    Asker {
        name: "stranger",
        ip: STRANGER,
        signed_in: false,
    },
    Asker {
        name: "signed-in stranger",
        ip: STRANGER,
        signed_in: true,
    },
    Asker {
        name: "this machine",
        ip: THIS_MACHINE,
        signed_in: false,
    },
];

/// A way a request may come: as a browser asks for a page, and as scripts and prefetches do.
struct Kind {
    name: &'static str,
    method: Method,
    headers: &'static [(&'static str, &'static str)],
}

const KINDS: [Kind; 7] = [
    Kind {
        name: "GET",
        method: Method::GET,
        headers: &[],
    },
    Kind {
        name: "HEAD",
        method: Method::HEAD,
        headers: &[],
    },
    Kind {
        name: "XMLHttpRequest",
        method: Method::GET,
        headers: &[("x-requested-with", "XMLHttpRequest")],
    },
    Kind {
        name: "Sec-Purpose",
        method: Method::GET,
        headers: &[("sec-purpose", "prefetch")],
    },
    Kind {
        name: "Purpose",
        method: Method::GET,
        headers: &[("purpose", "Prefetch")],
    },
    Kind {
        name: "JSON",
        method: Method::GET,
        headers: &[("accept", "application/json")],
    },
    Kind {
        name: "Inertia",
        method: Method::GET,
        headers: &[("x-inertia", "true"), ("x-requested-with", "XMLHttpRequest")],
    },
];

/// A gate, and from whom the developer tools hide that they are there with it.
struct Gate {
    name: &'static str,
    provider: DevtoolsServiceProvider,
    hidden_from: fn(Asker) -> bool,
}

fn is_stranger(asker: Asker) -> bool {
    asker.ip == STRANGER
}

/// The path under `/_xdevtools` that stands for `path`, and back.
fn twin(path: &str) -> String {
    path.replacen("/_devtools", "/_xdevtools", 1)
}

fn untwin(path: &str) -> String {
    path.replacen("/_xdevtools", "/_devtools", 1)
}

async fn ask(app: &Application, asker: Asker, kind: &Kind, path: &str) -> Seen {
    let page = if asker.signed_in {
        let signed_in = app.get("/sign-in").with_ip(asker.ip).await;
        app.get("/page").with_ip(asker.ip).with_cookies_from(&signed_in).await
    } else {
        app.get("/page").with_ip(asker.ip).await
    };
    let mut request = app
        .request(kind.method.clone(), path)
        .with_ip(asker.ip)
        .with_cookies_from(&page);
    for (name, value) in kind.headers {
        request = request.header(name, value);
    }
    let answer = request.await;
    let back = app.post("/back").with_ip(asker.ip).with_cookies_from(&answer).await;
    let mut header_names: Vec<String> = answer.headers().keys().map(|name| name.as_str().to_owned()).collect();
    header_names.sort();

    Seen {
        status: answer.status().as_u16(),
        body: answer.text(),
        header_names,
        back: back
            .header("location")
            .unwrap_or_default()
            .replace("http://localhost:8000", ""),
    }
}

#[tokio::test]
async fn whom_they_turn_away_sees_what_a_path_no_route_takes_gets() {
    let root = Root::named("twin");
    let trace = format!("/_devtools/api/traces/{ID}");
    let summary = format!("/_devtools/api/traces/{ID}/summary");
    let paths = [
        "/_devtools",
        "/_devtools?x=1",
        "/_devtools/",
        "/_devtools/?x=1",
        "/_devtools/launcher.js",
        "/_devtools/launcher.js?x=1&y=%2F",
        "/_devtools/launcher.js/",
        "/_devtools/panel.css",
        "/_devtools/api/traces",
        "/_devtools/api/traces/",
        &trace,
        &summary,
        "/_devtools/logout",
        "/_devtools/login",
        "/_devtools/nothing",
        "/_devtools/nothing?x=1",
        "/_devtools-routes/launcher.js",
        "/_devtools-routes/",
    ];
    // Everyone the rules keep out and the gate doesn't let in. A narrowing gate may turn away this
    // machine too, but the rules already let it see that the developer tools are there.
    let gates = [
        Gate {
            name: "no gate",
            provider: DevtoolsServiceProvider::new(),
            hidden_from: is_stranger,
        },
        Gate {
            name: "narrowing No",
            provider: DevtoolsServiceProvider::new().with_gate(No),
            hidden_from: is_stranger,
        },
        Gate {
            name: "narrowing Developer",
            provider: DevtoolsServiceProvider::new().with_gate(Developer),
            hidden_from: is_stranger,
        },
        Gate {
            name: "admitting No",
            provider: DevtoolsServiceProvider::new().with_admitting_gate(No),
            hidden_from: is_stranger,
        },
        Gate {
            name: "admitting Developer",
            provider: DevtoolsServiceProvider::new().with_admitting_gate(Developer),
            hidden_from: |asker| is_stranger(asker) && !asker.signed_in,
        },
    ];

    let mut leaks = Vec::new();
    for gate in gates {
        for key in [true, false] {
            let envs: &[(&str, &str)] = if key { &[("DEVTOOLS_KEY", KEY)] } else { &[] };
            let app = create_with(&root, envs, gate.provider.clone(), |route| {
                route
                    .fallback(async || laravel::abort(404))
                    .without_middleware::<PreventRequestForgery>();
                route
                    .post("/back", async || Redirect::back())
                    .without_middleware::<PreventRequestForgery>();
            });
            for asker in ASKERS {
                for path in paths {
                    // With a key, its login page is open to everyone.
                    let open = key && path.starts_with("/_devtools/login");
                    if !(gate.hidden_from)(asker) || open {
                        continue;
                    }
                    for kind in &KINDS {
                        let seen = ask(&app, asker, kind, path).await;
                        let mut expected = ask(&app, asker, kind, &twin(path)).await;
                        expected.back = untwin(&expected.back);
                        if seen != expected {
                            leaks.push(format!(
                                "{}, key {key}, {}, {} {path}: {seen:?}\n  a path no route takes: {expected:?}",
                                gate.name, asker.name, kind.name
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(leaks.is_empty(), "{} differ:\n{}", leaks.len(), leaks.join("\n"));
}

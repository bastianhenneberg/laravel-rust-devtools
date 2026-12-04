//! What the developer tools add to an application's HTTP side, and who sees it: the toolbar on its
//! pages, the API under `/_devtools/api`, and the login page for the key.
//!
//! A response names its trace only when the collector records, and the collector joins the
//! subscriber `init_logging` installs, once a process. The tests that look at the toolbar therefore
//! run again in a process of their own; the others see the routes, which answer the same with or
//! without a recording.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::ConnectInfo;
use axum::http::{HeaderValue, Method, header};
use laravel::http::middleware::PreventRequestForgery;
use laravel::http::{Download, Streamed};
use laravel::queue::{Queueable, job};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use tower::ServiceExt;

use super::alone;
use crate::file_store::FileStore;
use crate::store::Store;
use crate::trace::{Trace, TraceKind};
use crate::{DevtoolsGate, DevtoolsServiceProvider};

const KEY: &str = "a-key-of-thirty-two-or-more-characters";

/// One application key for every test, so a cookie one application encrypted, another reads.
const APP_KEY: &str = "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

/// A browser on another machine.
const STRANGER: [u8; 4] = [203, 0, 113, 7];

/// A proxy in a Docker network, such as the one in front of a development stack.
const PROXY: [u8; 4] = [172, 18, 0, 2];

/// The root of a test's application, removed when the test ends, also when it fails.
struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Root {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

fn root(test: &str) -> Root {
    Root(super::scratch().join(format!("http-{test}-{}", std::process::id())))
}

/// A local application with the developer tools, as `provider` sets them up.
fn create(root: &Path, envs: &[(&str, &str)], provider: DevtoolsServiceProvider) -> Application {
    create_with(root, envs, provider, Fallback::None)
}

/// What the application answers for a path no route takes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fallback {
    /// The router's own `404`, outside the `web` group.
    None,
    /// `laravel::abort(404)` in the `web` group, CSRF check included.
    Checked,
    /// `laravel::abort(404)` in the `web` group without the CSRF check, as the README advises.
    Unchecked,
}

/// The same, with `fallback` as its answer for a path no route takes.
fn create_with(
    root: &Path,
    envs: &[(&str, &str)],
    provider: DevtoolsServiceProvider,
    fallback: Fallback,
) -> Application {
    super::configure()
        .with_envs([
            ("APP_BASE_PATH", root.to_string_lossy().as_ref()),
            ("APP_ENV", "local"),
            ("APP_URL", "http://localhost:8000"),
            ("APP_KEY", APP_KEY),
        ])
        .with_envs(envs.iter().copied())
        .with_providers(move |providers| {
            providers.add(provider.clone());
        })
        .with_routing(move |routing, _| {
            routing.web(move |route| {
                route.get("/page", async || -> laravel::Result<laravel::view::Html> {
                    laravel::db::query!("SELECT 1").statement().await?;
                    Ok(laravel::view::Html::raw("<html><body><h1>Orders</h1></body></html>"))
                });
                route.get("/json", async || Json(serde_json::json!({ "orders": [] })));
                route.get("/sign-in", async |request: Request| -> laravel::Result<&'static str> {
                    request.session()?.put("developer", true);
                    Ok("signed in")
                });
                route.get("/tagged", async || {
                    let mut page =
                        laravel::http::Response::new(laravel::view::Html::raw("<html><body>orders</body></html>"));
                    page.headers_mut()
                        .insert(header::ETAG, HeaderValue::from_static("\"orders\""));
                    page
                });
                route.get("/nonce", async || {
                    let mut page = laravel::http::Response::new(laravel::view::Html::raw(
                        "<html><body><script nonce=\"other\"></script></body></html>",
                    ));
                    page.headers_mut().insert(
                        "content-security-policy",
                        HeaderValue::from_static(
                            "default-src 'self'; script-src 'nonce-r4nd0m+/=' 'strict-dynamic'; style-src 'self'",
                        ),
                    );
                    page
                });
                route.get("/nonce-in-page", async || {
                    laravel::view::Html::raw(
                        "<html><head><SCRIPT type=\"module\" NONCE='fr0m-page_'></SCRIPT></head><body></body></html>",
                    )
                });
                route.get("/nonce-not-a-nonce", async || {
                    laravel::view::Html::raw("<html><head><script nonce=\"a<b c\"></script></head><body></body></html>")
                });
                route.get("/partial", async || {
                    laravel::http::Response::new(laravel::view::Html::raw("ers</p></body></html>")).with_status(206)
                });
                route.get("/download", async || {
                    Download::new("orders.html", "<html><body>orders</body></html>")
                });
                route.get("/stream", async || {
                    Streamed::channel(async |sender| {
                        sender.send("<html><body>orders</body></html>").await?;
                        Ok(())
                    })
                    .content_type("text/html; charset=utf-8")
                });
                match fallback {
                    Fallback::None => {}
                    Fallback::Checked => {
                        route.fallback(async || laravel::abort(404));
                    }
                    Fallback::Unchecked => {
                        route
                            .fallback(async || laravel::abort(404))
                            .without_middleware::<PreventRequestForgery>();
                    }
                }
            });
        })
        .create()
}

fn local(root: &Path) -> Application {
    create(root, &[], DevtoolsServiceProvider::new())
}

#[derive(Debug, Queueable)]
struct Flush;

#[job]
impl Flush {
    async fn handle(self) -> laravel::Result<()> {
        laravel::db::query!("SELECT 1").statement().await?;
        Ok(())
    }
}

/// Three traces in the history under `root`, the newest last: a request, a job and a request.
fn seed(root: &Path) -> Vec<Trace> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    let traces: Vec<Trace> = [("request", "GET /orders"), ("job", "SendInvoice"), ("request", "GET /")]
        .into_iter()
        .enumerate()
        .map(|(n, (kind, name))| {
            serde_json::from_value(serde_json::json!({
                "id": format!("{now:012x}{n:020x}"),
                "kind": kind,
                "name": name,
                "started_at_ms": now,
                "duration_us": 1000,
                "status": null,
                "failed": false,
                "fields": {},
                "spans": [],
                "logs": [],
                "dropped": { "spans": 0, "logs": 0 },
            }))
            .unwrap()
        })
        .collect();
    let store = FileStore::new(root.join("storage/devtools"));
    for trace in &traces {
        store.put(trace.clone());
    }
    traces
}

fn names(response: &TestResponse) -> Vec<String> {
    response
        .json()
        .as_array()
        .into_iter()
        .flatten()
        .map(|summary| summary["name"].as_str().unwrap_or_default().to_owned())
        .collect()
}

struct Yes;

impl DevtoolsGate for Yes {
    fn allows(&self, _request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }
}

struct No;

impl DevtoolsGate for No {
    fn allows(&self, _request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(false))
    }
}

struct Broken;

impl DevtoolsGate for Broken {
    fn allows(&self, _request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Err(std::io::Error::other("the gate's database is down").into()))
    }
}

/// Whoever signed in at `/sign-in`, as the session tells.
struct Developer;

impl DevtoolsGate for Developer {
    fn allows(&self, request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(request.session().map(|session| session.has("developer")))
    }
}

/// Serve the toolbar's cases in an application that records, as its process would.
fn recording(root: &Path, app: &Application, cases: impl AsyncFnOnce(&Application)) {
    let _logger = app.init_logging().unwrap();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            app.boot().await.unwrap();
            cases(app).await;
            // Everything is written before the test removes the application's root: the history is
            // written in order, and a last job is in it once all before it are. Its trace is
            // handed over when its span closes, which SQLite's worker thread may delay past the job.
            app.scope(async || Flush.dispatch_sync().await).await.unwrap();
            let history = FileStore::new(root.join("storage/devtools"));
            let started = std::time::Instant::now();
            while !history
                .list()
                .unwrap()
                .iter()
                .any(|summary| summary.kind == TraceKind::Job)
                && started.elapsed() < std::time::Duration::from_secs(2)
            {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        });
}

// The toolbar.

#[test]
fn a_page_on_this_machine_gets_the_toolbar() {
    if !alone!(a_page_on_this_machine_gets_the_toolbar) {
        return;
    }
    let root = root("toolbar");
    recording(&root, &local(&root), async |app| {
        let page = app.get("/page").await;
        page.assert_ok();
        let trace = page.header("x-devtools-trace").unwrap_or_default().to_owned();
        assert_eq!(trace.len(), 32, "{trace:?}");
        let launcher = app.get("/_devtools/launcher.js").await;
        let version = launcher.header("etag").unwrap_or_default().trim_matches('"').to_owned();
        assert_eq!(version.len(), 16, "{version:?}");
        page.assert_see_html(&format!(
            "<h1>Orders</h1><script type=\"module\" src=\"/_devtools/launcher.js?v={version}\" data-devtools-trace=\"{trace}\"></script></body>"
        ));
        page.assert_header_contains("server-timing", "db;dur=");
        page.assert_header_contains("server-timing", "desc=\"1 query\"");
        page.assert_header_contains("server-timing", "app;dur=");

        // The trace the header names is the one the history keeps for the page. It is handed over
        // when the request's span closes, which SQLite's worker thread may delay past the response.
        let history = FileStore::new(root.join("storage/devtools"));
        let id = trace.parse().unwrap();
        let started = std::time::Instant::now();
        let kept = loop {
            let kept = history.get(id).unwrap();
            if kept.is_some() || started.elapsed() > std::time::Duration::from_secs(2) {
                break kept;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        };
        assert_eq!(kept.map(|trace| trace.name), Some("GET /page".to_owned()));

        // Other responses carry the header, and keep their body.
        let json = app.get("/json").await;
        json.assert_header_present("x-devtools-trace");
        assert_eq!(json.json(), serde_json::json!({ "orders": [] }));
        for path in ["/download", "/stream"] {
            let response = app.get(path).await;
            response.assert_header_present("x-devtools-trace");
            assert_eq!(response.text(), "<html><body>orders</body></html>", "{path}");
        }
        let partial = app.get("/partial").await;
        partial.assert_header_present("x-devtools-trace");
        assert_eq!(partial.text(), "ers</p></body></html>");

        // Under a policy with a nonce, the script carries it: from the policy's header first, else
        // from a script of the page; a value that isn't a nonce is left out.
        let version = format!("/_devtools/launcher.js?v={version}");
        app.get("/nonce").await.assert_see_html(&format!(
            "<script type=\"module\" src=\"{version}\" nonce=\"r4nd0m+/=\" data-devtools-trace="
        ));
        app.get("/nonce-in-page").await.assert_see_html(&format!(
            "<script type=\"module\" src=\"{version}\" nonce=\"fr0m-page_\" data-devtools-trace="
        ));
        app.get("/nonce-not-a-nonce").await.assert_see_html(&format!(
            "<script type=\"module\" src=\"{version}\" data-devtools-trace="
        ));

        // A page that gets the script isn't the one its entity tag names.
        let tagged = app.get("/tagged").await;
        tagged.assert_see_html("launcher.js");
        tagged.assert_header_missing("etag");
    });
}

#[test]
fn a_page_for_anyone_else_is_untouched() {
    if !alone!(a_page_for_anyone_else_is_untouched) {
        return;
    }
    let root = root("strangers");
    recording(&root, &local(&root), async |app| {
        let untouched = [
            ("another machine", app.get("/page").with_ip(STRANGER).await),
            ("a proxy", app.get("/page").with_ip(PROXY).await),
            (
                "this machine's host name only",
                app.get("/page").header("host", "example.com").await,
            ),
            (
                "a proxy on this machine",
                app.get("/page").header("x-real-ip", "203.0.113.7").await,
            ),
            (
                "a cookie that isn't the key",
                app.get("/page").with_ip(STRANGER).cookie("devtools_key", KEY).await,
            ),
        ];
        for (who, page) in untouched {
            page.assert_ok();
            page.assert_header_missing("x-devtools-trace");
            page.assert_header_missing("server-timing");
            assert_eq!(page.text(), "<html><body><h1>Orders</h1></body></html>", "{who}");
        }
    });
}

#[test]
fn a_gate_that_says_no_hides_the_toolbar() {
    if !alone!(a_gate_that_says_no_hides_the_toolbar) {
        return;
    }
    let root = root("gate");
    recording(
        &root,
        &create(&root, &[], DevtoolsServiceProvider::new().with_gate(No)),
        async |app| {
            let page = app.get("/page").await;
            page.assert_header_missing("x-devtools-trace");
            page.assert_dont_see("launcher.js");
        },
    );
}

/// Behind a proxy, without the key, whom an admitting gate lets in gets the toolbar, and whom it
/// turns away an untouched page.
#[test]
fn an_admitting_gate_gives_the_toolbar_without_the_key() {
    if !alone!(an_admitting_gate_gives_the_toolbar_without_the_key) {
        return;
    }
    let root = root("admitting");
    recording(
        &root,
        &create(
            &root,
            &[("DEVTOOLS_LOCAL", "false")],
            DevtoolsServiceProvider::new().with_admitting_gate(Developer),
        ),
        async |app| {
            let stranger = app.get("/page").with_ip(PROXY).await;
            stranger.assert_header_missing("x-devtools-trace");
            assert_eq!(stranger.text(), "<html><body><h1>Orders</h1></body></html>");

            let signed_in = app.get("/sign-in").with_ip(PROXY).await;
            let page = app.get("/page").with_ip(PROXY).with_cookies_from(&signed_in).await;
            page.assert_header_present("x-devtools-trace");
            page.assert_see_html("<h1>Orders</h1><script type=\"module\" src=\"/_devtools/launcher.js?v=");
        },
    );
}

// Who gets in.

#[tokio::test]
async fn this_machine_gets_in() {
    let root = root("machine");
    let app = local(&root);

    app.get("/_devtools/api/traces").await.assert_ok();
    app.get("/_devtools/api/traces")
        .header("host", "127.0.0.1:8000")
        .await
        .assert_ok();
    app.get("/_devtools/api/traces")
        .header("host", "[::1]:8000")
        .await
        .assert_ok();
}

/// An application that trusts a proxy on its own machine, so the kernel keeps the forwarded
/// headers it removes from anyone else.
fn trusting_this_machine(root: &Path) -> Application {
    super::configure()
        .with_envs([
            ("APP_BASE_PATH", root.to_string_lossy().as_ref()),
            ("APP_ENV", "local"),
            ("APP_URL", "http://localhost:8000"),
        ])
        .with_providers(|providers| {
            providers.add(DevtoolsServiceProvider::new());
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["127.0.0.1"]);
        })
        .create()
}

/// Each rule for this machine, broken alone, shuts the request out: the same request without it
/// gets in.
#[tokio::test]
async fn each_rule_for_this_machine_shuts_out_on_its_own() {
    let root = root("rules");
    let app = local(&root);
    app.get("/_devtools/api/traces").await.assert_ok();

    // The peer isn't a loopback address.
    for peer in [STRANGER, PROXY, [10, 0, 0, 1], [192, 168, 1, 2]] {
        app.get("/_devtools/api/traces").with_ip(peer).await.assert_not_found();
    }
    // The host isn't this machine, or isn't a host: the framework would read such a one as
    // `localhost`.
    for host in [
        "devstack.example.com",
        "10.0.0.1:8000",
        "localhost.example.com",
        "",
        "evil example.com",
        "x:abc",
        "evil.example.com:abc",
        "localhost:abc",
    ] {
        app.get("/_devtools/api/traces")
            .header("host", host)
            .await
            .assert_not_found();
    }
    // A header a proxy adds, which the kernel leaves in place.
    for header in [
        "x-forwarded-server",
        "x-real-ip",
        "via",
        "cf-connecting-ip",
        "true-client-ip",
        "x-client-ip",
        "fastly-client-ip",
    ] {
        app.get("/_devtools/api/traces")
            .header(header, "127.0.0.1")
            .await
            .assert_not_found();
    }

    // The forwarded headers the kernel removes unless the proxy is trusted: from a trusted proxy,
    // each one alone shuts out.
    let trusting = trusting_this_machine(&root);
    trusting.get("/_devtools/api/traces").await.assert_ok();
    for (header, value) in [
        ("forwarded", "for=127.0.0.1"),
        ("x-forwarded-for", "127.0.0.1"),
        ("x-forwarded-host", "localhost"),
        ("x-forwarded-port", "8000"),
        ("x-forwarded-prefix", "/"),
        ("x-forwarded-proto", "http"),
    ] {
        trusting
            .get("/_devtools/api/traces")
            .header(header, value)
            .await
            .assert_not_found();
    }
}

/// A request without a `Host` header, sent straight to the router: the framework's test client
/// always adds one.
#[tokio::test]
async fn a_request_without_a_host_is_someone_else_s() {
    let root = root("no-host");
    let app = local(&root);
    app.boot().await.unwrap();
    let router = app.into_router();
    let request = |host: Option<&str>| {
        let mut request = axum::http::Request::get("/_devtools/api/traces");
        if let Some(host) = host {
            request = request.header(header::HOST, host);
        }
        let mut request = request.body(axum::body::Body::empty()).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50_000))));
        request
    };

    let with_host = router.clone().oneshot(request(Some("localhost:8000"))).await.unwrap();
    assert_eq!(with_host.status(), 200);
    let without = router.oneshot(request(None)).await.unwrap();
    assert_eq!(without.status(), 404);
}

#[tokio::test]
async fn a_trusted_proxy_s_client_is_someone_else() {
    let root = root("trusted");
    let app = super::configure()
        .with_envs([
            ("APP_BASE_PATH", root.to_string_lossy().as_ref()),
            ("APP_ENV", "local"),
            ("APP_URL", "http://localhost:8000"),
        ])
        .with_providers(|providers| {
            providers.add(DevtoolsServiceProvider::new());
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["*"]);
        })
        .create();

    // A proxy on this machine forwards a stranger's request, or a stranger claims to be local.
    for client in ["203.0.113.7", "127.0.0.1"] {
        app.get("/_devtools/api/traces")
            .header("x-forwarded-for", client)
            .await
            .assert_not_found();
    }
}

#[tokio::test]
async fn an_application_may_shut_this_machine_out() {
    let root = root("shut");
    let app = create(&root, &[("DEVTOOLS_LOCAL", "false")], DevtoolsServiceProvider::new());

    app.get("/_devtools/api/traces").await.assert_not_found();
}

#[tokio::test]
async fn the_gate_has_the_last_word() {
    let root = root("last-word");
    for (gate, status) in [
        (DevtoolsServiceProvider::new().with_gate(Yes), 200),
        (DevtoolsServiceProvider::new().with_gate(No), 404),
        (DevtoolsServiceProvider::new().with_gate(Broken), 404),
    ] {
        let app = create(&root, &[], gate);
        app.get("/_devtools/api/traces").await.assert_status(status);
    }
    // A gate lets in no one the rules keep out.
    let app = create(&root, &[], DevtoolsServiceProvider::new().with_gate(Yes));
    app.get("/_devtools/api/traces")
        .with_ip(STRANGER)
        .await
        .assert_not_found();
}

/// An admitting gate lets in whom it allows wherever their browser is, after the session has
/// started, without the key: the panel, its files and the API, reading and clearing.
#[tokio::test]
async fn an_admitting_gate_lets_in_without_the_key() {
    let root = root("admits");
    let app = create(
        &root,
        &[("DEVTOOLS_LOCAL", "false")],
        DevtoolsServiceProvider::new().with_admitting_gate(Developer),
    );
    let traces = seed(&root);
    let signed_in = app.get("/sign-in").with_ip(PROXY).await;
    let get = |path: String| app.get(path).with_ip(PROXY).with_cookies_from(&signed_in);

    app.get("/_devtools/api/traces").with_ip(PROXY).await.assert_not_found();
    app.get("/_devtools/api/traces").await.assert_not_found();

    assert_eq!(names(&get("/_devtools/api/traces".into()).await).len(), 3);
    get(format!("/_devtools/api/traces/{}", traces[0].id)).await.assert_ok();
    get(format!("/_devtools/api/traces/{}/summary", traces[0].id))
        .await
        .assert_ok();
    get("/_devtools".into()).await.assert_ok();
    for (path, _, _) in BUILT {
        get(path.into()).await.assert_ok();
        app.request(Method::HEAD, path)
            .with_ip(PROXY)
            .with_cookies_from(&signed_in)
            .await
            .assert_ok();
    }
    app.delete("/_devtools/api/traces")
        .with_ip(PROXY)
        .with_cookies_from(&signed_in)
        .await
        .assert_no_content();
    assert_eq!(names(&get("/_devtools/api/traces".into()).await), Vec::<String>::new());
}

/// Beside an admitting gate, this machine and the key still let in, whatever the gate says.
#[tokio::test]
async fn beside_an_admitting_gate_the_rules_still_let_in() {
    let root = root("beside");
    for gate in [
        DevtoolsServiceProvider::new().with_admitting_gate(No),
        DevtoolsServiceProvider::new().with_admitting_gate(Broken),
    ] {
        let app = create(&root, &[("DEVTOOLS_KEY", KEY)], gate);
        app.get("/_devtools/api/traces").await.assert_ok();
        app.get("/_devtools/api/traces")
            .with_ip(STRANGER)
            .await
            .assert_not_found();
        let login = app
            .post("/_devtools/login")
            .with_ip(STRANGER)
            .form([("key", KEY)])
            .await;
        app.get("/_devtools/api/traces")
            .with_ip(STRANGER)
            .with_cookies_from(&login)
            .await
            .assert_ok();
    }
}

// The key.

#[tokio::test]
async fn without_a_key_there_is_no_login() {
    let root = root("no-login");
    let app = local(&root);

    for ip in [[127, 0, 0, 1], STRANGER] {
        app.get("/_devtools/login").with_ip(ip).await.assert_not_found();
        let answers = [
            app.post("/_devtools/login").with_ip(ip).form([("key", KEY)]).await,
            app.post("/_devtools/login").with_ip(ip).form([("key", "")]).await,
            app.post("/_devtools/login")
                .with_ip(ip)
                .header("accept", "application/json")
                .form([("key", "")])
                .await,
            app.post("/_devtools/login")
                .with_ip(ip)
                .header("sec-fetch-site", "cross-site")
                .form([("key", KEY)])
                .await,
        ];
        for answer in answers {
            answer.assert_not_found();
            answer.assert_cookie_missing("devtools_key");
        }
    }
}

/// A response's status, headers and body, with what differs from one response to the next by
/// nature left out: the values of `date` and `x-request-id`, and the values of the cookies set, which
/// are encrypted anew each time. The cookies' names and attributes stay.
fn seen(status: u16, headers: &axum::http::HeaderMap, body: &[u8]) -> (u16, Vec<(String, String)>, String) {
    let mut headers: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| {
            let value = match name.as_str() {
                "date" | "x-request-id" => String::new(),
                "set-cookie" => {
                    let cookie = String::from_utf8_lossy(value.as_bytes());
                    let (pair, attributes) = cookie.split_once(';').unwrap_or((&cookie, ""));
                    let name = pair.split_once('=').map_or(pair, |(name, _)| name);
                    format!("{name}=;{attributes}")
                }
                _ => String::from_utf8_lossy(value.as_bytes()).into_owned(),
            };
            (name.as_str().to_owned(), value)
        })
        .collect();
    headers.sort();
    (status, headers, String::from_utf8_lossy(body).into_owned())
}

fn seen_in(response: &TestResponse) -> (u16, Vec<(String, String)>, String) {
    seen(
        response.status().as_u16(),
        response.headers(),
        response.text().as_bytes(),
    )
}

/// Whoever may not see the developer tools gets for each of their paths what the application gives
/// the same request for a path that doesn't exist: the same status, body and headers, its fallback,
/// session cookie, CSRF check and `Allow` header included. So does a request for the path where the
/// routes really are. Whom an admitting gate turns away, too, from an application whose fallback
/// answers `laravel::abort(404)` without the CSRF check, as the README advises. With another
/// fallback, or none, the answer is still a `404` that holds nothing of the developer tools, but
/// may tell that they are there, by the CSRF check's `419` or cookie an unknown path gets.
#[tokio::test]
async fn a_shut_out_request_gets_what_an_unknown_path_gets() {
    const PATHS: [&str; 16] = [
        "/_devtools",
        "/_devtools/",
        "/_devtools/launcher.js",
        "/_devtools/panel.js",
        "/_devtools/panel.css",
        "/_devtools/api/traces",
        "/_devtools/api/traces/0123456789abcdef0123456789abcdef",
        "/_devtools/api/traces/0123456789abcdef0123456789abcdef/summary",
        "/_devtools/logout",
        "/_devtools/nothing",
        "/_devtools-routes/api/traces",
        "/_devtools-routes/logout",
        "/_devtools-routes/login",
        "/_devtools-routes/launcher.js",
        "/_devtools-routes",
        "/_devtools-routes/panel.js",
    ];
    let root = root("unknown");
    let mut compared = 0;
    // What the application's own answers for an unknown path were like.
    let mut kinds = std::collections::BTreeSet::new();
    for (fallback, admitting) in [Fallback::None, Fallback::Checked, Fallback::Unchecked]
        .into_iter()
        .flat_map(|fallback| [(fallback, false), (fallback, true)])
    {
        let provider = if admitting {
            DevtoolsServiceProvider::new().with_admitting_gate(No)
        } else {
            DevtoolsServiceProvider::new()
        };
        let app = create_with(&root, &[("DEVTOOLS_KEY", KEY)], provider, fallback);
        // The launcher's own entity tag, as someone let in gets it.
        let tag = app
            .get("/_devtools/launcher.js")
            .await
            .header("etag")
            .unwrap_or_default()
            .to_owned();
        assert_eq!(tag.len(), 18, "{tag:?}");
        let send = async |method: &Method, path: &str, site: &str, stranger: bool, condition: Option<&str>| {
            let request = app.request(method.clone(), path).header("sec-fetch-site", site);
            let request = match condition {
                Some(condition) => request.header("if-none-match", condition),
                None => request,
            };
            let request = if stranger {
                request.with_ip(STRANGER)
            } else {
                // On this machine, for another host.
                request.header("host", "evil.example.com")
            };
            seen_in(&request.await)
        };
        for method in [
            Method::GET,
            Method::HEAD,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ] {
            // A conditional request with the launcher's entity tag, or any, is no way in either.
            let conditions: &[Option<&str>] = if [Method::GET, Method::HEAD].contains(&method) {
                &[None, Some("*"), Some(&tag)]
            } else {
                &[None]
            };
            for (site, stranger, condition) in ["same-origin", "cross-site"].into_iter().flat_map(|site| {
                [true, false]
                    .into_iter()
                    .flat_map(move |stranger| conditions.iter().map(move |condition| (site, stranger, *condition)))
            }) {
                let unknown = send(&method, "/nothing", site, stranger, condition).await;
                kinds.insert((
                    unknown.0,
                    unknown.1.iter().any(|(name, _)| name == "set-cookie"),
                    unknown.1.iter().any(|(name, _)| name == "allow"),
                ));
                // The login page is everyone's when there is a key, but only for its methods.
                let login =
                    (![Method::GET, Method::HEAD, Method::POST].contains(&method)).then_some("/_devtools/login");
                for path in PATHS.into_iter().chain(login) {
                    let answer = send(&method, path, site, stranger, condition).await;
                    let what = format!(
                        "{method} {path} {site} stranger={stranger} condition={condition:?} \
                         fallback={fallback:?} admitting={admitting}"
                    );
                    if admitting && fallback != Fallback::Unchecked {
                        assert!(answer == unknown || answer.0 == 404, "{what}: {}", answer.0);
                        assert!(!answer.2.contains("devtools"), "{what}");
                    } else {
                        assert_eq!(answer, unknown, "{what}");
                    }
                    compared += 1;
                }
            }
        }

        // The application's own routes answer as before.
        app.put("/page").with_ip(STRANGER).await.assert_status(405);
    }
    // GET and HEAD three times each: without a condition, with `*` and with the entity tag.
    assert_eq!(compared, 6 * 2 * 2 * ((4 + 2 * 3) * PATHS.len() + 3));
    // Among them a session cookie, the CSRF check's `419` and an `Allow` header.
    assert!(kinds.contains(&(404, true, false)), "{kinds:?}");
    assert!(kinds.iter().any(|kind| kind.0 == 419 && kind.1), "{kinds:?}");
    assert!(kinds.contains(&(404, false, true)), "{kinds:?}");
}

/// Whom the gate turns away is on this machine or has the key: they get nothing the developer tools
/// hold, whether `404`, before any CSRF check too, or the router's `405` and `OPTIONS` answer.
#[test]
fn whom_the_gate_turns_away_gets_nothing() {
    if !alone!(whom_the_gate_turns_away_gets_nothing) {
        return;
    }
    let root = root("gate-no");
    recording(
        &root,
        &create(&root, &[], DevtoolsServiceProvider::new().with_gate(No)),
        async |app| {
            app.get("/page").await.assert_ok();
            for method in [Method::GET, Method::HEAD, Method::DELETE] {
                let answer = app.request(method.clone(), "/_devtools/api/traces").await;
                answer.assert_not_found();
                answer.assert_dont_see("/page");
            }
            app.post("/_devtools/logout").await.assert_not_found();
            for path in [
                "/_devtools",
                "/_devtools/launcher.js",
                "/_devtools/panel.js",
                "/_devtools/panel.css",
            ] {
                app.get(path).await.assert_not_found();
            }
            for condition in ["*", "\"0123456789abcdef\""] {
                app.get("/_devtools/launcher.js")
                    .header("if-none-match", condition)
                    .await
                    .assert_not_found();
            }
            let cross_site = app
                .delete("/_devtools/api/traces")
                .header("sec-fetch-site", "cross-site")
                .await;
            cross_site.assert_not_found();
            assert!(
                !cross_site
                    .headers()
                    .get_all("set-cookie")
                    .iter()
                    .any(|cookie| cookie.as_bytes().starts_with(b"XSRF-TOKEN=")),
                "no CSRF check ran"
            );
            cross_site.assert_dont_see("/page");
            // A method a route doesn't have is the router's to answer, before the gate.
            let other = app.put("/_devtools/api/traces").await;
            other.assert_status(405);
            other.assert_header_present("allow");
            other.assert_dont_see("/page");
            let options = app.request(Method::OPTIONS, "/_devtools/api/traces").await;
            options.assert_ok();
            options.assert_header_present("allow");
            assert_eq!(options.text(), "");
        },
    );
}

/// A request on this machine counts as someone else's when its host is in doubt: two `Host`
/// headers, or a target that names a host of its own.
#[tokio::test]
async fn a_host_in_doubt_is_someone_else_s() {
    let root = root("doubt");
    let app = local(&root);
    app.boot().await.unwrap();
    let router = app.into_router();
    let send = async |target: &str, hosts: &[&str]| {
        let mut request = axum::http::Request::get(target);
        for host in hosts {
            request = request.header(header::HOST, *host);
        }
        let mut request = request.body(axum::body::Body::empty()).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50_000))));
        let response = router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let body = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        seen(parts.status.as_u16(), &parts.headers, &body)
    };
    let unknown = send("/nothing", &["localhost"]).await;
    assert_eq!(unknown.0, 404);

    assert_eq!(send("/_devtools/api/traces", &["localhost"]).await.0, 200);
    for hosts in [
        &["localhost", "evil.example.com"][..],
        &["evil.example.com", "localhost"],
        &["localhost", "localhost"],
    ] {
        assert_eq!(send("/_devtools/api/traces", hosts).await, unknown, "{hosts:?}");
    }
    for (target, host) in [
        ("http://evil.example.com/_devtools/api/traces", "localhost"),
        ("http://localhost/_devtools/api/traces", "evil.example.com"),
        ("http://localhost:8000/_devtools/api/traces", "localhost"),
    ] {
        assert_eq!(send(target, &[host]).await, unknown, "{target} for {host}");
    }
    assert_eq!(
        send("http://localhost/_devtools/api/traces", &["localhost"]).await.0,
        200
    );
}

#[tokio::test]
async fn the_login_page_asks_for_the_key_in_the_browser_s_language() {
    let root = root("login-page");
    let app = create(&root, &[("DEVTOOLS_KEY", KEY)], DevtoolsServiceProvider::new());

    let english = app.get("/_devtools/login").with_ip(STRANGER).await;
    english.assert_ok();
    english.assert_see_html("<html lang=\"en\">");
    english.assert_see_html("<input type=\"hidden\" name=\"_token\"");
    english.assert_see_html("<input id=\"key\" name=\"key\" type=\"password\"");
    english.assert_see("Developer tools");
    english.assert_header("cache-control", "no-store");
    // Light or dark as the system is, without styles a policy of the application could block.
    english.assert_see_html("<meta name=\"color-scheme\" content=\"light dark\">");

    let german = app
        .get("/_devtools/login")
        .with_ip(STRANGER)
        .header("accept-language", "de-DE,de;q=0.9,en;q=0.8")
        .await;
    german.assert_see_html("<html lang=\"de\">");
    german.assert_see("Entwicklerwerkzeuge");
    german.assert_see("Schlüssel");

    // The panel can point to it once the browser is no longer let in.
    app.get("/_devtools")
        .await
        .assert_see_html("<div id=\"root\" data-login=\"true\"></div>");
}

#[tokio::test]
async fn the_key_lets_someone_else_in_until_it_changes() {
    let root = root("key");
    let app = create(&root, &[("DEVTOOLS_KEY", KEY)], DevtoolsServiceProvider::new());

    let login = app
        .post("/_devtools/login")
        .with_ip(STRANGER)
        .form([("key", KEY)])
        .await;
    login.assert_redirect_to("/");
    login.assert_cookie_present("devtools_key");
    // The browser keeps the key only encrypted.
    let sent: Vec<&str> = login
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();
    assert!(
        sent.iter().any(|cookie| cookie.starts_with("devtools_key=")),
        "{sent:?}"
    );
    assert!(sent.iter().all(|cookie| !cookie.contains(KEY)), "{sent:?}");
    let cookie = sent
        .iter()
        .find(|cookie| cookie.starts_with("devtools_key="))
        .copied()
        .unwrap_or_default();
    for attribute in ["HttpOnly", "SameSite=Strict", "Path=/", "Max-Age=43200"] {
        assert!(cookie.contains(attribute), "{cookie}");
    }
    // Decrypted, it holds when it was issued and a signature: nothing that gives the key away.
    let content = login.cookie("devtools_key").unwrap_or_default();
    let (issued, signature) = content.split_once('.').unwrap_or_default();
    assert!(issued.parse::<i64>().is_ok(), "{content}");
    assert_eq!(signature.len(), 64, "{content}");
    assert!(signature.bytes().all(|byte| byte.is_ascii_hexdigit()), "{content}");
    assert!(!content.contains(KEY), "{content}");
    app.get("/_devtools/api/traces")
        .with_ip(STRANGER)
        .with_cookies_from(&login)
        .await
        .assert_ok();

    // A signature made for another key, or under another APP_KEY, doesn't let in.
    for forged in [format!("{issued}.{}", "0".repeat(64)), format!("{issued}.{KEY}")] {
        app.get("/_devtools/api/traces")
            .with_ip(STRANGER)
            .cookie("devtools_key", &forged)
            .await
            .assert_not_found();
    }
    let other_app_key = "base64:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
    let elsewhere = create(
        &root,
        &[("DEVTOOLS_KEY", KEY), ("APP_KEY", other_app_key)],
        DevtoolsServiceProvider::new(),
    );
    elsewhere
        .get("/_devtools/api/traces")
        .with_ip(STRANGER)
        .cookie("devtools_key", &content)
        .await
        .assert_not_found();

    let logout = app
        .post("/_devtools/logout")
        .with_ip(STRANGER)
        .with_cookies_from(&login)
        .await;
    logout.assert_redirect_to("/");
    logout.assert_cookie_expired("devtools_key");

    let changed = format!("{KEY}-changed");
    let app = create(&root, &[("DEVTOOLS_KEY", &changed)], DevtoolsServiceProvider::new());
    app.get("/_devtools/api/traces")
        .with_ip(STRANGER)
        .with_cookies_from(&login)
        .await
        .assert_not_found();
}

#[tokio::test]
async fn the_key_lets_someone_in_for_twelve_hours() {
    let root = root("expiry");
    let app = create(&root, &[("DEVTOOLS_KEY", KEY)], DevtoolsServiceProvider::new());
    let login = app
        .post("/_devtools/login")
        .with_ip(STRANGER)
        .form([("key", KEY)])
        .await;
    login.assert_redirect_to("/");
    // What the browser holds, sent back as it is: a browser may keep a cookie past its `Max-Age`.
    let kept = login.cookie("devtools_key").unwrap_or_default();

    // A cookie issued after now, as for a clock set back, isn't one the application issued.
    app.travel((-1).minutes());
    app.get("/_devtools/api/traces")
        .with_ip(STRANGER)
        .cookie("devtools_key", &kept)
        .await
        .assert_not_found();

    app.travel(720.minutes());
    app.get("/_devtools/api/traces")
        .with_ip(STRANGER)
        .cookie("devtools_key", &kept)
        .await
        .assert_ok();

    // The application checks the expiry itself: a browser that keeps the cookie longer gets nothing.
    app.travel(2.minutes());
    app.get("/_devtools/api/traces")
        .with_ip(STRANGER)
        .cookie("devtools_key", &kept)
        .await
        .assert_not_found();
}

#[tokio::test]
async fn over_https_the_cookie_is_sent_only_over_https() {
    let root = root("secure");
    let app = create(
        &root,
        &[("DEVTOOLS_KEY", KEY), ("APP_URL", "https://localhost")],
        DevtoolsServiceProvider::new(),
    );

    let login = app
        .post("/_devtools/login")
        .with_ip(STRANGER)
        .form([("key", KEY)])
        .await;
    let secure = login
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|cookie| cookie.starts_with("devtools_key=") && cookie.contains("Secure"));
    assert!(secure, "{:?}", login.headers());
}

#[tokio::test]
async fn wrong_keys_are_limited() {
    let root = root("wrong");
    let app = create(&root, &[("DEVTOOLS_KEY", KEY)], DevtoolsServiceProvider::new());

    for _ in 0..5 {
        let wrong = app
            .post("/_devtools/login")
            .with_ip(STRANGER)
            .form([("key", "guess")])
            .await;
        wrong.assert_status(422);
        wrong.assert_see("That isn't the key.");
        wrong.assert_cookie_missing("devtools_key");
    }
    let limited = app
        .post("/_devtools/login")
        .with_ip(STRANGER)
        .form([("key", KEY)])
        .await;
    limited.assert_status(429);
    limited.assert_cookie_missing("devtools_key");

    // Another client has its own count.
    app.post("/_devtools/login")
        .with_ip([198, 51, 100, 1])
        .form([("key", KEY)])
        .await
        .assert_redirect_to("/");
}

/// The count goes by the address the connection comes from: a client a trusted proxy names can
/// be any.
#[tokio::test]
async fn wrong_keys_are_limited_whatever_client_a_proxy_names() {
    let root = root("wrong-proxied");
    let app = super::configure()
        .with_envs([
            ("APP_BASE_PATH", root.to_string_lossy().as_ref()),
            ("APP_ENV", "local"),
            ("APP_URL", "http://localhost:8000"),
            ("APP_KEY", APP_KEY),
            ("DEVTOOLS_KEY", KEY),
        ])
        .with_providers(|providers| {
            providers.add(DevtoolsServiceProvider::new());
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["*"]);
        })
        .create();

    for attempt in 1..=5 {
        app.post("/_devtools/login")
            .with_ip(PROXY)
            .header("x-forwarded-for", format!("198.51.100.{attempt}"))
            .form([("key", "guess")])
            .await
            .assert_status(422);
    }
    app.post("/_devtools/login")
        .with_ip(PROXY)
        .header("x-forwarded-for", "198.51.100.99")
        .form([("key", KEY)])
        .await
        .assert_status(429);
}

#[tokio::test]
async fn a_login_from_another_site_is_refused() {
    let root = root("forgery");
    let app = create(&root, &[("DEVTOOLS_KEY", KEY)], DevtoolsServiceProvider::new());

    let forged = app
        .post("/_devtools/login")
        .with_ip(STRANGER)
        .header("sec-fetch-site", "cross-site")
        .form([("key", KEY)])
        .await;
    forged.assert_status(419);
    forged.assert_cookie_missing("devtools_key");
}

#[tokio::test]
async fn an_empty_key_is_invalid_input() {
    let root = root("empty");
    let app = create(&root, &[("DEVTOOLS_KEY", KEY)], DevtoolsServiceProvider::new());

    let empty = app
        .post("/_devtools/login")
        .with_ip(STRANGER)
        .header("accept", "application/json")
        .form([("key", "")])
        .await;
    empty.assert_status(422);
    empty.assert_cookie_missing("devtools_key");
}

#[tokio::test]
async fn a_key_too_short_or_too_long_stops_the_application() {
    let root = root("key-length");
    for (key, starts) in [
        ("k".repeat(31), false),
        ("k".repeat(32), true),
        ("k".repeat(72), true),
        ("k".repeat(73), false),
    ] {
        let app = create(&root, &[("DEVTOOLS_KEY", &key)], DevtoolsServiceProvider::new());
        match app.boot().await {
            Ok(()) => assert!(starts, "{} bytes", key.len()),
            Err(error) => {
                assert!(!starts, "{} bytes: {error:#}", key.len());
                let message = format!("{error:#}");
                assert!(
                    message.contains("DEVTOOLS_KEY must be between 32 and 72 bytes"),
                    "{message}"
                );
                assert!(!message.contains(&key), "{message}");
            }
        }
    }
}

// The API.

#[tokio::test]
async fn the_api_lists_the_newest_traces_first() {
    let root = root("list");
    let app = local(&root);
    seed(&root);

    let all = app.get("/_devtools/api/traces").await;
    all.assert_ok();
    assert_eq!(names(&all), ["GET /", "SendInvoice", "GET /orders"]);
    assert_eq!(all.json()[0]["kind"], "request");

    assert_eq!(names(&app.get("/_devtools/api/traces?kind=job").await), ["SendInvoice"]);
    assert_eq!(
        names(&app.get("/_devtools/api/traces?limit=2").await),
        ["GET /", "SendInvoice"]
    );
    // A filter that doesn't fit is dropped.
    for query in ["kind=bogus", "limit=0", "limit=1001", "limit=two"] {
        assert_eq!(
            names(&app.get(format!("/_devtools/api/traces?{query}")).await).len(),
            3,
            "{query}"
        );
    }
}

#[tokio::test]
async fn the_api_shows_one_trace() {
    let root = root("show");
    let app = local(&root);
    let traces = seed(&root);

    let job = app.get(format!("/_devtools/api/traces/{}", traces[1].id)).await;
    job.assert_ok();
    let shown: Trace = serde_json::from_value(job.json()).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(shown, traces[1]);
    assert_eq!(shown.kind, TraceKind::Job);

    for missing in [
        "0000019ad5c3e1f20000000000000001",
        "not-an-id",
        "0000019AD5C3E1F2000000000000000Z",
    ] {
        app.get(format!("/_devtools/api/traces/{missing}"))
            .await
            .assert_not_found();
    }
}

#[tokio::test]
async fn the_api_sums_one_trace_up() {
    let root = root("summary");
    let app = local(&root);
    let traces = seed(&root);

    let job = app.get(format!("/_devtools/api/traces/{}/summary", traces[1].id)).await;
    job.assert_ok();
    assert_eq!(job.json(), serde_json::to_value(traces[1].summary()).unwrap());
    assert_eq!(job.json()["name"], "SendInvoice");
    assert_eq!(job.json()["warnings"], 0);
    assert_eq!(job.json()["repeated"], 0);
    assert!(job.json().get("spans").is_none());

    for missing in ["0000019ad5c3e1f20000000000000001", "not-an-id"] {
        app.get(format!("/_devtools/api/traces/{missing}/summary"))
            .await
            .assert_not_found();
    }
    app.get(format!("/_devtools/api/traces/{}/summary/more", traces[1].id))
        .await
        .assert_not_found();
    app.get(format!("/_devtools/api/traces/{}/summary", traces[1].id))
        .with_ip(STRANGER)
        .await
        .assert_not_found();
}

#[tokio::test]
async fn the_api_forgets_every_trace() {
    let root = root("clear");
    let app = local(&root);
    seed(&root);

    app.delete("/_devtools/api/traces")
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_status(419);
    assert_eq!(names(&app.get("/_devtools/api/traces").await).len(), 3);

    app.delete("/_devtools/api/traces").await.assert_no_content();
    assert_eq!(names(&app.get("/_devtools/api/traces").await), Vec::<String>::new());
}

#[tokio::test]
async fn the_api_is_closed_to_strangers() {
    let root = root("closed");
    let app = local(&root);
    let traces = seed(&root);

    app.get("/_devtools/api/traces")
        .with_ip(STRANGER)
        .await
        .assert_not_found();
    app.get(format!("/_devtools/api/traces/{}", traces[0].id))
        .with_ip(STRANGER)
        .await
        .assert_not_found();
    app.delete("/_devtools/api/traces")
        .with_ip(STRANGER)
        .await
        .assert_not_found();
    assert_eq!(names(&app.get("/_devtools/api/traces").await).len(), 3);
}

// The built files and the panel.

/// The files `frontend/` builds, as `dist/` holds them, with their content type.
const BUILT: [(&str, &str, &str); 3] = [
    (
        "/_devtools/launcher.js",
        "launcher.js",
        "text/javascript; charset=utf-8",
    ),
    ("/_devtools/panel.js", "panel.js", "text/javascript; charset=utf-8"),
    ("/_devtools/panel.css", "panel.css", "text/css; charset=utf-8"),
];

fn built(file: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join(file)).unwrap()
}

#[tokio::test]
async fn the_built_files_are_served() {
    let root = root("built");
    let app = local(&root);
    let mut tags = Vec::new();
    for (path, file, content_type) in BUILT {
        let built = built(file);
        let served = app.get(path).await;
        served.assert_ok();
        served.assert_header("content-type", content_type);
        served.assert_header("cache-control", "private, no-cache");
        served.assert_header("x-content-type-options", "nosniff");
        served.assert_header_missing("x-devtools-trace");
        assert_eq!(served.text(), built, "{path}");
        let tag = served.header("etag").unwrap_or_default().to_owned();
        assert!(
            tag.starts_with('"') && tag.ends_with('"') && tag.len() == 18,
            "{path} {tag:?}"
        );

        // A browser that holds this build keeps it; one with another asks anew.
        let held = app.get(path).header("if-none-match", tag.as_str()).await;
        held.assert_status(304);
        assert_eq!(held.text(), "");
        held.assert_header("etag", tag.as_str());
        let other = app.get(path).header("if-none-match", "\"0000000000000000\"").await;
        other.assert_ok();
        assert_eq!(other.text(), built, "{path}");
        // A query, such as the page's version, is the same file.
        let versioned = app.get(format!("{path}?v={}", tag.trim_matches('"'))).await;
        assert_eq!(versioned.text(), built, "{path}");

        let headers_only = app.request(Method::HEAD, path).await;
        headers_only.assert_ok();
        headers_only.assert_header("etag", tag.as_str());
        assert_eq!(headers_only.text(), "");

        // Nothing lies under a file.
        app.get(format!("{path}/more")).await.assert_not_found();
        tags.push(tag);
    }
    // Each file has a version of its own.
    let distinct: std::collections::BTreeSet<&String> = tags.iter().collect();
    assert_eq!(distinct.len(), BUILT.len(), "{tags:?}");
}

#[tokio::test]
async fn the_panel_is_a_page_of_its_own() {
    let root = root("panel");
    let app = local(&root);
    let version = async |path: &str| {
        app.get(path)
            .await
            .header("etag")
            .unwrap_or_default()
            .trim_matches('"')
            .to_owned()
    };
    let (script, styles) = (
        version("/_devtools/panel.js").await,
        version("/_devtools/panel.css").await,
    );

    let page = app.get("/_devtools").await;
    page.assert_ok();
    page.assert_header("content-type", "text/html; charset=utf-8");
    page.assert_header(
        "content-security-policy",
        "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; \
         font-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'; \
         require-trusted-types-for 'script'",
    );
    page.assert_header("x-frame-options", "SAMEORIGIN");
    page.assert_header("x-content-type-options", "nosniff");
    page.assert_header("referrer-policy", "no-referrer");
    page.assert_header("cache-control", "private, no-cache");
    page.assert_see_html(&format!(
        "<link rel=\"stylesheet\" href=\"/_devtools/panel.css?v={styles}\">"
    ));
    page.assert_see_html(&format!(
        "<script type=\"module\" src=\"/_devtools/panel.js?v={script}\"></script>"
    ));
    // Without a key there is no login page to point to.
    page.assert_see_html("<div id=\"root\" data-login=\"false\"></div>");
    // No inline script or style that its policy would have to allow.
    page.assert_dont_see("<style");
    page.assert_dont_see("style=");
    assert_eq!(page.text().matches("<script").count(), 1);

    // It is one page, not a directory.
    app.get("/_devtools/").await.assert_not_found();
    app.get("/_devtools/index.html").await.assert_not_found();
    app.post("/_devtools").await.assert_status(405);
}

/// The developer tools' own requests stay out of the history, so that the panel, asking every few
/// seconds, doesn't push the application's work out of it; whether let in or turned away.
#[test]
fn the_developer_tools_own_requests_are_not_recorded() {
    if !alone!(the_developer_tools_own_requests_are_not_recorded) {
        return;
    }
    let root = root("own");
    recording(&root, &local(&root), async |app| {
        // While recording, the panel's page is still no page of the application's.
        let panel = app.get("/_devtools").await;
        panel.assert_ok();
        panel.assert_header_missing("x-devtools-trace");
        panel.assert_header_missing("server-timing");
        panel.assert_dont_see("launcher.js");
        for path in [
            "/_devtools",
            "/_devtools/launcher.js",
            "/_devtools/panel.js",
            "/_devtools/panel.css",
            "/_devtools/api/traces",
            "/_devtools/nothing",
            "/_devtools-routes/api/traces",
        ] {
            app.get(path).await;
            app.get(path).with_ip(STRANGER).await;
        }
        app.get("/page").await.assert_ok();
        // Only the developer tools' paths: the application's, however alike, are recorded.
        for path in ["/_devtoolsx", "/_devtools-routesx", "/page/_devtools"] {
            app.get(path).await;
        }
    });

    let kept: Vec<(TraceKind, String)> = FileStore::new(root.join("storage/devtools"))
        .list()
        .unwrap()
        .into_iter()
        .map(|summary| (summary.kind, summary.name))
        .collect();
    // The application's requests, and the job `recording` ends with.
    assert_eq!(
        kept,
        [
            (TraceKind::Job, "laravel_rust_devtools::tests::http::Flush".to_owned()),
            (TraceKind::Request, "GET /page/_devtools".to_owned()),
            (TraceKind::Request, "GET /_devtools-routesx".to_owned()),
            (TraceKind::Request, "GET /_devtoolsx".to_owned()),
            (TraceKind::Request, "GET /page".to_owned()),
        ],
    );
}

// Where the developer tools are off.

#[tokio::test]
async fn where_they_are_off_there_is_nothing() {
    let root = root("off");
    for envs in [
        [("APP_ENV", "local"), ("DEVTOOLS_ENABLED", "false")],
        [("APP_ENV", "production"), ("DEVTOOLS_KEY", KEY)],
        [("APP_ENV", "testing"), ("DEVTOOLS_KEY", KEY)],
    ] {
        let app = create(&root, &envs, DevtoolsServiceProvider::new());
        app.get("/_devtools/api/traces").await.assert_not_found();
        app.get("/_devtools/login").await.assert_not_found();
        for path in [
            "/_devtools",
            "/_devtools/launcher.js",
            "/_devtools/panel.js",
            "/_devtools/panel.css",
        ] {
            app.get(path).await.assert_not_found();
        }
        app.get("/page").await.assert_header_missing("x-devtools-trace");
    }
}

/// The pill reads one summary, the history lists them all: both count the whole work, also what a
/// trace too large for its file leaves out.
#[tokio::test]
async fn a_trace_too_large_for_its_file_sums_up_as_the_history_lists_it() {
    let root = root("summary-large");
    let app = local(&root);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    let spans: Vec<serde_json::Value> = (0..400)
        .map(|n| {
            serde_json::json!({
                "parent": null, "kind": "query", "name": "SELECT", "target": "laravel::db", "start_us": n,
                "duration_us": 1, "open": false, "failed": false,
                "fields": { "db.query.text": format!("select {}", n % 50) },
            })
        })
        .collect();
    let large: Trace = serde_json::from_value(serde_json::json!({
        "id": format!("{now:012x}{:020x}", 1), "kind": "request", "name": "GET /orders",
        "started_at_ms": now, "duration_us": 1000, "status": 200, "failed": false, "fields": {},
        "spans": spans, "logs": [], "dropped": { "spans": 0, "logs": 0 },
    }))
    .unwrap();
    let store = FileStore::new(root.join("storage/devtools")).with_max_trace_bytes(16 * 1024);
    store.put(large.clone());
    drop(store);

    let listed = app.get("/_devtools/api/traces").await.json()[0].clone();
    assert_eq!(listed["queries"], 400);
    let summary = app.get(format!("/_devtools/api/traces/{}/summary", large.id)).await;
    assert_eq!(summary.json(), listed);
}

/// Whom the key lets in can't be logged out from another site, nor with a token that isn't theirs.
#[tokio::test]
async fn logging_out_needs_the_page_s_own_word() {
    let root = root("logout-forgery");
    let app = create(&root, &[("DEVTOOLS_KEY", KEY)], DevtoolsServiceProvider::new());
    let login = app
        .post("/_devtools/login")
        .with_ip(STRANGER)
        .form([("key", KEY)])
        .await;
    let logout = || {
        app.post("/_devtools/logout")
            .with_ip(STRANGER)
            .with_cookies_from(&login)
            .header("sec-fetch-site", "cross-site")
    };

    for forged in [logout(), logout().header("x-xsrf-token", "forged")] {
        let refused = forged.await;
        refused.assert_status(419);
        refused.assert_cookie_missing("devtools_key");
    }
}

/// Over plain HTTP, and from older browsers, no `Sec-Fetch-Site` says a request is the page's own:
/// clearing then needs the token the panel sends, the `XSRF-TOKEN` cookie the application's pages
/// set, URL-decoded.
#[tokio::test]
async fn clearing_without_the_browser_s_word_needs_the_xsrf_token() {
    let root = root("clear-token");
    let app = local(&root);
    seed(&root);
    let page = app.get("/page").await;
    let cookie = page
        .headers()
        .get_all("set-cookie")
        .iter()
        .find_map(|value| value.to_str().ok()?.strip_prefix("XSRF-TOKEN="))
        .and_then(|value| value.split(';').next())
        .unwrap();
    let token = cookie.replace("%3D", "=").replace("%2B", "+").replace("%2F", "/");
    let clear = || {
        app.delete("/_devtools/api/traces")
            .with_cookies_from(&page)
            .header("sec-fetch-site", "same-site")
    };

    clear().await.assert_status(419);
    clear().header("x-xsrf-token", "forged").await.assert_status(419);
    assert_eq!(names(&app.get("/_devtools/api/traces").await).len(), 3);

    clear().header("x-xsrf-token", &token).await.assert_no_content();
    assert_eq!(names(&app.get("/_devtools/api/traces").await), Vec::<String>::new());
}

// What the gate costs, and which gate decides.

/// Counts how often it is asked, and says no.
struct Counting(Arc<AtomicUsize>);

impl DevtoolsGate for Counting {
    fn allows(&self, _request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::future::ready(Ok(false))
    }
}

/// Whom an admitting gate turns away can't tell a route of the developer tools from a path that
/// doesn't exist by what the gate costs: it is asked as often for either, and for any other path.
#[tokio::test]
async fn a_turned_away_request_asks_the_gate_as_often_for_a_route_as_for_none() {
    let root = root("asked");
    let asked = Arc::new(AtomicUsize::new(0));
    let app = create_with(
        &root,
        &[("DEVTOOLS_LOCAL", "false")],
        DevtoolsServiceProvider::new().with_admitting_gate(Counting(Arc::clone(&asked))),
        Fallback::Unchecked,
    );
    let mut counts = Vec::new();
    for path in ["/_devtools/api/traces", "/_devtools/nothing", "/nothing"] {
        asked.store(0, Ordering::SeqCst);
        app.get(path).with_ip(STRANGER).await.assert_not_found();
        counts.push((path, asked.load(Ordering::SeqCst)));
    }
    assert!(counts.iter().all(|(_, n)| *n == counts[0].1), "{counts:?}");
}

/// Panics instead of answering.
struct Panics;

impl DevtoolsGate for Panics {
    fn allows(&self, _request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::poll_fn(|_| panic!("the gate panics"))
    }
}

/// A gate that panics gives a route of the developer tools away no more than a path under
/// `/_devtools` that doesn't exist. With `APP_DEBUG=true`, the error page names the route, as the
/// README says.
#[tokio::test]
async fn a_panicking_admitting_gate_answers_a_route_as_no_route() {
    let root = root("panics");
    for debug in ["false", "true"] {
        let app = create_with(
            &root,
            &[("DEVTOOLS_LOCAL", "false"), ("APP_DEBUG", debug)],
            DevtoolsServiceProvider::new().with_admitting_gate(Panics),
            Fallback::Unchecked,
        );
        let route = seen_in(&app.get("/_devtools/api/traces").with_ip(STRANGER).await);
        let none = seen_in(&app.get("/_devtools/nothing").with_ip(STRANGER).await);
        assert_eq!(route.0, 500, "APP_DEBUG={debug}");
        if debug == "false" {
            assert_eq!(route, none);
        } else {
            assert_eq!(route.0, none.0);
            assert!(route.2.contains("_devtools-routes/api/traces"));
        }
    }
}

/// The gate set last is the provider's, whichever kind each is.
#[tokio::test]
async fn the_gate_set_last_decides() {
    let root = root("last");
    for (provider, admitted, kind) in [
        (
            DevtoolsServiceProvider::new()
                .with_admitting_gate(Developer)
                .with_gate(No),
            false,
            "[narrowing]",
        ),
        (
            DevtoolsServiceProvider::new()
                .with_gate(No)
                .with_admitting_gate(Developer),
            true,
            "[admitting]",
        ),
        (
            DevtoolsServiceProvider::new()
                .with_admitting_gate(No)
                .with_admitting_gate(Developer),
            true,
            "[admitting]",
        ),
        (
            DevtoolsServiceProvider::new()
                .with_admitting_gate(Developer)
                .with_admitting_gate(No),
            false,
            "[admitting]",
        ),
    ] {
        let what = format!("{provider:?}");
        let app = create(&root, &[("DEVTOOLS_LOCAL", "false")], provider);
        let signed_in = app.get("/sign-in").with_ip(PROXY).await;
        let status = app
            .get("/_devtools/api/traces")
            .with_ip(PROXY)
            .with_cookies_from(&signed_in)
            .await
            .status();
        assert_eq!(status.as_u16(), if admitted { 200 } else { 404 }, "{what}");
        assert!(what.contains(kind), "{what}");
    }
}

/// Whom an admitting gate lets in can't be made to clear the history from another site.
#[tokio::test]
async fn an_admitted_browser_clears_only_from_the_same_origin() {
    let root = root("cross");
    let app = create(
        &root,
        &[("DEVTOOLS_LOCAL", "false")],
        DevtoolsServiceProvider::new().with_admitting_gate(Developer),
    );
    seed(&root);
    let signed_in = app.get("/sign-in").with_ip(PROXY).await;
    app.delete("/_devtools/api/traces")
        .with_ip(PROXY)
        .header("sec-fetch-site", "cross-site")
        .with_cookies_from(&signed_in)
        .await
        .assert_status(419);
    let left = app
        .get("/_devtools/api/traces")
        .with_ip(PROXY)
        .with_cookies_from(&signed_in)
        .await;
    assert_eq!(names(&left).len(), 3);
}

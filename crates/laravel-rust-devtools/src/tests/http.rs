//! The developer tools' HTTP side where a test needs the history itself: the toolbar on the pages
//! of an application that records, and the API under `/_devtools/api` over a history written
//! straight into the store. Who gets in, the login page and the built files are tested through the
//! public API alone, in `tests/devtools/access.rs`.
//!
//! A response names its trace only when the collector records, and the collector joins the
//! subscriber `init_logging` installs, once a process. The tests that look at the toolbar therefore
//! run again in a process of their own.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::{HeaderValue, Method, header};
use laravel::http::{Download, Streamed};
use laravel::queue::{Queueable, job};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use crate::DevtoolsServiceProvider;
use crate::app::{BUILT, Developer, KEY, No, PROXY, STRANGER, create, create_with, local};
use crate::file_store::FileStore;
use crate::harness::{Root, alone};
use crate::store::Store;
use crate::trace::{Trace, TraceKind};

fn root(test: &str) -> Root {
    Root::named(&format!("http-{test}"))
}

/// The pages whose answers the toolbar leaves alone or reads its nonce from.
fn pages(route: &mut Router) {
    route.get("/json", async || Json(serde_json::json!({ "orders": [] })));
    route.get("/tagged", async || {
        let mut page = laravel::http::Response::new(laravel::view::Html::raw("<html><body>orders</body></html>"));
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

/// The names of the traces a response of `/_devtools/api/traces` lists.
fn names(response: &TestResponse) -> Vec<String> {
    response
        .json()
        .as_array()
        .into_iter()
        .flatten()
        .map(|summary| summary["name"].as_str().unwrap_or_default().to_owned())
        .collect()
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
    let app = create_with(&root, &[], DevtoolsServiceProvider::new(), pages);
    recording(&root, &app, async |app| {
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

/// Switched off, no page gets the toolbar and nothing is recorded; what was recorded before stays.
#[test]
fn switched_off_no_page_gets_the_toolbar_and_nothing_is_recorded() {
    if !alone!(switched_off_no_page_gets_the_toolbar_and_nothing_is_recorded) {
        return;
    }
    let root = root("switched-off");
    recording(&root, &local(&root), async |app| {
        let history = FileStore::new(root.join("storage/devtools"));
        let recorded = || history.list().unwrap_or_default().len();
        app.get("/page").await.assert_header_present("x-devtools-trace");
        // A trace is written once its span closes, which may be after the response.
        let started = std::time::Instant::now();
        while recorded() == 0 && started.elapsed() < std::time::Duration::from_secs(2) {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        let before = recorded();
        assert_eq!(before, 1);

        app.scope(crate::deactivate).await.unwrap();
        let page = app.get("/page").await;
        page.assert_header_missing("x-devtools-trace");
        assert_eq!(page.text(), "<html><body><h1>Orders</h1></body></html>");
        app.scope(async || Flush.dispatch_sync().await).await.unwrap();
        app.scope(crate::activate).await.unwrap();

        assert_eq!(recorded(), before);
        // The first page reads the switch, the next one is recorded again.
        app.get("/page").await.assert_header_missing("x-devtools-trace");
        app.get("/page").await.assert_see_html("/_devtools/launcher.js?v=");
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

// The API.

#[tokio::test]
async fn the_api_lists_the_newest_traces_first() {
    let root = root("list");
    let app = local(&root);
    seed(&root);

    let all = app.get("/_devtools/api/traces").await;
    all.assert_ok();
    all.assert_header("cache-control", "no-store");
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
    job.assert_header("cache-control", "no-store");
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

/// A trace file that isn't one, as one changed by hand, is no trace: the API answers as for one
/// it doesn't keep, and the panel says it can't load it.
#[tokio::test]
async fn a_trace_file_that_isn_t_a_trace_is_not_found() {
    let root = root("not-a-trace");
    let app = local(&root);
    let traces = seed(&root);
    let history = root.join("storage/devtools");
    std::fs::write(history.join(format!("{}.json", traces[0].id)), "{").unwrap();
    let foreign = serde_json::json!({ "id": traces[1].id.to_string(), "kind": "<script>", "start_us": "abc" });
    std::fs::write(history.join(format!("{}.json", traces[1].id)), foreign.to_string()).unwrap();
    std::fs::write(history.join(format!("{}.summary.json", traces[1].id)), "[]").unwrap();

    for trace in &traces[..2] {
        app.get(format!("/_devtools/api/traces/{}", trace.id))
            .await
            .assert_not_found();
    }
    app.get(format!("/_devtools/api/traces/{}/summary", traces[1].id))
        .await
        .assert_no_content();
    app.get(format!("/_devtools/api/traces/{}", traces[2].id))
        .await
        .assert_ok();
}

#[tokio::test]
async fn the_api_sums_one_trace_up() {
    let root = root("summary");
    let app = local(&root);
    let traces = seed(&root);

    let job = app.get(format!("/_devtools/api/traces/{}/summary", traces[1].id)).await;
    job.assert_ok();
    job.assert_header("cache-control", "no-store");
    assert_eq!(job.json(), serde_json::to_value(traces[1].summary()).unwrap());
    assert_eq!(job.json()["name"], "SendInvoice");
    assert_eq!(job.json()["warnings"], 0);
    assert_eq!(job.json()["repeated"], 0);
    assert!(job.json().get("spans").is_none());

    // The pill asks before the trace is written.
    let unwritten = app
        .get("/_devtools/api/traces/0000019ad5c3e1f20000000000000001/summary")
        .await;
    unwritten.assert_no_content();
    unwritten.assert_header("cache-control", "no-store");
    app.get("/_devtools/api/traces/not-an-id/summary")
        .await
        .assert_not_found();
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
        .assert_status(403);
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

    clear().await.assert_status(403);
    clear().header("x-xsrf-token", "forged").await.assert_status(403);
    assert_eq!(names(&app.get("/_devtools/api/traces").await).len(), 3);

    clear().header("x-xsrf-token", &token).await.assert_no_content();
    assert_eq!(names(&app.get("/_devtools/api/traces").await), Vec::<String>::new());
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
        .assert_status(403);
    let left = app
        .get("/_devtools/api/traces")
        .with_ip(PROXY)
        .with_cookies_from(&signed_in)
        .await;
    assert_eq!(names(&left).len(), 3);
}

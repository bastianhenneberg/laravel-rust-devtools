//! The collector against the framework's real spans: what a request, its queries, cache calls, log
//! lines and the application's own spans become.
//!
//! Each test records with its own subscriber on its own thread (`recording::on_this_thread`), so
//! tests can run side by side. That subscriber doesn't see other threads, such as SQLite's worker:
//! `global_subscriber.rs` covers what happens there.

use std::sync::Arc;

use laravel::testing::prelude::*;
use laravel::{cache, db};
use tracing::Instrument;
use tracing::subscriber::DefaultGuard;
use tracing_subscriber::layer::SubscriberExt;

use crate::collector::{Collector, Limits};

use crate::trace::{Boundary, Level, SpanKind, SpanState, Trace, TraceKind};

use crate::store::{MemoryStore, Store};

fn create() -> Application {
    crate::harness::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/plain", async || "plain");
                route.get("/reset-password/{token}", async || "reset");
                route.get("/query", async || -> laravel::Result<&'static str> {
                    db::query!("SELECT 1").statement().await?;
                    Ok("query")
                });
                route.get("/queries", async || -> laravel::Result<&'static str> {
                    for _ in 0..5 {
                        db::query!("SELECT 1").statement().await?;
                        tracing::info!("queried");
                    }
                    Ok("queries")
                });
                route.get("/transaction", async || -> laravel::Result<&'static str> {
                    db::transaction(async |tx| {
                        db::query!(tx, "SELECT 1").statement().await?;
                        Ok::<_, laravel::Error>(())
                    })
                    .await?;
                    Ok("transaction")
                });
                route.get("/cache", async || -> laravel::Result<String> {
                    cache::put("greeting", "hello", 10.minutes()).await?;
                    let greeting: Option<String> = cache::get("greeting").await?;
                    Ok(greeting.unwrap_or_default())
                });
                route.get("/log", async || {
                    tracing::info!(user = "ada", password = "hunter2", "signed in");
                    tracing::warn!(url = "postgres://app:hunter3@db/app", "sent Bearer hunter4hunter4");
                    "log"
                });
                route.get("/own-span", async || -> laravel::Result<&'static str> {
                    async { db::query!("SELECT 1").statement().await }
                        .instrument(tracing::info_span!("import", rows = 3))
                        .await?;
                    Ok("own span")
                });
                route.get("/held-span", async || {
                    let span = tracing::info_span!("import");
                    span.in_scope(|| tracing::info!("imported"));
                    // A library may keep a span's handle after the work in it is done, as a
                    // database driver's worker may: this one is never dropped.
                    std::mem::forget(span);
                    "held"
                });
                route.get("/trace-level", async || -> laravel::Result<&'static str> {
                    async { db::query!("SELECT 1").statement().await }
                        .instrument(tracing::trace_span!("chatty"))
                        .await?;
                    Ok("trace level")
                });
                route.get("/long", async || {
                    tracing::info!(detail = "x".repeat(100), "long");
                    "long"
                });
                route.get("/hidden-log", async || {
                    async {
                        async { tracing::info!("inside") }
                            .instrument(tracing::trace_span!("chatty"))
                            .await;
                    }
                    .instrument(tracing::info_span!("outer"))
                    .await;
                    "hidden log"
                });
                route.get("/broken", async || -> laravel::Result<&'static str> {
                    db::query!("SELECT * FROM missing").statement().await?;
                    Ok("unreachable")
                });
            });
        })
        .create()
}

/// Record into a fresh store on this test's thread, which runs the whole test.
fn recording(limits: Limits) -> (Arc<MemoryStore>, DefaultGuard) {
    let store = Arc::new(MemoryStore::new(10));
    let collector = Collector::new(Arc::clone(&store)).with_limits(limits);
    let guard = crate::tests::recording::on_this_thread(tracing_subscriber::registry().with(collector));

    (store, guard)
}

fn the_trace(store: &MemoryStore) -> Trace {
    let list = store.list().unwrap();
    assert_eq!(list.len(), 1, "expected one trace, got {list:#?}");

    store.get(list[0].id).unwrap().unwrap()
}

fn names(trace: &Trace) -> Vec<&str> {
    trace.spans.iter().map(|span| span.name.as_str()).collect()
}

#[laravel::test(app = create)]
async fn a_request_becomes_a_trace(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/plain").await.assert_ok();

    let trace = the_trace(&store);
    assert_eq!(trace.kind, TraceKind::Request);
    assert_eq!(trace.name, "GET /plain");
    assert_eq!(trace.status, Some(200));
    assert!(!trace.failed);
    assert_eq!(trace.fields["route"], "/plain");
    assert_eq!(names(&trace), Vec::<&str>::new());
    assert!(!trace.fields.keys().any(|key| key.starts_with("otel.")));
}

#[laravel::test(app = create)]
async fn a_query_is_recorded_with_its_sanitized_text(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/query").await.assert_ok();

    let trace = the_trace(&store);
    let [query] = trace.spans.as_slice() else {
        panic!("expected one span, got {:?}", names(&trace));
    };
    assert_eq!(query.kind, SpanKind::Query);
    assert_eq!(query.name, "SELECT");
    assert_eq!(query.parent, None);
    assert_eq!(query.fields["db.query.text"], "SELECT ?");
    assert_eq!(query.fields["db.system.name"], "sqlite");
    assert!(query.state.duration().is_some(), "{query:?}");
    assert!(!query.failed);
    assert_eq!(trace.summary().queries, 1);
}

#[laravel::test(app = create)]
async fn a_transaction_is_recorded_and_its_request_still_ends(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/transaction").await.assert_ok();

    let trace = the_trace(&store);
    assert_eq!(names(&trace), ["BEGIN", "SELECT", "COMMIT"]);
    assert!(trace.spans.iter().all(|span| span.kind == SpanKind::Query));
    let boundaries: Vec<_> = trace.spans.iter().map(|span| span.boundary).collect();
    assert_eq!(boundaries, [Some(Boundary::Begin), None, Some(Boundary::Commit)]);
}

#[laravel::test(app = create)]
async fn cache_calls_are_recorded_by_key(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/cache").await.assert_ok().assert_see("hello");

    let trace = the_trace(&store);
    let cache: Vec<_> = trace.spans.iter().filter(|span| span.kind == SpanKind::Cache).collect();
    assert_eq!(cache.len(), 2, "{:?}", names(&trace));
    assert!(cache.iter().all(|span| span.fields["cache.key"] == "greeting"));
    assert!(
        trace.logs.iter().any(|log| log.message == "Cache hit"),
        "{:#?}",
        trace.logs
    );
}

#[laravel::test(app = create)]
async fn log_lines_are_recorded_and_secrets_masked(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/log").await.assert_ok();

    let trace = the_trace(&store);
    let line = trace.logs.iter().find(|log| log.message == "signed in").unwrap();
    assert_eq!(line.level, Level::Info);
    assert_eq!(line.span, None);
    assert_eq!(line.fields["user"], "ada");
    assert_eq!(line.fields["password"], "[masked]");
    assert!(!serde_json::to_string(&trace).unwrap().contains("hunter2"));
    let line = trace.logs.iter().find(|log| log.message.starts_with("sent")).unwrap();
    assert_eq!(line.message, "sent Bearer [masked]");
    assert_eq!(line.fields["url"], "postgres://app:[masked]@db/app");
}

#[laravel::test(app = create)]
async fn the_application_s_own_spans_contain_its_queries(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/own-span").await.assert_ok();

    let trace = the_trace(&store);
    assert_eq!(names(&trace), ["import", "SELECT"]);
    let (import, query) = (&trace.spans[0], &trace.spans[1]);
    assert_eq!(import.kind, SpanKind::Other);
    assert_eq!(import.parent, None);
    assert_eq!(import.fields["rows"], 3);
    assert_eq!(query.parent, Some(0));
}

#[laravel::test(app = create)]
async fn a_span_lasts_until_it_was_last_left_though_still_held(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/held-span").await.assert_ok();

    let trace = the_trace(&store);
    let [import] = trace.spans.as_slice() else {
        panic!("expected one span, got {:?}", names(&trace));
    };
    assert_eq!(import.name, "import");
    assert!(matches!(import.state, SpanState::Left(_)), "{import:?}");
}

#[laravel::test(app = create)]
async fn trace_level_spans_are_left_out_but_not_what_they_contain(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/trace-level").await.assert_ok();

    let trace = the_trace(&store);
    assert_eq!(names(&trace), ["SELECT"]);
    assert_eq!(trace.spans[0].parent, None);
}

#[laravel::test(app = create)]
async fn limits_cap_a_trace_and_count_what_they_left_out(app: Application) {
    let (store, _recording) = recording(Limits::default().with_spans(2).with_logs(3));

    app.get("/queries").await.assert_ok();

    let trace = the_trace(&store);
    assert_eq!(names(&trace), ["SELECT", "SELECT"]);
    assert_eq!(trace.dropped.spans, 3);
    assert_eq!(trace.logs.len(), 3);
    // Five lines of its own and the request's line.
    assert_eq!(trace.dropped.logs, 3);
}

#[laravel::test(app = create)]
async fn a_long_value_is_cut_to_the_limit(app: Application) {
    let (store, _recording) = recording(Limits::default().with_value_len(10));

    app.get("/long").await.assert_ok();

    let trace = the_trace(&store);
    let line = trace.logs.iter().find(|log| log.message == "long").unwrap();
    assert_eq!(line.fields["detail"], format!("{}…", "x".repeat(10)));
}

#[laravel::test(app = create)]
async fn a_line_in_a_left_out_span_belongs_to_the_span_around_it(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/hidden-log").await.assert_ok();

    let trace = the_trace(&store);
    assert_eq!(names(&trace), ["outer"]);
    let line = trace.logs.iter().find(|log| log.message == "inside").unwrap();
    assert_eq!(line.span, Some(0));
    // Closed before the request ended, as nothing else held it.
    assert!(matches!(trace.spans[0].state, SpanState::Closed(_)));
}

#[laravel::test(app = create)]
async fn a_failed_request_and_its_query_are_marked(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/broken").await.assert_server_error();

    let trace = the_trace(&store);
    assert_eq!(trace.status, Some(500));
    assert!(trace.failed);
    assert_eq!(names(&trace), ["SELECT missing"]);
    assert!(trace.spans[0].failed);
}

#[test]
fn a_failed_mailer_s_error_naming_a_recipient_is_masked() {
    let (store, _recording) = recording(Limits::default());

    let request = tracing::info_span!(target: "laravel::request", "request", method = "POST", path = "/invite");
    request.in_scope(|| {
        // As the failover mailer writes when SES refuses an unverified address.
        tracing::warn!(
            target: "laravel::mail",
            failover = "failover",
            mailer = "ses",
            error = %"SES didn't send the email: Email address is not verified: someone@example.com",
            "Mailer failed, trying the next one",
        );
    });
    drop(request);

    let trace = the_trace(&store);
    let json = serde_json::to_string(&trace).unwrap();
    assert!(!json.contains("someone@example.com"), "{json}");
    assert_eq!(trace.logs[0].fields["error"], "[masked]");
    assert_eq!(trace.logs[0].fields["mailer"], "ses");
}

#[test]
fn a_retried_job_s_error_is_masked() {
    let (store, _recording) = recording(Limits::default());

    // As the queue worker writes it (laravel-rust-queue `worker.rs`); a worker of its own would be
    // needed to fail a job for real.
    let job = tracing::info_span!(target: "laravel::queue", "job", job = "SendInvoice");
    job.in_scope(|| {
        tracing::warn!(
            target: "laravel::queue",
            job = "SendInvoice",
            attempt = 1_u32,
            "The job failed and will be retried: {}",
            "SMTP refused top-secret@example.com",
        );
    });
    drop(job);

    let trace = the_trace(&store);
    assert_eq!(trace.logs[0].message, "The job failed and will be retried: [masked]");
    assert_eq!(trace.logs[0].fields["job"], "SendInvoice");
}

#[test]
fn a_request_whose_client_left_takes_the_status_of_its_line() {
    let (store, _recording) = recording(Limits::default());

    // The framework leaves the span's status empty when the client leaves before the response, and
    // writes the line with nginx's 499.
    let request = tracing::info_span!(
        target: "laravel::request",
        "request",
        method = "GET",
        path = "/gone",
        http.response.status_code = tracing::field::Empty,
    );
    request
        .in_scope(|| tracing::info!(target: "laravel::request", status = 499_u16, duration_ms = 1.5, "GET /gone 499"));

    let trace = the_trace(&store);
    assert_eq!(trace.name, "GET /gone");
    assert_eq!(trace.status, Some(499));
}

#[test]
fn a_collector_added_twice_as_clones_records_two_whole_traces() {
    let store = Arc::new(MemoryStore::new(10));
    let collector = Collector::new(Arc::clone(&store));
    let subscriber = tracing_subscriber::registry().with(collector.clone()).with(collector);
    let _recording = crate::tests::recording::on_this_thread(subscriber);

    let request = tracing::info_span!(target: "laravel::request", "request", method = "GET", path = "/twice");
    request.in_scope(|| {
        tracing::info_span!(target: "laravel::db", "query").in_scope(|| {});
        tracing::warn!(target: "laravel::queue", "hello");
    });
    drop(request);

    let traces: Vec<Trace> = store
        .list()
        .unwrap()
        .into_iter()
        .map(|summary| store.get(summary.id).unwrap().unwrap())
        .collect();
    assert_eq!(traces.len(), 2);
    for trace in &traces {
        assert_eq!(trace.name, "GET /twice");
        assert_eq!(names(trace), ["query"], "{trace:#?}");
        assert_eq!(trace.logs.len(), 1, "{trace:#?}");
    }
}

#[laravel::test(app = create)]
async fn work_outside_a_unit_of_work_is_not_recorded(_app: Application) -> laravel::Result<()> {
    let (store, _recording) = recording(Limits::default());

    db::query!("SELECT 1").statement().await?;
    tracing::info!("not in a request");

    assert_eq!(store.list().unwrap(), Vec::new());

    Ok(())
}

/// The framework records a request's path as a `&str`: the developer tools' own requests stay out,
/// and only theirs.
#[test]
fn the_developer_tools_own_requests_stay_out() {
    let (store, _recording) = recording(Limits::default());

    for path in [
        "/_devtools/api/traces",
        "/_devtools",
        "/_devtools-routes/api/traces",
        "/_devtoolsx",
        "/orders",
    ] {
        tracing::info_span!(target: "laravel::request", "request", method = "GET", path = path).in_scope(|| {});
    }

    let mut kept: Vec<String> = store.list().unwrap().into_iter().map(|summary| summary.name).collect();
    kept.sort();
    assert_eq!(kept, ["GET /_devtoolsx", "GET /orders"]);
}

const RESET_TOKEN: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b";

/// A URL in a URL's password, as anyone may send in a path: both passwords are masked, the outer
/// one holding the inner, and the request is answered.
#[laravel::test(app = create)]
async fn a_url_in_the_password_of_a_url_in_a_request_s_path_is_masked_with_it(app: Application) {
    let (store, _recording) = recording(Limits::default());

    app.get("/a://b:c/d://e:a-long-password-of-a-person@f")
        .await
        .assert_not_found();

    let trace = the_trace(&store);
    let json = serde_json::to_string(&trace).unwrap();
    assert!(!json.contains("a-long-password"), "{json}");
    assert!(!json.contains("c/d://"), "{json}");
    assert_eq!(trace.name, "GET /a://b:[masked]@f");
}

#[laravel::test(app = create)]
async fn a_token_in_a_request_s_path_is_masked_wherever_the_trace_names_the_path(app: Application) {
    for (path, status, route) in [
        (
            format!("/reset-password/{RESET_TOKEN}"),
            200,
            Some("/reset-password/{token}"),
        ),
        (format!("/gone/{RESET_TOKEN}"), 404, None),
    ] {
        let (store, _recording) = recording(Limits::default());

        app.get(&path).await.assert_status(status);

        let trace = the_trace(&store);
        let json = serde_json::to_string(&trace).unwrap();
        assert!(!json.contains(&RESET_TOKEN[..16]), "{json}");
        let masked = path.replace(RESET_TOKEN, "[masked]");
        assert_eq!(trace.name, format!("GET {masked}"));
        assert_eq!(trace.fields["path"], masked.as_str());
        assert_eq!(trace.fields["url.path"], masked.as_str());
        assert!(
            trace
                .logs
                .iter()
                .any(|log| log.message.starts_with(&format!("GET {masked} {status}"))),
            "{json}"
        );
        if let Some(route) = route {
            assert_eq!(trace.fields["route"], route);
        }
    }
}

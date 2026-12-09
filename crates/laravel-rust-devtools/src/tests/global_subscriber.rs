//! The collector as an application runs it: one subscriber for the whole process, and requests on
//! a multi-threaded runtime. A test's own subscriber (`set_default`) sees only the test's thread,
//! and a span that ends on another thread, such as SQLite's worker, then never releases its
//! parent.

use std::sync::{Arc, OnceLock};

use laravel::db;
use laravel::testing::prelude::*;
use tokio::sync::Notify;
use tracing_subscriber::layer::SubscriberExt;

use crate::collector::Collector;
use crate::harness::alone;
use crate::store::{MemoryStore, Store};
use crate::trace::{SpanKind, SpanState, Trace};

/// The process's subscriber and the store it records into, set up once in the test's own process.
fn store() -> &'static MemoryStore {
    static STORE: OnceLock<Arc<MemoryStore>> = OnceLock::new();

    STORE.get_or_init(|| {
        let store = Arc::new(MemoryStore::new(1_000));
        let collector = Collector::new(Arc::clone(&store));
        tracing::subscriber::set_global_default(tracing_subscriber::registry().with(collector)).unwrap();
        store
    })
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap()
}

/// Every trace of `name` in the store.
fn traces(name: &str) -> Vec<Trace> {
    let store = store();
    store
        .list()
        .unwrap()
        .into_iter()
        .filter(|summary| summary.name == name)
        .filter_map(|summary| store.get(summary.id).unwrap())
        .collect()
}

fn names(trace: &Trace) -> Vec<&str> {
    trace.spans.iter().map(|span| span.name.as_str()).collect()
}

static RELEASE_BACKGROUND: Notify = Notify::const_new();

fn create() -> Application {
    crate::harness::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/parallel/query", async || -> laravel::Result<&'static str> {
                    db::query!("SELECT 1").statement().await?;
                    tracing::info!("one query");
                    Ok("query")
                });
                route.get("/parallel/transaction", async || -> laravel::Result<&'static str> {
                    db::transaction(async |tx| {
                        db::query!(tx, "SELECT 1").statement().await?;
                        Ok::<_, laravel::Error>(())
                    })
                    .await?;
                    tracing::info!("one transaction");
                    Ok("transaction")
                });
                route.get("/literal", async || -> laravel::Result<&'static str> {
                    db::query!("SELECT 'top-secret-literal'").statement().await?;
                    Ok("literal")
                });
                route.get("/background", async || -> laravel::Result<&'static str> {
                    laravel::task::background(async {
                        RELEASE_BACKGROUND.notified().await;
                        db::query!("SELECT 1").statement().await?;
                        Ok(())
                    })?;
                    Ok("started")
                });
            });
        })
        .create()
}

#[test]
fn parallel_requests_keep_their_own_spans_and_lines() {
    if !alone!(parallel_requests_keep_their_own_spans_and_lines) {
        return;
    }
    store();
    runtime().block_on(async {
        let app = create();
        let requests: Vec<_> = (0..40)
            .map(|n| {
                let app = app.clone();
                let path = if n % 2 == 0 {
                    "/parallel/query"
                } else {
                    "/parallel/transaction"
                };
                tokio::spawn(async move {
                    app.get(path).await.assert_ok();
                })
            })
            .collect();
        for request in requests {
            request.await.unwrap();
        }
    });

    let queries = traces("GET /parallel/query");
    assert_eq!(queries.len(), 20);
    for trace in &queries {
        assert_eq!(names(trace), ["SELECT"]);
        assert_eq!(trace.logs.len(), 2, "{:#?}", trace.logs);
        assert_eq!(trace.logs[0].message, "one query");
        assert_eq!(trace.logs[1].target, "laravel::request");
    }

    let transactions = traces("GET /parallel/transaction");
    assert_eq!(transactions.len(), 20);
    for trace in &transactions {
        assert_eq!(names(trace), ["BEGIN", "SELECT", "COMMIT"]);
        assert!(trace.logs.iter().any(|log| log.message == "one transaction"));
    }
}

#[test]
fn a_query_s_literals_stay_out_of_the_trace() {
    if !alone!(a_query_s_literals_stay_out_of_the_trace) {
        return;
    }
    store();
    runtime().block_on(async {
        create().get("/literal").await.assert_ok();
    });

    let [trace] = traces("GET /literal").try_into().unwrap();
    assert_eq!(trace.spans[0].fields["db.query.text"], "SELECT ?");
    // The query runs on the SQLite driver's worker thread; no line of the driver reaches the trace.
    assert!(
        trace.logs.iter().all(|log| !log.target.starts_with("rusqlite")),
        "{:#?}",
        trace.logs
    );
    assert!(!serde_json::to_string(&trace).unwrap().contains("top-secret-literal"));
}

#[test]
fn background_work_doesn_t_keep_its_request_open() {
    if !alone!(background_work_doesn_t_keep_its_request_open) {
        return;
    }
    store();
    runtime().block_on(async {
        let app = create();
        app.get("/background").await.assert_ok();

        // The background work still waits, and holds the request's span: the request line ended it.
        // Its span is still open: running, or left where it paused, if it got that far.
        let [trace] = traces("GET /background").try_into().unwrap();
        assert_eq!(names(&trace), ["background"]);
        assert!(
            !matches!(trace.spans[0].state, SpanState::Closed(_)),
            "{:?}",
            trace.spans[0]
        );
        assert!(trace.spans.iter().all(|span| span.kind != SpanKind::Query));

        RELEASE_BACKGROUND.notify_one();
    });
}

//! The collector installed as the documented example installs it: as a layer of the application's
//! logger, next to the log channels and their filters.

use std::sync::Arc;

use laravel::db;
use laravel::testing::prelude::*;

use crate::collector::Collector;
use crate::harness::alone;
use crate::store::{MemoryStore, Store};
use crate::trace::SpanKind;

#[test]
fn the_logger_s_layer_records_requests() {
    if !alone!(the_logger_s_layer_records_requests) {
        return;
    }
    let store = Arc::new(MemoryStore::new(10));
    let collector = Collector::new(Arc::clone(&store));
    let app = crate::harness::configure()
        .with_envs([("RUST_LOG", "warn")])
        .with_logging(move |logging, _| {
            logging.layer(collector.clone());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/query", async || -> laravel::Result<&'static str> {
                    db::query!("SELECT 1").statement().await?;
                    tracing::debug!("below the channels' level");
                    Ok("query")
                });
            });
        })
        .create();
    let _logger = app.init_logging().unwrap();

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            app.get("/query").await.assert_ok();
        });

    let [summary] = store.list().unwrap().try_into().unwrap();
    let trace = store.get(summary.id).unwrap().unwrap();
    assert_eq!(trace.name, "GET /query");
    assert!(trace.spans.iter().any(|span| span.kind == SpanKind::Query));
    assert!(trace.logs.iter().any(|log| log.message == "below the channels' level"));
}

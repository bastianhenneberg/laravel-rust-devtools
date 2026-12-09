//! Libraries whose sources aren't where Cargo keeps downloads (`cargo vendor`, Nix, Bazel,
//! `--remap-path-prefix`) look like the application's own code. Their lines that carry values
//! still stay out. `init_logging` installs the process's subscriber, so the test runs in a process of
//! its own.

use std::sync::Arc;

use laravel::testing::prelude::*;

use crate::collector::Collector;
use crate::harness::alone;
use crate::store::{MemoryStore, Store};

fn library_line(file: &'static str, target: &str, text: &str) {
    log::logger().log(
        &log::Record::builder()
            .level(log::Level::Debug)
            .target(target)
            .file(Some(file))
            .line(Some(1))
            .args(format_args!("{text}"))
            .build(),
    );
}

#[test]
fn a_vendored_or_remapped_library_s_sql_stays_out() {
    if !alone!(a_vendored_or_remapped_library_s_sql_stays_out) {
        return;
    }
    let store = Arc::new(MemoryStore::new(10));
    // Naming them doesn't let them in either.
    let collector = Collector::new(Arc::clone(&store)).with_crates(["tokio-postgres", "sqlx", "lettre"]);
    let app = crate::harness::configure()
        .with_logging(move |logging, _| {
            logging.layer(collector.clone());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/vendored", async || -> laravel::Result<&'static str> {
                    // cargo vendor
                    library_line(
                        "/app/vendor/tokio-postgres-0.7.19/src/query.rs",
                        "tokio_postgres::query",
                        "executing statement s0 with parameters: [\"vendored-literal\"]",
                    );
                    library_line("/app/vendor/sqlx-core-0.8.6/src/logger.rs", "sqlx::query", "SELECT 'vendored-literal'");
                    // --remap-path-prefix=$CARGO_HOME/registry/src/<index>=/deps
                    library_line("/deps/sqlx-core-0.8.6/src/logger.rs", "sqlx::query", "SELECT 'remapped-literal'");
                    // Nix (crane/naersk) and Bazel (rules_rust)
                    library_line("/nix/store/abc-vendor-cargo-deps/c19b/sqlx-core-0.8.6/src/logger.rs", "sqlx::query", "SELECT 'nix-literal'");
                    library_line("external/crates__sqlx-core-0.8.6/src/logger.rs", "sqlx::query", "SELECT 'bazel-literal'");
                    // A `tracing` line from a file that is the application's own, as every path
                    // above would be once a build rewrites it.
                    tracing::debug!(target: "sqlx::query", summary = "SELECT 'own-file-literal'", "SELECT 'own-file-literal'");
                    tracing::debug!(target: "lettre::transport::smtp", "Wrote: RCPT TO:<someone-literal@example.com>");
                    Ok("vendored")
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
            app.get("/vendored").await.assert_ok();
        });

    let summary = store.list().unwrap().into_iter().next().unwrap();
    let json = serde_json::to_string(&store.get(summary.id).unwrap().unwrap()).unwrap();
    assert!(!json.contains("-literal"), "{json}");
    assert!(json.contains("\"name\":\"GET /vendored\""), "{json}");
}

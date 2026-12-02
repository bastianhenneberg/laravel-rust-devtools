//! What reaches a trace through the application's logger: lines from the `log` crate, which the
//! logger hands on with the target `log`, and the `log` mailer's lines. `init_logging` installs the
//! process's subscriber, so this file is a process of its own.

mod common;

use std::sync::Arc;

use laravel::mail::{self, Message};
use laravel::testing::prelude::*;
use laravel_rust_devtools::{Collector, MemoryStore, Store, Trace};

/// A file of a crate Cargo downloaded, as a library's `log` line names it.
const LIBRARY_FILE: &str =
    "/home/dev/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/reqwest-0.12.0/src/connect.rs";

/// Write a line as a downloaded library does through `log`.
fn library_line(target: &str, text: &str) {
    log::logger().log(
        &log::Record::builder()
            .level(log::Level::Warn)
            .target(target)
            .file(Some(LIBRARY_FILE))
            .line(Some(1))
            .args(format_args!("{text}"))
            .build(),
    );
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a logger or store that fails fails the test"
)]
fn traces() -> Vec<Trace> {
    let store = Arc::new(MemoryStore::new(10));
    let collector = Collector::new(Arc::clone(&store));
    let app = common::configure()
        .with_logging(move |logging, _| {
            logging.layer(collector.clone());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/log-crate", async || -> laravel::Result<&'static str> {
                    library_line("reqwest::connect", "starting new connection 'db.internal'");
                    library_line("sqlx::query", "SELECT 'top-secret-literal'");
                    log::info!("the application's own line");
                    Ok("log")
                });
                route.get("/mail", async || -> laravel::Result<&'static str> {
                    // `log` is the framework's default mailer.
                    mail::to("someone@example.com")
                        .send(
                            Message::new()
                                .subject("Reset")
                                .text("https://app.test/reset/top-secret-token"),
                        )
                        .await?;
                    Ok("mail")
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
            app.get("/log-crate").await.assert_ok();
            app.get("/mail").await.assert_ok();
        });

    store
        .list()
        .unwrap()
        .into_iter()
        .map(|summary| store.get(summary.id).unwrap().unwrap())
        .collect()
}

#[test]
fn libraries_writing_through_log_stay_out_and_a_mail_s_content_stays_out() {
    let traces = traces();
    let trace = |name: &str| traces.iter().find(|trace| trace.name == name).unwrap();

    let log_crate = trace("GET /log-crate");
    assert!(
        log_crate.logs.iter().all(|log| log.target != "log"),
        "{:#?}",
        log_crate.logs
    );
    let json = serde_json::to_string(log_crate).unwrap();
    assert!(!json.contains("top-secret") && !json.contains("db.internal"), "{json}");
    let own = log_crate
        .logs
        .iter()
        .find(|log| log.message == "the application's own line")
        .unwrap();
    assert_eq!(own.target, "log_bridge");
    assert!(
        own.fields.keys().all(|key| !key.starts_with("log.")),
        "{:?}",
        own.fields
    );

    let mail = trace("GET /mail");
    let json = serde_json::to_string(mail).unwrap();
    for content in ["someone@example.com", "top-secret-token", "Reset"] {
        assert!(!json.contains(content), "{content} in {json}");
    }
    assert!(
        mail.logs
            .iter()
            .any(|log| log.message == "Mail logged" && log.fields.contains_key("id"))
    );
}

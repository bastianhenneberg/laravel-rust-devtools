//! What reaches a trace through the application's logger: lines from the `log` crate, which the
//! logger hands on with the target `log`, and the lines the framework's `log` mailer, SMS sender
//! and broadcaster and its failover mailer write, from real calls so their targets are the
//! framework's. `init_logging` installs the process's subscriber once, so each test runs in a process
//! of its own and records the application there.

use std::sync::{Arc, OnceLock};

use laravel::event::Event;
use laravel::mail::{self, Message};
use laravel::testing::prelude::*;

use crate::collector::Collector;
use crate::harness::alone;
use crate::store::{MemoryStore, Store};
use crate::trace::Trace;

/// A file of a crate Cargo downloaded, as a library's `log` line names it.
const LIBRARY_FILE: &str =
    "/home/dev/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/reqwest-0.12.0/src/connect.rs";

#[derive(Event, serde::Serialize, serde::Deserialize)]
#[event(broadcast(public = "orders"))]
struct OrderShipped {
    address: String,
}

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

fn traces() -> &'static [Trace] {
    static TRACES: OnceLock<Vec<Trace>> = OnceLock::new();
    TRACES.get_or_init(record)
}

fn record() -> Vec<Trace> {
    let store = Arc::new(MemoryStore::new(10));
    let collector = Collector::new(Arc::clone(&store));
    let app = crate::harness::configure()
        .with_envs([("BROADCAST_CONNECTION", "log"), ("QUEUE_CONNECTION", "sync")])
        .with_logging(move |logging, _| {
            logging.layer(collector.clone());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/log-crate", async || -> laravel::Result<&'static str> {
                    library_line("reqwest::connect", "starting new connection 'db.internal'");
                    library_line(
                        "tokio_postgres::query",
                        "executing statement s0 with parameters: [\"top-secret-parameter\"]",
                    );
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
                route.get("/failover", async || -> laravel::Result<&'static str> {
                    // Neither Resend nor SES is set up here, so both fail and each failure is
                    // logged with its error.
                    let sent = mail::mailer("failover")
                        .to("failover@example.com")
                        .send(Message::new().subject("Reset").text("top-secret-token"))
                        .await;
                    let _ = sent.unwrap_err();
                    Ok("failover")
                });
                route.get("/sms", async || -> laravel::Result<&'static str> {
                    // `log` is the framework's default SMS sender.
                    laravel::sms::to("+15555550123")
                        .send("Your code is top-secret-code")
                        .await?;
                    Ok("sms")
                });
                route.get("/ship", async || -> laravel::Result<&'static str> {
                    laravel::broadcast::event(OrderShipped {
                        address: "top-secret-street 7".into(),
                    })
                    .await?;
                    Ok("shipped")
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
            app.get("/failover").await.assert_ok();
            app.get("/sms").await.assert_ok();
            app.get("/ship").await.assert_ok();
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
    if !alone!(libraries_writing_through_log_stay_out_and_a_mail_s_content_stays_out) {
        return;
    }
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
    assert_eq!(own.target, module_path!());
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

/// The trace `name`, which must hold a line with `message`, and none of `contents`.
fn holds_no_content(name: &str, message: &str, contents: &[&str]) -> &'static Trace {
    let trace = traces().iter().find(|trace| trace.name == name).unwrap();
    let json = serde_json::to_string(trace).unwrap();
    assert!(
        trace.logs.iter().any(|log| log.message == message),
        "no {message:?} in {json}"
    );
    for content in contents {
        assert!(!json.contains(content), "{content} in {json}");
    }
    trace
}

#[test]
fn a_failed_mailer_s_error_is_masked() {
    if !alone!(a_failed_mailer_s_error_is_masked) {
        return;
    }
    let trace = holds_no_content(
        "GET /failover",
        "Mailer failed, trying the next one",
        &["failover@example.com", "top-secret", "Reset"],
    );

    let failed = trace
        .logs
        .iter()
        .find(|log| log.message == "Mailer failed, trying the next one")
        .unwrap();
    assert_eq!(failed.target, "laravel::mail");
    assert_eq!(failed.fields["error"], "[masked]");
    assert!(failed.fields.contains_key("mailer"), "{:?}", failed.fields);
}

#[test]
fn an_sms_s_number_and_text_stay_out() {
    if !alone!(an_sms_s_number_and_text_stay_out) {
        return;
    }
    holds_no_content("GET /sms", "SMS logged", &["5555550123", "top-secret"]);
}

#[test]
fn a_broadcast_s_payload_stays_out() {
    if !alone!(a_broadcast_s_payload_stays_out) {
        return;
    }
    let trace = holds_no_content("GET /ship", "Broadcasting event", &["top-secret"]);

    let broadcast = trace
        .logs
        .iter()
        .find(|log| log.message == "Broadcasting event")
        .unwrap();
    assert_eq!(broadcast.target, "laravel::broadcast");
    assert_eq!(broadcast.fields.keys().collect::<Vec<_>>(), ["channels", "event"]);
}

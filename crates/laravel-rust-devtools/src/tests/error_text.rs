//! What the framework's errors say, from real failures: a response body an API sent back, the
//! recipient a mailer refused. One application records them twice, with the error text masked, as
//! by default, and with it turned on. `init_logging` installs the process's subscriber once, so
//! each test runs in a process of its own and records the application there.

use std::sync::{Arc, OnceLock};

use laravel::head::schema::Schema;
use laravel::head::{self, Head};
use laravel::http::client;
use laravel::mail::{self, Message};
use laravel::prelude::*;
use laravel::testing::prelude::*;

use crate::collector::Collector;
use crate::harness::alone;
use crate::store::{MemoryStore, Store};
use crate::trace::{LogRecord, Trace};

/// A schema whose serializer fails, quoting what it was given.
struct Unserializable;

impl serde::Serialize for Unserializable {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("top-secret-schema of ada@example.com"))
    }
}

impl Schema for Unserializable {
    fn schema_type(&self) -> &'static str {
        "Person"
    }
}

/// The traces of the same requests, with the error text masked and with it recorded.
struct Recorded {
    masked: Vec<Trace>,
    shown: Vec<Trace>,
}

fn recorded() -> &'static Recorded {
    static RECORDED: OnceLock<Recorded> = OnceLock::new();
    RECORDED.get_or_init(record)
}

fn record() -> Recorded {
    let masked = Arc::new(MemoryStore::new(10));
    let shown = Arc::new(MemoryStore::new(10));
    let (masking, showing) = (
        Collector::new(Arc::clone(&masked)),
        Collector::new(Arc::clone(&shown)).with_error_text(true),
    );
    let app = crate::harness::configure()
        // Outside debug mode, a schema that can't render is logged instead of failing the page.
        .with_envs([("APP_DEBUG", "false")])
        .with_logging(move |logging, _| {
            logging.layer(masking.clone());
            logging.layer(showing.clone());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/status", async || -> laravel::Result<&'static str> {
                    let _http = client::fake().with(
                        "api.example.com/*",
                        client::response()
                            .status(422)
                            .body(r#"{"error":"card of top-secret@example.com declined"}"#),
                    );
                    client::get("https://api.example.com/charge")
                        .await?
                        .ensure_successful()?;
                    Ok("never")
                });
                route.get("/decode", async || -> laravel::Result<&'static str> {
                    let _http = client::fake().with(
                        "api.example.com/*",
                        client::response().body("<html>top-secret-body iban DE001234</html>"),
                    );
                    let _: serde_json::Value = client::get("https://api.example.com/me").await?.json()?;
                    Ok("never")
                });
                route.get("/failover", async || -> laravel::Result<&'static str> {
                    // Neither Resend nor SES is set up here, so both fail.
                    mail::mailer("failover")
                        .to("failover@example.com")
                        .send(Message::new().subject("Reset").text("x"))
                        .await?;
                    Ok("never")
                });
                route.get("/cookie", async || -> laravel::Result<Response> {
                    // A `Set-Cookie` header the framework can't parse, so it doesn't send it.
                    Ok("cookie".with_header("set-cookie", "top-secret-cookie"))
                });
                route.get("/head", async || -> laravel::Result<String> {
                    head::merge(Head::new().schema(Unserializable));
                    Ok(head::render()?.into_string())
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
            app.get("/status").await.assert_server_error();
            app.get("/decode").await.assert_server_error();
            app.get("/failover").await.assert_server_error();
            app.get("/cookie").await.assert_ok();
            app.get("/head").await.assert_ok();
        });

    let traces = |store: &MemoryStore| -> Vec<Trace> {
        store
            .list()
            .unwrap()
            .into_iter()
            .map(|summary| store.get(summary.id).unwrap().unwrap())
            .collect()
    };
    Recorded {
        masked: traces(&masked),
        shown: traces(&shown),
    }
}

fn trace<'a>(traces: &'a [Trace], name: &str) -> &'a Trace {
    traces.iter().find(|trace| trace.name == name).unwrap()
}

fn line<'a>(trace: &'a Trace, target: &str) -> &'a LogRecord {
    trace.logs.iter().find(|log| log.target == target).unwrap()
}

#[test]
fn a_reported_error_keeps_its_kind_and_place_but_not_its_text() {
    if !alone!(a_reported_error_keeps_its_kind_and_place_but_not_its_text) {
        return;
    }
    let traces = &recorded().masked;

    for name in ["GET /status", "GET /decode", "GET /failover"] {
        let trace = trace(traces, name);
        let json = serde_json::to_string(trace).unwrap();
        // The URL a request went to is the HTTP client span's, without its query: not a value.
        for content in ["top-secret", "DE001234", "failover@example.com"] {
            assert!(!json.contains(content), "{content} in {json}");
        }

        let error = line(trace, "laravel::errors");
        assert_eq!(error.message, "[masked]");
        assert!(
            error.fields["type"].as_str().is_some_and(|kind| !kind.is_empty()),
            "{error:?}"
        );
        assert!(error.fields.contains_key("location"), "{error:?}");
        assert!(
            error.fields.get("causes").is_none_or(|causes| causes == "[masked]"),
            "{error:?}"
        );
    }

    let failed = line(trace(traces, "GET /failover"), "laravel::mail");
    assert_eq!(failed.fields["error"], "[masked]");

    let head = trace(traces, "GET /head");
    let json = serde_json::to_string(head).unwrap();
    assert!(!json.contains("top-secret-schema"), "{json}");
    assert_eq!(line(head, "laravel::head").fields["problem"], "[masked]");
}

#[test]
fn turned_on_an_error_s_text_is_recorded() {
    if !alone!(turned_on_an_error_s_text_is_recorded) {
        return;
    }
    let traces = &recorded().shown;

    let status = line(trace(traces, "GET /status"), "laravel::errors");
    assert!(status.message.contains("top-secret@example.com"), "{status:?}");
    let decode = line(trace(traces, "GET /decode"), "laravel::errors");
    assert!(decode.message.contains("top-secret-body"), "{decode:?}");

    let failover = trace(traces, "GET /failover");
    assert_ne!(line(failover, "laravel::mail").fields["error"], "[masked]");
    assert_ne!(line(failover, "laravel::errors").message, "[masked]");

    let head = line(trace(traces, "GET /head"), "laravel::head");
    assert!(
        head.fields["problem"]
            .as_str()
            .is_some_and(|problem| problem.contains("top-secret-schema")),
        "{head:?}"
    );
}

#[test]
fn a_cookie_that_can_t_be_parsed_is_masked_either_way() {
    if !alone!(a_cookie_that_can_t_be_parsed_is_masked_either_way) {
        return;
    }
    for traces in [&recorded().masked, &recorded().shown] {
        let trace = trace(traces, "GET /cookie");
        let json = serde_json::to_string(trace).unwrap();
        assert!(!json.contains("top-secret-cookie"), "{json}");
        assert_eq!(line(trace, "laravel::cookie").fields["header"], "[masked]");
    }
}

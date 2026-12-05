//! The panel's names for what the API writes, in `frontend/src/panel/wire.ts`, are the ones serde
//! writes for the Rust types. A new variant fails to compile here until it is listed, and then fails
//! the test until the panel knows it.

use serde::Serialize;

use crate::trace::{Boundary, Level, SpanKind, TraceKind};

const WIRE: &str = include_str!("../../../../frontend/src/panel/wire.ts");

/// The line of `wire.ts` that lists `values` as `name`, as serde writes them.
fn listed<T: Serialize>(name: &str, values: &[T]) -> String {
    let names: Vec<String> = values
        .iter()
        .map(|value| format!("'{}'", serde_json::to_value(value).unwrap().as_str().unwrap()))
        .collect();
    format!("export const {name} = [{}] as const;", names.join(", "))
}

fn every_trace_kind() -> [TraceKind; 6] {
    // A new variant fails to compile here until it is listed below.
    match TraceKind::Request {
        TraceKind::Request
        | TraceKind::Command
        | TraceKind::Job
        | TraceKind::ScheduledTask
        | TraceKind::Workflow
        | TraceKind::Tick => {}
    }
    [
        TraceKind::Request,
        TraceKind::Command,
        TraceKind::Job,
        TraceKind::ScheduledTask,
        TraceKind::Workflow,
        TraceKind::Tick,
    ]
}

fn every_span_kind() -> [SpanKind; 8] {
    match SpanKind::Query {
        SpanKind::Query
        | SpanKind::Cache
        | SpanKind::Redis
        | SpanKind::Http
        | SpanKind::Mail
        | SpanKind::Sms
        | SpanKind::Work
        | SpanKind::Other => {}
    }
    [
        SpanKind::Query,
        SpanKind::Cache,
        SpanKind::Redis,
        SpanKind::Http,
        SpanKind::Mail,
        SpanKind::Sms,
        SpanKind::Work,
        SpanKind::Other,
    ]
}

fn every_level() -> [Level; 4] {
    match Level::Debug {
        Level::Debug | Level::Info | Level::Warn | Level::Error => {}
    }
    [Level::Debug, Level::Info, Level::Warn, Level::Error]
}

fn every_boundary() -> [Boundary; 5] {
    match Boundary::Begin {
        Boundary::Begin | Boundary::Commit | Boundary::Rollback | Boundary::Savepoint | Boundary::Release => {}
    }
    [
        Boundary::Begin,
        Boundary::Commit,
        Boundary::Rollback,
        Boundary::Savepoint,
        Boundary::Release,
    ]
}

#[test]
fn the_panel_knows_every_name_the_api_writes() {
    for line in [
        listed("KINDS", &every_trace_kind()),
        listed("SPAN_KINDS", &every_span_kind()),
        listed("LEVELS", &every_level()),
        listed("BOUNDARIES", &every_boundary()),
    ] {
        assert!(WIRE.lines().any(|wire| wire == line), "wire.ts lacks `{line}`");
    }
}

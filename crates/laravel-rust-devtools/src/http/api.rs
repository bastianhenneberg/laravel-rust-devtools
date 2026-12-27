//! `/_devtools/api`: the recorded traces, as JSON.

use std::sync::Arc;

use laravel::container::Inject;
use laravel::http::{IntoResponse, Json, NoContent, Query, Response, header};
use laravel::routing::Params;
use serde::Serialize;

use crate::store::Store;
use crate::trace::{TraceId, TraceKind, TraceSummary};

/// The store the collector records into, as the API reads it.
pub(crate) struct History(pub(crate) Arc<dyn Store>);

/// What `GET /_devtools/api/traces` lists. A value that doesn't fit is dropped, not refused.
#[laravel::query]
pub(crate) struct TraceFilter {
    kind: Option<TraceKind>,
    #[default = 100]
    // At most the panel's `MAX_LIST` in `frontend/src/panel/wire.ts`, which asks for that many.
    #[validate(min_value(1), max_value(1000))]
    limit: usize,
}

/// `GET /_devtools/api/traces`: the most recent traces' summaries, the newest first.
pub(crate) async fn index(history: Inject<History>, Query(filter): Query<TraceFilter>) -> laravel::Result<Response> {
    let store = Arc::clone(&history.0);
    let summaries = laravel::task::spawn_blocking(move || store.list()).await??;
    let kind = filter.kind;

    let listed: Vec<TraceSummary> = summaries
        .into_iter()
        .filter(|summary| kind.is_none_or(|kind| summary.kind == kind))
        .take(filter.limit)
        .collect();
    Ok(unstored(listed))
}

/// `GET /_devtools/api/traces/{id}`: one trace, whole.
pub(crate) async fn show(history: Inject<History>, Params(id): Params<TraceId>) -> laravel::Result<Response> {
    let store = Arc::clone(&history.0);
    match laravel::task::spawn_blocking(move || store.get(id)).await?? {
        Some(trace) => Ok(unstored(trace)),
        None => laravel::abort!(404),
    }
}

/// `GET /_devtools/api/traces/{id}/summary`: what a list shows of one trace, for the pill. `204` for one the history
/// doesn't hold: the pill asks before the trace is written, and browsers log a `404` as an error in the page's console.
pub(crate) async fn summary(history: Inject<History>, Params(id): Params<TraceId>) -> laravel::Result<Response> {
    let store = Arc::clone(&history.0);
    match laravel::task::spawn_blocking(move || store.summary(id)).await?? {
        Some(summary) => Ok(unstored(summary)),
        None => Ok(NoContent.with_header(header::CACHE_CONTROL, "no-store")),
    }
}

/// `DELETE /_devtools/api/traces`: forget every trace.
pub(crate) async fn destroy(history: Inject<History>) -> laravel::Result<NoContent> {
    let store = Arc::clone(&history.0);
    laravel::task::spawn_blocking(move || store.clear()).await??;

    Ok(NoContent)
}

/// `value` as JSON that neither the browser nor a proxy keeps: a trace holds paths, queries and log
/// lines.
fn unstored(value: impl Serialize) -> Response {
    Json(value).with_header(header::CACHE_CONTROL, "no-store")
}

//! The `tracing` layer that turns the framework's spans into [`Trace`]s.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::registry::{LookupSpan, SpanRef};

use crate::store::Store;
use crate::trace::{Dropped, Fields, Level, LogRecord, SpanKind, SpanRecord, Trace, TraceId, TraceKind};

/// How much one [`Trace`] may hold, so a runaway loop can't fill the memory. What doesn't fit is
/// counted in [`Trace::dropped`].
///
/// ```
/// use laravel_rust_devtools::Limits;
///
/// let limits = Limits::default().spans(5_000).logs(1_000);
/// assert_eq!(limits.max_spans(), 5_000);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    spans: usize,
    logs: usize,
    value_len: usize,
}

impl Default for Limits {
    /// 1 000 spans, 500 log lines, and 4 KiB per field value.
    fn default() -> Self {
        Self {
            spans: 1_000,
            logs: 500,
            value_len: 4 * 1024,
        }
    }
}

impl Limits {
    /// Keep at most `spans` spans per trace.
    #[must_use]
    pub fn spans(mut self, spans: usize) -> Self {
        self.spans = spans;
        self
    }

    /// Keep at most `logs` log lines per trace.
    #[must_use]
    pub fn logs(mut self, logs: usize) -> Self {
        self.logs = logs;
        self
    }

    /// Cut a field's text after `bytes` bytes, at a character boundary.
    #[must_use]
    pub fn value_len(mut self, bytes: usize) -> Self {
        self.value_len = bytes;
        self
    }

    /// The most spans a trace keeps.
    #[must_use]
    pub fn max_spans(&self) -> usize {
        self.spans
    }

    /// The most log lines a trace keeps.
    #[must_use]
    pub fn max_logs(&self) -> usize {
        self.logs
    }

    /// The longest field text a trace keeps, in bytes.
    #[must_use]
    pub fn max_value_len(&self) -> usize {
        self.value_len
    }
}

/// A `tracing` layer that records each request, console command, queued job, scheduled task,
/// workflow step and tick as a [`Trace`] and puts it in a [`Store`] when the work ends.
///
/// It records the spans and log lines inside each unit of work, at `DEBUG` and above. Spans outside
/// any unit of work, such as a queue worker polling for jobs, aren't recorded. Fields whose name
/// suggests a secret, such as `password` or `token`, are recorded as `[masked]`.
///
/// ```no_run
/// use std::sync::Arc;
///
/// use laravel_rust_devtools::{Collector, MemoryStore};
///
/// laravel::Application::configure().with_logging(|logging, _| {
///     logging.layer(Collector::new(Arc::new(MemoryStore::new(100))));
/// });
/// ```
#[derive(Debug, Clone)]
pub struct Collector {
    store: Arc<dyn Store>,
    limits: Limits,
}

impl Collector {
    /// A collector that puts finished traces in `store`, within the default [`Limits`].
    #[must_use]
    pub fn new(store: Arc<dyn Store>) -> Self {
        Self {
            store,
            limits: Limits::default(),
        }
    }

    /// Record within `limits` instead of the default ones.
    #[must_use]
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }
}

// The framework's span targets and names. Laravel for Rust doesn't export them, so tests with the
// real framework spans guard them.
const REQUEST: &str = "laravel::request";
const COMMAND: &str = "laravel::console";
const QUEUE: &str = "laravel::queue";
const SCHEDULE: &str = "laravel::schedule";
const WORKFLOW: &str = "laravel::workflow";
const TICK: &str = "laravel::tick";
const UNTRACED: &str = "laravel::untraced";

fn work(metadata: &Metadata<'_>) -> Option<TraceKind> {
    match (metadata.target(), metadata.name()) {
        (REQUEST, "request") => Some(TraceKind::Request),
        (COMMAND, "command") => Some(TraceKind::Command),
        (QUEUE, "job") => Some(TraceKind::Job),
        (SCHEDULE, "scheduled_task") => Some(TraceKind::ScheduledTask),
        (WORKFLOW, "workflow" | "step") => Some(TraceKind::Workflow),
        (TICK, "tick") => Some(TraceKind::Tick),
        _ => None,
    }
}

fn span_kind(metadata: &Metadata<'_>) -> SpanKind {
    match metadata.target() {
        "laravel::db" => SpanKind::Query,
        "laravel::cache" => SpanKind::Cache,
        "laravel::redis" => SpanKind::Redis,
        "laravel::http::client" => SpanKind::Http,
        "laravel::mail" => SpanKind::Mail,
        "laravel::sms" => SpanKind::Sms,
        _ if work(metadata).is_some() => SpanKind::Work,
        _ => SpanKind::Other,
    }
}

/// Where a span stands, kept in its extensions.
enum Place {
    /// The span is a unit of work, and its trace is being built.
    Root(Arc<Mutex<Building>>),
    /// The span is recorded at `index` in a trace.
    Span { trace: Arc<Mutex<Building>>, index: usize },
    /// The span is in a trace but not recorded: the trace had no room for it, or its level is
    /// `TRACE`. Its log lines and spans go to the nearest recorded span around it.
    Hidden {
        trace: Arc<Mutex<Building>>,
        parent: Option<usize>,
    },
    /// The framework's own housekeeping, which isn't the application's work.
    Untraced,
}

/// A trace while its work runs.
struct Building {
    id: TraceId,
    kind: TraceKind,
    /// The name of the work's span, for work that doesn't name itself.
    span_name: &'static str,
    /// Whether the trace went to the store. Detached tasks can keep the work's span open after the
    /// work ended; what they do later isn't part of it.
    finished: bool,
    started: Instant,
    started_at: SystemTime,
    fields: Fields,
    spans: Vec<OpenSpan>,
    logs: Vec<LogRecord>,
    dropped: Dropped,
}

struct OpenSpan {
    record: SpanRecord,
    started: Instant,
}

fn lock(trace: &Mutex<Building>) -> MutexGuard<'_, Building> {
    trace.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<S> Layer<S> for Collector
where
    S: Subscriber + for<'lookup> LookupSpan<'lookup>,
{
    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(LevelFilter::DEBUG)
    }

    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };
        let metadata = span.metadata();

        let place = if metadata.target() == UNTRACED {
            Some(Place::Untraced)
        } else {
            match span.parent().as_ref().and_then(|parent| place_of(parent)) {
                Some(Located::Untraced) => Some(Place::Untraced),
                Some(Located::In { trace, parent }) if *metadata.level() > tracing::Level::DEBUG => {
                    Some(Place::Hidden { trace, parent })
                }
                Some(Located::In { trace, parent }) => Some(self.open(attrs, metadata, trace, parent)),
                None => work(metadata).map(|kind| Place::Root(Arc::new(Mutex::new(self.start(kind, attrs))))),
            }
        };

        if let Some(place) = place {
            span.extensions_mut().insert(place);
        }
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };
        let extensions = span.extensions();
        match extensions.get::<Place>() {
            Some(Place::Root(trace)) => values.record(&mut Recorder::new(&mut lock(trace).fields, self.limits)),
            Some(Place::Span { trace, index }) => {
                if let Some(open) = lock(trace).spans.get_mut(*index) {
                    values.record(&mut Recorder::new(&mut open.record.fields, self.limits));
                }
            }
            Some(Place::Hidden { .. } | Place::Untraced) | None => {}
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let metadata = event.metadata();
        if *metadata.level() > tracing::Level::DEBUG {
            return;
        }
        let Some(span) = ctx.event_span(event) else { return };
        let Some(Located::In { trace, parent }) = place_of(&span) else {
            return;
        };

        let mut fields = Fields::new();
        let mut message = None;
        event.record(&mut Recorder {
            fields: &mut fields,
            message: Some(&mut message),
            limits: self.limits,
        });

        let mut building = lock(&trace);
        if building.finished {
            return;
        }
        // The framework writes a request's line when the response has been sent, and ends the
        // request there: a detached task, such as a transaction's commit, may hold its span longer.
        let ends_request = building.kind == TraceKind::Request
            && parent.is_none()
            && metadata.target() == REQUEST
            && fields.contains_key("duration_ms");

        if building.logs.len() < self.limits.logs {
            let at = building.started.elapsed();
            building.logs.push(LogRecord {
                at,
                level: level(metadata),
                target: metadata.target().to_owned(),
                message: message.unwrap_or_default(),
                span: parent,
                fields,
            });
        } else {
            building.dropped.logs += 1;
        }

        if ends_request {
            let trace = finish(&mut building);
            drop(building);
            self.store.put(trace);
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(&id) else { return };
        let Some(place) = span.extensions_mut().remove::<Place>() else {
            return;
        };

        match place {
            Place::Root(trace) => {
                let mut building = lock(&trace);
                if !building.finished {
                    let trace = finish(&mut building);
                    drop(building);
                    self.store.put(trace);
                }
            }
            Place::Span { trace, index } => {
                if let Some(open) = lock(&trace).spans.get_mut(index) {
                    open.record.duration = Some(open.started.elapsed());
                }
            }
            Place::Hidden { .. } | Place::Untraced => {}
        }
    }
}

/// Where the log lines and child spans of a span go.
enum Located {
    In {
        trace: Arc<Mutex<Building>>,
        parent: Option<usize>,
    },
    Untraced,
}

fn place_of<S>(span: &SpanRef<'_, S>) -> Option<Located>
where
    S: for<'lookup> LookupSpan<'lookup>,
{
    let extensions = span.extensions();
    match extensions.get::<Place>()? {
        Place::Root(trace) => Some(Located::In {
            trace: Arc::clone(trace),
            parent: None,
        }),
        Place::Span { trace, index } => Some(Located::In {
            trace: Arc::clone(trace),
            parent: Some(*index),
        }),
        Place::Hidden { trace, parent } => Some(Located::In {
            trace: Arc::clone(trace),
            parent: *parent,
        }),
        Place::Untraced => Some(Located::Untraced),
    }
}

impl Collector {
    fn start(&self, kind: TraceKind, attributes: &Attributes<'_>) -> Building {
        let mut fields = Fields::new();
        attributes.record(&mut Recorder::new(&mut fields, self.limits));

        Building {
            id: TraceId::new(),
            kind,
            span_name: attributes.metadata().name(),
            finished: false,
            started: Instant::now(),
            started_at: SystemTime::now(),
            fields,
            spans: Vec::new(),
            logs: Vec::new(),
            dropped: Dropped::default(),
        }
    }

    fn open(
        &self,
        attributes: &Attributes<'_>,
        metadata: &'static Metadata<'static>,
        trace: Arc<Mutex<Building>>,
        parent: Option<usize>,
    ) -> Place {
        let mut building = lock(&trace);
        if building.finished {
            drop(building);
            return Place::Hidden { trace, parent };
        }
        if building.spans.len() >= self.limits.spans {
            building.dropped.spans += 1;
            drop(building);
            return Place::Hidden { trace, parent };
        }

        let mut fields = Fields::new();
        attributes.record(&mut Recorder::new(&mut fields, self.limits));
        let now = Instant::now();
        let start = now.duration_since(building.started);
        building.spans.push(OpenSpan {
            record: SpanRecord {
                parent,
                kind: span_kind(metadata),
                name: metadata.name().to_owned(),
                target: metadata.target().to_owned(),
                start,
                duration: None,
                failed: false,
                fields,
            },
            started: now,
        });
        let index = building.spans.len() - 1;
        drop(building);

        Place::Span { trace, index }
    }
}

/// The finished trace of a unit of work that just ended.
fn finish(building: &mut Building) -> Trace {
    building.finished = true;
    let duration = building.started.elapsed();
    let mut fields = std::mem::take(&mut building.fields);
    let (otel_name, failed) = take_otel(&mut fields);

    let name = match building.kind {
        TraceKind::Request => {
            let text = |key: &str| fields.get(key).and_then(serde_json::Value::as_str).unwrap_or_default();
            format!("{} {}", text("method"), text("path"))
        }
        _ => otel_name.unwrap_or_else(|| building.span_name.to_owned()),
    };
    let status = fields
        .get("http.response.status_code")
        .and_then(serde_json::Value::as_u64)
        .and_then(|status| u16::try_from(status).ok());

    let spans = std::mem::take(&mut building.spans)
        .into_iter()
        .map(|open| {
            let mut record = open.record;
            let (name, failed) = take_otel(&mut record.fields);
            if let Some(name) = name {
                record.name = name;
            }
            record.failed = failed;
            record
        })
        .collect();

    Trace {
        id: building.id,
        kind: building.kind,
        name,
        started_at: building.started_at,
        duration,
        status,
        failed,
        fields,
        spans,
        logs: std::mem::take(&mut building.logs),
        dropped: building.dropped,
    }
}

/// Take the OpenTelemetry bookkeeping out of `fields`: the span's name, if it set one, and whether
/// it failed.
fn take_otel(fields: &mut Fields) -> (Option<String>, bool) {
    let name = match fields.remove("otel.name") {
        Some(serde_json::Value::String(name)) => Some(name),
        _ => None,
    };
    let failed = fields
        .remove("otel.status_code")
        .is_some_and(|status| status.as_str() == Some("error"));
    fields.retain(|key, _| !key.starts_with("otel."));

    (name, failed)
}

fn level(metadata: &Metadata<'_>) -> Level {
    match *metadata.level() {
        tracing::Level::ERROR => Level::Error,
        tracing::Level::WARN => Level::Warn,
        tracing::Level::INFO => Level::Info,
        _ => Level::Debug,
    }
}

/// Words in a field's name that mark its value as a secret.
const SECRETS: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "token",
    "authorization",
    "cookie",
    "api_key",
    "apikey",
    "private_key",
    "credential",
];

const MASKED: &str = "[masked]";

fn is_secret(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    SECRETS.iter().any(|secret| name.contains(secret))
}

/// Records `tracing` fields as JSON values, within the limits, masking secrets.
struct Recorder<'a> {
    fields: &'a mut Fields,
    /// Where an event's `message` goes; a span's is a field like any other.
    message: Option<&'a mut Option<String>>,
    limits: Limits,
}

impl<'a> Recorder<'a> {
    fn new(fields: &'a mut Fields, limits: Limits) -> Self {
        Self {
            fields,
            message: None,
            limits,
        }
    }

    fn insert(&mut self, field: &Field, value: serde_json::Value) {
        let value = if is_secret(field.name()) { MASKED.into() } else { value };
        self.fields.insert(field.name().to_owned(), value);
    }

    fn text(&mut self, field: &Field, mut text: String) {
        truncate(&mut text, self.limits.value_len);
        if field.name() == "message"
            && let Some(message) = self.message.as_deref_mut()
        {
            *message = Some(text);
            return;
        }
        self.insert(field, text.into());
    }
}

impl Visit for Recorder<'_> {
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.insert(field, value.into());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.insert(field, value.into());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.insert(field, value.into());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.insert(field, value.into());
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.text(field, value.to_owned());
    }

    fn record_error(&mut self, field: &Field, value: &(dyn std::error::Error + 'static)) {
        self.text(field, value.to_string());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.text(field, format!("{value:?}"));
    }
}

/// Cut `text` after at most `len` bytes, at a character boundary, and mark the cut.
fn truncate(text: &mut String, len: usize) {
    if text.len() <= len {
        return;
    }
    let mut end = len;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.push('…');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_recognised_by_their_name() {
        for name in [
            "password",
            "user.password_hash",
            "API_KEY",
            "x-csrf-token",
            "Authorization",
            "cookie",
        ] {
            assert!(is_secret(name), "{name}");
        }
        for name in ["user", "db.query.text", "cache.key", "route"] {
            assert!(!is_secret(name), "{name}");
        }
    }

    #[test]
    fn long_text_is_cut_at_a_character_boundary() {
        let mut text = "aé".repeat(4);
        truncate(&mut text, 4);

        assert_eq!(text, "aéa…");
    }

    #[test]
    fn short_text_is_left_alone() {
        let mut text = "short".to_owned();
        truncate(&mut text, 5);

        assert_eq!(text, "short");
    }
}

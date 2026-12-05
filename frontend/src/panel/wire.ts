// The names the developer tools' API writes, as the crate's serde names them. A test of the crate,
// `src/tests/wire.rs`, compares the lists with the Rust types, so neither side changes without the
// other.

/** What kind of work a trace recorded. */
export const KINDS = ['request', 'command', 'job', 'scheduled_task', 'workflow', 'tick'] as const;
export type TraceKind = (typeof KINDS)[number];

/** What a span measured. */
export const SPAN_KINDS = ['query', 'cache', 'redis', 'http', 'mail', 'sms', 'work', 'other'] as const;
export type SpanKind = (typeof SPAN_KINDS)[number];

/** The level of a log line. */
export const LEVELS = ['debug', 'info', 'warn', 'error'] as const;
export type Level = (typeof LEVELS)[number];

/** Where a query begins or ends a transaction or savepoint. */
export const BOUNDARIES = ['begin', 'commit', 'rollback', 'savepoint', 'release'] as const;
export type Boundary = (typeof BOUNDARIES)[number];

/** The most traces `/_devtools/api/traces` lists at once: `max_value` of its `limit` in `src/http/api.rs`. */
export const MAX_LIST = 1000;

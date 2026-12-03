import { useEffect, useState } from 'react';
import { load, type RawTrace, type TraceKind } from './api';

export type SpanKind = 'query' | 'cache' | 'redis' | 'http' | 'mail' | 'sms' | 'work' | 'other';
export type Level = 'debug' | 'info' | 'warn' | 'error';

export const SPAN_KINDS: readonly SpanKind[] = ['query', 'cache', 'redis', 'http', 'mail', 'sms', 'work', 'other'];
export const LEVELS: readonly Level[] = ['debug', 'info', 'warn', 'error'];

export type Fields = Record<string, unknown>;

export interface Span {
    index: number;
    /** The span around this one, always an earlier one; `null` for the work's own. */
    parent: number | null;
    /** How many spans contain this one. */
    depth: number;
    kind: SpanKind;
    name: string;
    target: string;
    start_us: number;
    /** `null` when the span had been neither left nor closed when the trace ended. */
    duration_us: number | null;
    open: boolean;
    failed: boolean;
    fields: Fields;
}

interface Log {
    at_us: number;
    level: Level;
    target: string;
    message: string;
    /** The span the line was written in, always one of the trace's; `null` for the work's own. */
    span: number | null;
    fields: Fields;
}

/** A trace whose every index points where it may, and whose every value has the type it should. */
export interface Trace {
    id: string;
    kind: TraceKind;
    name: string;
    started_at_ms: number;
    duration_us: number;
    status: number | null;
    failed: boolean;
    fields: Fields;
    spans: Span[];
    logs: Log[];
    dropped: { spans: number; logs: number };
    /** How many indices pointed nowhere they may, and were read as the work's own. */
    broken: number;
    /** The time the timeline spans: the work's, or longer when a span or line ran past it. */
    end_us: number;
}

const TRACE_KINDS: readonly string[] = ['request', 'command', 'job', 'scheduled_task', 'workflow', 'tick'];

const text = (value: unknown): string => (typeof value === 'string' ? value : '');
const time = (value: unknown): number =>
    typeof value === 'number' && Number.isFinite(value) && value >= 0 ? value : 0;
const count = (value: unknown): number =>
    Number.isSafeInteger(value) && (value as number) > 0 ? (value as number) : 0;
const object = (value: unknown): Record<string, unknown> =>
    value !== null && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
const oneOf = <T extends string>(value: unknown, allowed: readonly T[], otherwise: T): T =>
    allowed.includes(value as T) ? (value as T) : otherwise;

/**
 * `raw` as the panel may show it. A trace file is the application's to write, and a broken one, or one
 * of another version, mustn't break the panel: a span's parent comes before it, a line's span exists,
 * and an index that doesn't is counted and read as the work's own.
 */
function checked(raw: RawTrace): Trace {
    let broken = 0;
    const spans: Span[] = [];
    for (const [index, value] of list(raw.spans).entries()) {
        const span = object(value);
        const parent = span.parent;
        const fits = Number.isSafeInteger(parent) && (parent as number) >= 0 && (parent as number) < index;
        if (parent !== null && parent !== undefined && !fits) {
            broken += 1;
        }
        const duration = span.duration_us;
        spans.push({
            index,
            parent: fits ? (parent as number) : null,
            depth: fits ? (spans[parent as number]?.depth ?? 0) + 1 : 0,
            kind: oneOf(span.kind, SPAN_KINDS, 'other'),
            name: text(span.name),
            target: text(span.target),
            start_us: time(span.start_us),
            duration_us: duration === null || duration === undefined ? null : time(duration),
            open: span.open === true,
            failed: span.failed === true,
            fields: object(span.fields),
        });
    }

    const logs: Log[] = list(raw.logs).map((value) => {
        const log = object(value);
        const span = log.span;
        const fits = Number.isSafeInteger(span) && (span as number) >= 0 && (span as number) < spans.length;
        if (span !== null && span !== undefined && !fits) {
            broken += 1;
        }
        return {
            at_us: time(log.at_us),
            level: oneOf(log.level, LEVELS, 'info'),
            target: text(log.target),
            message: text(log.message),
            span: fits ? (span as number) : null,
            fields: object(log.fields),
        };
    });

    const duration = time(raw.duration_us);
    let end = Math.max(1, duration);
    for (const span of spans) {
        end = Math.max(end, span.start_us + (span.duration_us ?? 0));
    }
    for (const log of logs) {
        end = Math.max(end, log.at_us);
    }
    const status = raw.status;
    const dropped = object(raw.dropped);

    return {
        id: text(raw.id),
        kind: oneOf(raw.kind, TRACE_KINDS, 'request') as TraceKind,
        name: text(raw.name),
        started_at_ms: time(raw.started_at_ms),
        duration_us: duration,
        status: Number.isSafeInteger(status) ? (status as number) : null,
        failed: raw.failed === true,
        fields: object(raw.fields),
        spans,
        logs,
        dropped: { spans: count(dropped.spans), logs: count(dropped.logs) },
        broken,
        end_us: end,
    };
}

/** A trace on its way, or why it isn't there, or it, checked, with the API's answer as it came for the export. */
type Loaded =
    | { state: 'loading' }
    | { state: 'missing' }
    | { state: 'failed' }
    | { state: 'ready'; trace: Trace; body: string };

/** The trace `id`, loaded once: a trace doesn't change once it's written. */
export function useTrace(id: string, retry: number): Loaded {
    const [loaded, setLoaded] = useState<{ id: string; retry: number; value: Loaded } | null>(null);

    useEffect(() => {
        const asking = new AbortController();
        void load(id, asking.signal).then((answer) => {
            if (!asking.signal.aborted) {
                setLoaded({
                    id,
                    retry,
                    value:
                        typeof answer === 'string'
                            ? { state: answer }
                            : { state: 'ready', trace: checked(answer.raw), body: answer.body },
                });
            }
        });

        return () => asking.abort();
    }, [id, retry]);

    return loaded && loaded.id === id && loaded.retry === retry ? loaded.value : { state: 'loading' };
}

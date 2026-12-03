import type { Span, Trace } from './trace';

/** A query at least this long, in microseconds, is marked slow. */
export const SLOW_US = 100_000;
/** The same `SELECT` this many times inside the same span, or in calls of the same function, hints at a query run once per row. */
const N_PLUS_ONE = 3;
/** Time outside every span is pointed out from this share of the work, and at least `UNCOVERED_US`. */
const UNCOVERED_SHARE = 0.2;
const UNCOVERED_US = 1_000;

export type Boundary = 'begin' | 'commit' | 'rollback' | 'savepoint' | 'release';

const BOUNDARIES: Record<string, Boundary> = {
    BEGIN: 'begin',
    COMMIT: 'commit',
    ROLLBACK: 'rollback',
    SAVEPOINT: 'savepoint',
    RELEASE: 'release',
};

/** What a query ran: its SQL as the framework wrote it, literals already `?`. */
function statement(span: Span): string | null {
    const sql = span.fields['db.query.text'];
    return typeof sql === 'string' && sql !== '' ? sql : null;
}

/** A transaction's beginning or end, by the first word the framework names its span with. */
const boundary = (span: Span): Boundary | null =>
    BOUNDARIES[span.name.trim().split(/\s/, 1)[0]?.toUpperCase() ?? ''] ?? null;

export interface QueryRow {
    span: Span;
    statement: string | null;
    /** Set for the framework's span of a transaction beginning or ending. */
    boundary: Boundary | null;
    /** How many transactions were open when the query ran. */
    depth: number;
    /** How often its statement ran in the trace. */
    runs: number;
    slow: boolean;
}

interface Group {
    statement: string;
    spans: Span[];
    total_us: number;
}

interface NPlusOne {
    statement: string;
    parent: Span | null;
    spans: Span[];
}

export interface Queries {
    rows: QueryRow[];
    /** Statements by how often they ran, then by their time. */
    groups: Group[];
    /** Statements that ran more than once, counted as the history counts them. */
    repeated: number;
    hints: NPlusOne[];
    slow: number;
    total_us: number;
}

/** The trace's queries in the order they ran, grouped by statement, with what stands out. */
export function queries(trace: Trace): Queries {
    const spans = trace.spans.filter((span) => span.kind === 'query');
    const byStatement = new Map<string, Group>();
    const byParent = new Map<string, NPlusOne>();
    for (const span of spans) {
        const sql = statement(span);
        // Every transaction runs them: beginning and ending two is no statement run twice, as the history counts it too.
        if (sql === null || boundary(span) !== null) {
            continue;
        }
        const group = byStatement.get(sql) ?? { statement: sql, spans: [], total_us: 0 };
        group.spans.push(span);
        group.total_us += span.duration_us ?? 0;
        byStatement.set(sql, group);
        if (/^\s*select\b/i.test(sql)) {
            const parent = span.parent === null ? null : (trace.spans[span.parent] ?? null);
            // Each call of an instrumented function is a span of its own: calls of the same name inside the
            // same span are one loop.
            const key = parent === null ? `\u0000${sql}` : `${parent.parent ?? ''}\u0000${parent.name}\u0000${sql}`;
            const hint = byParent.get(key) ?? { statement: sql, parent, spans: [] };
            hint.spans.push(span);
            byParent.set(key, hint);
        }
    }

    let depth = 0;
    const rows = spans.map((span): QueryRow => {
        const sql = statement(span);
        const ends = boundary(span);
        if (ends === 'commit' || ends === 'rollback' || ends === 'release') {
            depth = Math.max(0, depth - 1);
        }
        const row = {
            span,
            statement: sql,
            boundary: ends,
            depth,
            runs: sql === null ? 1 : (byStatement.get(sql)?.spans.length ?? 1),
            slow: (span.duration_us ?? 0) >= SLOW_US,
        };
        if (ends === 'begin' || ends === 'savepoint') {
            depth += 1;
        }
        return row;
    });

    const groups = [...byStatement.values()].sort((a, b) => b.spans.length - a.spans.length || b.total_us - a.total_us);

    return {
        rows,
        groups,
        repeated: groups.filter((group) => group.spans.length > 1).length,
        hints: [...byParent.values()]
            .filter((hint) => hint.spans.length >= N_PLUS_ONE)
            .sort((a, b) => b.spans.length - a.spans.length),
        slow: rows.filter((row) => row.slow).length,
        total_us: spans.reduce((total, span) => total + (span.duration_us ?? 0), 0),
    };
}

/**
 * How long the work ran outside every span of its own, when that is worth saying: time nothing
 * recorded, such as hashing a password or waiting on a lock.
 */
export function uncovered(trace: Trace): number | null {
    const work = trace.duration_us;
    const spans = trace.spans
        .filter((span) => span.parent === null)
        .map((span) => [span.start_us, Math.min(work, span.start_us + (span.duration_us ?? 0))] as const)
        .sort((a, b) => a[0] - b[0]);
    let covered = 0;
    let reached = 0;
    for (const [start, end] of spans) {
        const from = Math.max(start, reached);
        if (end > from) {
            covered += end - from;
            reached = end;
        }
    }
    const outside = work - covered;

    return outside >= UNCOVERED_US && outside >= work * UNCOVERED_SHARE ? outside : null;
}

/** What kind of work a trace recorded, as the API names it. */
export type TraceKind = 'request' | 'command' | 'job' | 'scheduled_task' | 'workflow' | 'tick';

export const KINDS: readonly TraceKind[] = ['request', 'command', 'job', 'scheduled_task', 'workflow', 'tick'];

/** A trace as `/_devtools/api/traces` lists it. */
export interface TraceSummary {
    id: string;
    kind: TraceKind;
    name: string;
    started_at_ms: number;
    duration_us: number;
    status: number | null;
    failed: boolean;
    queries: number;
    repeated: number;
    logs: number;
    warnings: number;
}

/** Why the API gave nothing: no longer let in, or anything else that went wrong. */
export type Failure = 'denied' | 'failed';

const API = '/_devtools/api/traces';

/** The newest traces, the newest first. */
export async function list(): Promise<TraceSummary[] | Failure> {
    let response: Response;
    try {
        response = await fetch(`${API}?limit=1000`, { headers: { accept: 'application/json' } });
    } catch {
        return 'failed';
    }
    // Whom the developer tools no longer let in gets what an unknown path gets: a 404, or the
    // application's page for it.
    if (response.status === 404) {
        return 'denied';
    }
    if (!response.ok) {
        return 'failed';
    }
    if (!response.headers.get('content-type')?.startsWith('application/json')) {
        return 'denied';
    }
    try {
        const traces: unknown = await response.json();
        return Array.isArray(traces) ? (traces as TraceSummary[]) : 'failed';
    } catch {
        return 'failed';
    }
}

/** A whole trace as `/_devtools/api/traces/{id}` gives it, before `checked` looked at it. */
export type RawTrace = Record<string, unknown>;

/** A trace as the API gave it: its JSON, and what it says. */
interface Answer {
    body: string;
    raw: RawTrace;
}

/** One whole trace, or why it isn't there: gone from the history, or anything else that went wrong. */
export async function load(id: string, signal: AbortSignal): Promise<Answer | 'missing' | 'failed'> {
    let response: Response;
    try {
        response = await fetch(`${API}/${encodeURIComponent(id)}`, {
            headers: { accept: 'application/json' },
            signal,
        });
    } catch {
        return 'failed';
    }
    // A trace cleared since, or a browser no longer let in: the list says which.
    if (response.status === 404) {
        return 'missing';
    }
    if (!response.ok || !response.headers.get('content-type')?.startsWith('application/json')) {
        return 'failed';
    }
    try {
        const body = await response.text();
        const raw: unknown = JSON.parse(body);
        return raw !== null && typeof raw === 'object' && !Array.isArray(raw)
            ? { body, raw: raw as RawTrace }
            : 'failed';
    } catch {
        return 'failed';
    }
}

/** The CSRF token the application put in its `XSRF-TOKEN` cookie. */
function token(): string {
    const cookie = document.cookie.split('; ').find((part) => part.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

/** Forgets every trace. */
export async function clear(): Promise<Failure | null> {
    try {
        const response = await fetch(API, { method: 'DELETE', headers: { 'x-xsrf-token': token() } });
        if (response.status === 404) {
            return 'denied';
        }
        return response.ok ? null : 'failed';
    } catch {
        return 'failed';
    }
}

/** Whether the work failed: it says so, or it answered with a server error. */
export function workFailed(trace: Pick<TraceSummary, 'failed' | 'status'>): boolean {
    return trace.failed || (trace.status ?? 0) >= 500;
}

/** Whether a trace deserves a look: it failed, or it warned, or it ran a statement again. */
export function hinted(trace: TraceSummary): boolean {
    return workFailed(trace) || trace.warnings > 0 || trace.repeated > 0;
}

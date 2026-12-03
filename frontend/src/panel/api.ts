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

/** Whether a trace deserves a look: it failed, or it warned, or it ran a statement again. */
export function hinted(trace: TraceSummary): boolean {
    return trace.failed || (trace.status ?? 0) >= 500 || trace.warnings > 0 || trace.repeated > 0;
}

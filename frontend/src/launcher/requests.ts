/** Where the developer tools' own routes start; requests to them aren't the page's. */
const PREFIX = '/_devtools';

/** The header that names a response's trace. */
const TRACE_HEADER = 'x-devtools-trace';

/** A response of the application, as the launcher saw it, before its trace is in. */
export interface Seen {
    id: string;
    method: string;
    path: string;
    status: number | null;
    durationMs: number | null;
    queries: number | null;
}

/** What a trace adds: what the server measured, and what deserves a look. */
export interface Summary {
    method: string;
    path: string;
    status: number | null;
    durationMs: number;
    queries: number;
    serverError: boolean;
    logs: number;
    repeated: number;
}

/** What `Server-Timing` says: the application's time and its queries. */
function timing(
    entries: { name: string; duration: number; description: string }[],
): Pick<Seen, 'durationMs' | 'queries'> {
    const app = entries.find((entry) => entry.name === 'app');
    const db = entries.find((entry) => entry.name === 'db');
    const queries = db ? Number.parseInt(db.description, 10) : Number.NaN;

    return { durationMs: app ? app.duration : null, queries: Number.isNaN(queries) ? null : queries };
}

/** `Server-Timing`'s text as entries, as the browser gives them for the page itself. */
function parseTiming(header: string | null): { name: string; duration: number; description: string }[] {
    if (!header) {
        return [];
    }

    return header.split(',').map((metric) => {
        const [name = '', ...params] = metric.split(';').map((part) => part.trim());
        const param = (key: string) => {
            const found = params.find((part) => part.startsWith(`${key}=`));
            return found ? found.slice(key.length + 1).replace(/^"|"$/g, '') : '';
        };

        return { name, duration: Number.parseFloat(param('dur')) || 0, description: param('desc') };
    });
}

/** The page's own response, from the browser's navigation timing and the launcher's script tag. */
export function page(): Seen | null {
    const id = document.querySelector<HTMLScriptElement>('script[data-devtools-trace]')?.dataset.devtoolsTrace;
    if (!id) {
        return null;
    }
    const [navigation] = performance.getEntriesByType('navigation') as PerformanceNavigationTiming[];

    return {
        id,
        method: 'GET',
        path: location.pathname,
        status: navigation?.responseStatus || null,
        ...timing(navigation ? [...navigation.serverTiming] : []),
    };
}

/** A response, if it is the application's and has a trace. */
function seen(method: string, url: string, status: number, header: (name: string) => string | null): Seen | null {
    const id = header(TRACE_HEADER);
    let target: URL;
    try {
        target = new URL(url, location.href);
    } catch {
        return null;
    }
    if (
        !id ||
        target.origin !== location.origin ||
        target.pathname === PREFIX ||
        target.pathname.startsWith(`${PREFIX}/`)
    ) {
        return null;
    }

    return {
        id,
        method: method.toUpperCase(),
        path: target.pathname,
        status: status || null,
        ...timing(parseTiming(header('server-timing'))),
    };
}

/**
 * Calls `observe` for each response of the application that `fetch` or `XMLHttpRequest` receives,
 * Inertia's visits among them, and returns the `fetch` the page had, for the launcher's own requests.
 */
export function watch(observe: (seen: Seen) => void): typeof fetch {
    const original = window.fetch;
    const wrapped = async function (input: RequestInfo | URL, ...rest: [RequestInit?]) {
        const [init] = rest;
        const response = await original(input, ...rest);
        const method = init?.method ?? (input instanceof Request ? input.method : 'GET');
        const found = seen(method, response.url, response.status, (name) => response.headers.get(name));
        if (found) {
            observe(found);
        }

        return response;
    };
    // The native's name and length, for code of the page that looks at either.
    Object.defineProperty(wrapped, 'name', { value: 'fetch' });
    window.fetch = wrapped;

    const prototype = XMLHttpRequest.prototype;
    const open = prototype.open as (this: XMLHttpRequest, ...args: unknown[]) => void;
    const methods = new WeakMap<XMLHttpRequest, string>();
    prototype.open = function (this: XMLHttpRequest, ...args: unknown[]) {
        if (!methods.has(this)) {
            this.addEventListener('loadend', () => {
                const found = seen(methods.get(this) ?? 'GET', this.responseURL, this.status, (name) =>
                    this.getResponseHeader(name),
                );
                if (found) {
                    observe(found);
                }
            });
        }
        methods.set(this, String(args[0]));
        open.apply(this, args);
    } as typeof prototype.open;

    return original;
}

/** How long to wait before each new look for a trace: it is written after the response. */
const BACKOFF = [0, 50, 100, 200, 400, 600, 800];

/** The trace with `id`, summed up; `null` if it doesn't come in time or can't be read. */
export async function summary(fetcher: typeof fetch, id: string): Promise<Summary | null> {
    for (const delay of BACKOFF) {
        await new Promise((resolve) => setTimeout(resolve, delay));
        let response: Response;
        try {
            response = await fetcher(`${PREFIX}/api/traces/${encodeURIComponent(id)}`, {
                credentials: 'same-origin',
                headers: { accept: 'application/json' },
            });
        } catch {
            return null;
        }
        if (response.status === 404) {
            continue;
        }
        if (!response.ok) {
            return null;
        }
        // An answer that isn't a trace, such as the application's page for a path it doesn't
        // know, is no error of the page's.
        try {
            return summarize((await response.json()) as Trace);
        } catch {
            return null;
        }
    }

    return null;
}

interface Trace {
    name: string;
    duration_us: number;
    status: number | null;
    failed: boolean;
    spans: { kind: string; fields: Record<string, unknown> }[];
    logs: { level: string }[];
}

function summarize(trace: Trace): Summary {
    const space = trace.name.indexOf(' ');
    const statements = new Map<unknown, number>();
    const queries = trace.spans.filter((span) => span.kind === 'query');
    for (const query of queries) {
        const statement = query.fields['db.query.text'];
        if (typeof statement === 'string') {
            statements.set(statement, (statements.get(statement) ?? 0) + 1);
        }
    }

    return {
        method: space > 0 ? trace.name.slice(0, space) : '',
        path: space > 0 ? trace.name.slice(space + 1) : trace.name,
        status: trace.status,
        durationMs: trace.duration_us / 1000,
        queries: queries.length,
        serverError: trace.failed || (trace.status ?? 0) >= 500,
        logs: trace.logs.filter((log) => log.level === 'warn' || log.level === 'error').length,
        repeated: [...statements.values()].filter((count) => count > 1).length,
    };
}

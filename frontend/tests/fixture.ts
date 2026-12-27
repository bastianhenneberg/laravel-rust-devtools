import type { Page, Route } from '@playwright/test';
import { readFileSync } from 'node:fs';

export const ORIGIN = 'http://app.test';
/** A file `npm run build` put into the crate. */
export const built = (file: string) =>
    decodeURIComponent(new URL(`../../crates/laravel-rust-devtools/dist/${file}`, import.meta.url).pathname);
const LAUNCHER = built('launcher.js');

/** A trace as the API gives it, with what the pill reads. */
export interface Trace {
    name: string;
    status?: number | null;
    duration_us?: number;
    failed?: boolean;
    queries?: string[];
    logs?: string[];
}

/** What an application's response of a test says: its trace, and the request it answers. */
export interface Endpoint {
    trace: string;
    status?: number;
}

export interface Site {
    /** The pages, by path. */
    pages: Record<string, string>;
    /** The traces the API knows, by ID; a string is sent as it is, as HTML, a number as the status. */
    traces?: Record<string, Trace | string | number>;
    /** Headers of every page, such as a `Content-Security-Policy`. */
    headers?: Record<string, string>;
    /** Further responses of the application, by path. */
    endpoints?: Record<string, Endpoint>;
    /** What the panel's history API knows. */
    history?: History;
}

/** A trace as `/_devtools/api/traces` lists it. */
export interface Listed {
    id: string;
    kind: string;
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

/** The history API of a test: what it lists, whether it still lets the browser in, what it was told. */
export interface History {
    traces: Listed[];
    denied: boolean;
    /** Whether the application has a key, and so a login page, as the panel's page says. */
    login: boolean;
    /** Whether the list fails, as a server error. */
    failing: boolean;
    /** Whether clearing fails, as a server error. */
    notClearing: boolean;
    /** The headers of each `DELETE`. */
    deletes: Record<string, string>[];
    /** How often the list was asked for. */
    asked: number;
    /** Whole traces by ID, as `/_devtools/api/traces/{id}` gives them; a number answers with that status. */
    whole: Record<string, unknown>;
}

/** A listed trace with `id`, the rest as a quiet request unless `change` says otherwise. */
export function listed(id: string, change: Partial<Listed> = {}): Listed {
    return {
        id: id.padStart(32, '0'),
        kind: 'request',
        name: `GET /${id}`,
        started_at_ms: Date.UTC(2026, 11, 3, 9, 30, 0),
        duration_us: 12_500,
        status: 200,
        failed: false,
        queries: 2,
        repeated: 0,
        logs: 0,
        warnings: 0,
        ...change,
    };
}

export function history(traces: Listed[] = []): History {
    return { traces, denied: false, login: true, failing: false, notClearing: false, deletes: [], asked: 0, whole: {} };
}

/** A whole trace for `summary`, with `spans`, `logs` and whatever `change` says. */
export function whole(summary: Listed, change: Record<string, unknown> = {}): Record<string, unknown> {
    return {
        id: summary.id,
        kind: summary.kind,
        name: summary.name,
        started_at_ms: summary.started_at_ms,
        duration_us: summary.duration_us,
        status: summary.status,
        failed: summary.failed,
        fields: {},
        spans: [],
        logs: [],
        dropped: { spans: 0, logs: 0 },
        ...change,
    };
}

/** A span as a trace holds it, a quiet query at the start unless `change` says otherwise. */
export function span(name: string, change: Record<string, unknown> = {}): Record<string, unknown> {
    return {
        parent: null,
        kind: 'query',
        name,
        target: 'laravel::db',
        start_us: 0,
        duration_us: 1_000,
        open: false,
        failed: false,
        fields: {},
        ...change,
    };
}

/** A page of the application that the launcher's script ends, as the toolbar adds it. */
export function html(
    body: string,
    options: { lang?: string; head?: string; trace?: string | null; nonce?: string } = {},
): string {
    const { lang = 'en', head = '', trace = 'page', nonce } = options;
    const script =
        trace === null
            ? '<script type="module" src="/noop.js"></script>'
            : `<script type="module" src="/_devtools/launcher.js?v=1"${nonce ? ` nonce="${nonce}"` : ''} data-devtools-trace="${trace}"></script>`;

    return `<!DOCTYPE html><html lang="${lang}"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>Orders</title>${head}</head>
<body>${body}${script}</body></html>`;
}

/** A trace's summary, as `/_devtools/api/traces/{id}/summary` gives it. */
function summary(trace: Trace) {
    const queries = trace.queries ?? [];
    const statements = new Map<string, number>();
    for (const statement of queries) {
        statements.set(statement, (statements.get(statement) ?? 0) + 1);
    }
    const logs = trace.logs ?? [];

    return JSON.stringify({
        id: '0',
        kind: 'request',
        name: trace.name,
        started_at_ms: 0,
        duration_us: trace.duration_us ?? 84_000,
        status: trace.status === undefined ? 200 : trace.status,
        failed: trace.failed ?? false,
        queries: queries.length,
        repeated: [...statements.values()].filter((count) => count > 1).length,
        logs: logs.length,
        warnings: logs.filter((level) => level === 'warn' || level === 'error').length,
    });
}

/** Serves `site` to `page` at `ORIGIN`, and counts what the API was asked. */
export async function serve(page: Page, site: Site): Promise<{ asked: string[] }> {
    const asked: string[] = [];
    const api = site.history ?? history();
    await page.route(`${ORIGIN}/**`, async (route) => {
        const url = new URL(route.request().url());
        const path = url.pathname;
        if (path === '/_devtools/launcher.js') {
            return route.fulfill({ path: LAUNCHER, contentType: 'text/javascript' });
        }
        if (path === '/noop.js') {
            return route.fulfill({ body: '', contentType: 'text/javascript' });
        }
        const traced = path.match(/^\/_devtools\/api\/traces\/([^/]+)\/summary$/);
        if (traced?.[1]) {
            asked.push(traced[1]);
            const trace = site.traces?.[decodeURIComponent(traced[1])];
            if (typeof trace === 'string') {
                return route.fulfill({ body: trace, contentType: 'text/html' });
            }
            if (typeof trace === 'number') {
                return route.fulfill({ status: trace, body: '' });
            }
            return trace
                ? route.fulfill({ body: summary(trace), contentType: 'application/json' })
                : route.fulfill({ status: 204 });
        }
        const endpoint = site.endpoints?.[path];
        if (endpoint) {
            return route.fulfill({
                status: endpoint.status ?? 200,
                contentType: 'application/json',
                body: '{}',
                headers: {
                    'x-devtools-trace': endpoint.trace,
                    'server-timing': 'db;dur=1.5;desc="3 queries", app;dur=12.5',
                },
            });
        }
        if (await panel(route, path, api)) {
            return;
        }
        const found = site.pages[path];
        return found === undefined
            ? route.fulfill({ status: 404, body: 'Not Found' })
            : route.fulfill({
                  body: found,
                  contentType: 'text/html',
                  headers: { ...site.headers, 'x-devtools-trace': 'page' },
              });
    });

    return { asked };
}

/** The pill, inside its element's shadow root. */
export const pill = (page: Page) => page.locator('laravel-rust-devtools .pill');

/** Where the browser keeps the pill's place. */
export const PLACE = 'laravel-rust-devtools:place';

/**
 * Puts the pill on `edge` before the page first loads, as a browser keeps where it was dragged; what the page
 * keeps after that stays, also when it loads again.
 */
export const keep = (page: Page, edge: 'top' | 'right' | 'bottom' | 'left', collapsed = false) =>
    page.addInitScript(([key, place]) => localStorage.getItem(key) ?? localStorage.setItem(key, place), [
        PLACE,
        JSON.stringify({ edge, at: 0.5, collapsed, hidden: false }),
    ] as const);

/** The panel's page and policy, from the files `src/http/panel.rs` serves them from. */
const panelFile = (name: string) =>
    readFileSync(
        decodeURIComponent(new URL(`../../crates/laravel-rust-devtools/src/http/${name}`, import.meta.url).pathname),
        'utf8',
    );
const PANEL_POLICY = panelFile('panel.csp').trim();
const PANEL_PAGE = panelFile('panel.html').replace('{styles}', '1').replace('{script}', '1');
const panelPage = (api: History) => PANEL_PAGE.replace('{login}', String(api.login));

/** Answers `route` if it is the panel's page, one of its files or its history API. */
async function panel(route: Route, path: string, api: History): Promise<boolean> {
    const request = route.request();
    if (path === '/_devtools') {
        await route.fulfill({
            body: panelPage(api),
            contentType: 'text/html; charset=utf-8',
            headers: { 'content-security-policy': PANEL_POLICY },
        });
    } else if (path === '/_devtools/panel.js') {
        await route.fulfill({ path: built('panel.js'), contentType: 'text/javascript' });
    } else if (path === '/_devtools/panel.css') {
        await route.fulfill({ path: built('panel.css'), contentType: 'text/css' });
    } else if (path === '/_devtools/api/traces' && api.denied) {
        await route.fulfill({ status: 404, body: 'Not Found', contentType: 'text/html' });
    } else if (path === '/_devtools/api/traces' && api.failing) {
        await route.fulfill({ status: 500, body: 'Server Error', contentType: 'text/html' });
    } else if (path === '/_devtools/api/traces' && request.method() === 'DELETE' && api.notClearing) {
        await route.fulfill({ status: 500, body: 'Server Error', contentType: 'text/html' });
    } else if (path === '/_devtools/api/traces' && request.method() === 'DELETE') {
        api.deletes.push(await request.allHeaders());
        api.traces = [];
        await route.fulfill({ status: 204 });
    } else if (path.startsWith('/_devtools/api/traces/') && request.method() === 'GET') {
        const found = api.whole[decodeURIComponent(path.slice('/_devtools/api/traces/'.length))];
        await (found === undefined
            ? route.fulfill({ status: 404, body: 'Not Found', contentType: 'text/html' })
            : typeof found === 'number'
              ? route.fulfill({ status: found, body: 'Server Error', contentType: 'text/html' })
              : route.fulfill({ body: JSON.stringify(found), contentType: 'application/json' }));
    } else if (path === '/_devtools/api/traces') {
        api.asked += 1;
        await route.fulfill({ body: JSON.stringify(api.traces), contentType: 'application/json' });
    } else {
        return false;
    }

    return true;
}

/**
 * Serves the panel's page at `ORIGIN/_devtools` under its policy, with `api` as its history, and
 * collects what the policy blocked, as `window.violations`.
 */
export async function servePanel(page: Page, api: History = history(), origin = ORIGIN): Promise<History> {
    await page.addInitScript(() => {
        const seen: string[] = [];
        (window as unknown as { violations: string[] }).violations = seen;
        document.addEventListener('securitypolicyviolation', (event) =>
            seen.push(`${event.violatedDirective} ${event.blockedURI}`),
        );
    });
    await page.route(`${origin}/**`, async (route) => {
        if (!(await panel(route, new URL(route.request().url()).pathname, api))) {
            await route.fulfill({ status: 404, body: '' });
        }
    });

    return api;
}

export const violations = (page: Page) =>
    page.evaluate(() => (window as unknown as { violations: string[] }).violations);

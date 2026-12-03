import type { Page } from '@playwright/test';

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
    /** The traces the API knows, by ID; a string is sent as it is, as HTML. */
    traces?: Record<string, Trace | string>;
    /** Headers of every page, such as a `Content-Security-Policy`. */
    headers?: Record<string, string>;
    /** Further responses of the application, by path. */
    endpoints?: Record<string, Endpoint>;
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

function body(trace: Trace) {
    return JSON.stringify({
        id: '0',
        kind: 'request',
        name: trace.name,
        started_at_ms: 0,
        duration_us: trace.duration_us ?? 84_000,
        status: trace.status === undefined ? 200 : trace.status,
        failed: trace.failed ?? false,
        fields: {},
        spans: (trace.queries ?? []).map((statement) => ({
            parent: null,
            kind: 'query',
            name: 'SELECT',
            target: 'sqlx::query',
            start_us: 0,
            duration_us: 100,
            open: false,
            failed: false,
            fields: { 'db.query.text': statement },
        })),
        logs: (trace.logs ?? []).map((level) => ({
            at_us: 0,
            level,
            target: 'app',
            message: 'm',
            span: null,
            fields: {},
        })),
        dropped: { spans: 0, logs: 0 },
    });
}

/** Serves `site` to `page` at `ORIGIN`, and counts what the API was asked. */
export async function serve(page: Page, site: Site): Promise<{ asked: string[] }> {
    const asked: string[] = [];
    await page.route(`${ORIGIN}/**`, async (route) => {
        const url = new URL(route.request().url());
        const path = url.pathname;
        if (path === '/_devtools/launcher.js') {
            return route.fulfill({ path: LAUNCHER, contentType: 'text/javascript' });
        }
        if (path === '/noop.js') {
            return route.fulfill({ body: '', contentType: 'text/javascript' });
        }
        const traced = path.match(/^\/_devtools\/api\/traces\/(.+)$/);
        if (traced?.[1]) {
            asked.push(traced[1]);
            const trace = site.traces?.[decodeURIComponent(traced[1])];
            if (typeof trace === 'string') {
                return route.fulfill({ body: trace, contentType: 'text/html' });
            }
            return trace
                ? route.fulfill({ body: body(trace), contentType: 'application/json' })
                : route.fulfill({ status: 404, body: '' });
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

/** The panel's page and policy, as `src/http/panel.rs` serves them. */
const PANEL_POLICY =
    "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; " +
    "font-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'";
const PANEL_PAGE =
    '<!DOCTYPE html><html><head><meta charset="utf-8">' +
    '<meta name="viewport" content="width=device-width, initial-scale=1">' +
    '<meta name="color-scheme" content="light dark"><title>DevTools</title>' +
    '<link rel="stylesheet" href="/_devtools/panel.css?v=1">' +
    '<script type="module" src="/_devtools/panel.js?v=1"></script>' +
    '</head><body><div id="root"></div></body></html>';

/**
 * Serves the panel's page at `ORIGIN/_devtools` under its policy, and collects what the policy
 * blocked, as `window.violations`.
 */
export async function servePanel(page: Page): Promise<void> {
    await page.addInitScript(() => {
        const seen: string[] = [];
        (window as unknown as { violations: string[] }).violations = seen;
        document.addEventListener('securitypolicyviolation', (event) =>
            seen.push(`${event.violatedDirective} ${event.blockedURI}`),
        );
    });
    await page.route(`${ORIGIN}/**`, async (route) => {
        const path = new URL(route.request().url()).pathname;
        if (path === '/_devtools') {
            return route.fulfill({
                body: PANEL_PAGE,
                contentType: 'text/html; charset=utf-8',
                headers: { 'content-security-policy': PANEL_POLICY },
            });
        }
        if (path === '/_devtools/panel.js') {
            return route.fulfill({ path: built('panel.js'), contentType: 'text/javascript' });
        }
        if (path === '/_devtools/panel.css') {
            return route.fulfill({ path: built('panel.css'), contentType: 'text/css' });
        }
        return route.fulfill({ status: 404, body: '' });
    });
}

/** What the panel's policy blocked so far. */
export const violations = (page: Page) =>
    page.evaluate(() => (window as unknown as { violations: string[] }).violations);

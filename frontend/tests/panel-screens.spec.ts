import { test } from '@playwright/test';
import { history, html, listed, ORIGIN, serve, servePanel, span, whole } from './fixture';

// For the eye: the screenshots land in test-results/screens.
const SCREENS = [
    { name: 'desktop', viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 },
    { name: '1170x2532', viewport: { width: 390, height: 844 }, deviceScaleFactor: 3 },
];

const PAGE = 'f'.repeat(32);
const minutes = (n: number) => Date.UTC(2026, 11, 3, 9, 30, 0) - n * 60_000;
const TRACES = [
    listed(PAGE, { name: 'GET /orders', queries: 14, repeated: 2, duration_us: 48_300, started_at_ms: minutes(0) }),
    listed('c2', { kind: 'job', name: 'SendInvoice', status: null, failed: true, started_at_ms: minutes(1) }),
    listed('c3', {
        name: 'POST /orders',
        status: 422,
        warnings: 1,
        queries: 8,
        repeated: 1,
        duration_us: 18_400,
        started_at_ms: minutes(2),
    }),
    listed('c4', { name: 'GET /login', status: 302, queries: 0, duration_us: 900, started_at_ms: minutes(3) }),
    listed('c5', { kind: 'scheduled_task', name: 'prune-sessions', status: null, started_at_ms: minutes(5) }),
    listed('c6', {
        kind: 'command',
        name: 'app:import-customers',
        status: null,
        queries: 120,
        started_at_ms: minutes(9),
    }),
    listed('c7', { name: 'GET /customers/42', queries: 4, started_at_ms: minutes(12) }),
    listed('c8', { name: 'DELETE /customers/42', status: 500, failed: true, warnings: 1, started_at_ms: minutes(14) }),
];

const STORE = TRACES[2]!;
const STORE_SPANS = [
    span('validate', { kind: 'other', target: 'shop::orders', start_us: 800, duration_us: 1_900 }),
    span('BEGIN', { boundary: 'begin', start_us: 3_000, duration_us: 300 }),
    span('INSERT orders', {
        start_us: 3_400,
        duration_us: 2_100,
        fields: {
            'db.query.text': 'insert into "orders" ("customer_id", "total") values ($1, $2)',
            'db.response.returned_rows': 1,
        },
    }),
    span('SELECT customers', {
        start_us: 5_800,
        duration_us: 1_200,
        failed: true,
        fields: { 'db.query.text': 'select * from "customers" where "id" = $1', 'error.type': '22P02' },
    }),
    span('COMMIT', { boundary: 'commit', start_us: 7_200, duration_us: 400 }),
    span('cache forget', { kind: 'cache', target: 'laravel::cache', start_us: 7_900, duration_us: 150 }),
    span('mail OrderPlaced', { kind: 'mail', target: 'laravel::mail', start_us: 8_200, duration_us: 3_400 }),
    span('render', { parent: 6, kind: 'other', target: 'shop::mail', start_us: 8_400, duration_us: 2_600 }),
    ...[0, 1, 2, 3].map((n) =>
        span('SELECT products', {
            parent: 7,
            start_us: 8_600 + n * 500,
            duration_us: 80 + n * 10,
            fields: { 'db.query.text': 'select * from "products" where "id" = $1' },
        }),
    ),
    span('POST api.payments.test/charges', {
        kind: 'http',
        target: 'laravel::http',
        start_us: 11_900,
        duration_us: 5_000,
        open: true,
    }),
];
const STORE_TRACE = whole(STORE, {
    duration_us: 18_400,
    fields: { route: '/orders', 'http.request.header.cookie': '[masked]' },
    spans: STORE_SPANS,
    logs: [
        {
            at_us: 2_600,
            level: 'warn',
            target: 'shop::orders',
            message: 'the address could not be verified',
            span: 0,
            fields: {},
        },
        { at_us: 9_000, level: 'info', target: 'shop::mail', message: 'mail queued', span: 7, fields: {} },
    ],
    dropped: { spans: 0, logs: 0 },
});

for (const screen of SCREENS) {
    for (const lang of ['de', 'en']) {
        for (const colorScheme of ['light', 'dark'] as const) {
            const shot = `${screen.name}-${lang}-${colorScheme}`;
            const open = async (browser: import('@playwright/test').Browser) => {
                const context = await browser.newContext({
                    viewport: screen.viewport,
                    deviceScaleFactor: screen.deviceScaleFactor,
                    colorScheme,
                    locale: lang,
                    timezoneId: 'Europe/Berlin',
                });
                return { context, page: await context.newPage() };
            };

            test(`panel ${shot}`, async ({ browser }) => {
                const { context, page } = await open(browser);
                const api = history(structuredClone(TRACES));
                api.whole[STORE.id] = STORE_TRACE;
                await servePanel(page, api);
                await page.goto(`${ORIGIN}/_devtools?lang=${lang}`);
                await page.getByRole('listitem').first().waitFor();
                await page.screenshot({ path: `test-results/screens/panel-${shot}.png`, animations: 'disabled' });
                await page.getByRole('listitem').nth(2).getByRole('button').click();
                await page.getByRole('tab').first().waitFor();
                await page.screenshot({ path: `test-results/screens/trace-${shot}.png`, animations: 'disabled' });
                await page.getByRole('tab').nth(1).click();
                const timeline = page.locator('ol').last().getByRole('button');
                await timeline.first().waitFor();
                await page.screenshot({ path: `test-results/screens/timeline-${shot}.png`, animations: 'disabled' });
                await timeline.nth(2).click();
                await page.getByRole('heading', { level: 3 }).waitFor();
                // The details narrow the timeline, and the rows move under the pointer that chose one.
                await page.mouse.move(0, 0);
                await page.screenshot({ path: `test-results/screens/span-${shot}.png`, animations: 'disabled' });
                for (const [index, view] of ['sql', 'logs', 'more', 'errors'].entries()) {
                    await page
                        .getByRole('tab')
                        .nth(index + 2)
                        .click();
                    await page.getByRole('tabpanel').waitFor();
                    await page.screenshot({ path: `test-results/screens/${view}-${shot}.png`, animations: 'disabled' });
                }
                await context.close();
            });

            test(`dock ${shot}`, async ({ browser }) => {
                const { context, page } = await open(browser);
                await serve(page, {
                    pages: {
                        '/orders': html(
                            '<main style="font: 16px system-ui; padding: 24px"><h1>Orders</h1><p>The application’s own page.</p></main>',
                            { lang, trace: PAGE },
                        ),
                    },
                    traces: { [PAGE]: { name: 'GET /orders', queries: ['select a', 'select a', 'select b'] } },
                    history: {
                        ...history(structuredClone(TRACES)),
                        whole: { [PAGE]: whole(TRACES[0]!, { spans: STORE_SPANS.slice(1, 6) }) },
                    },
                });
                await page.goto(`${ORIGIN}/orders`);
                await page.locator('laravel-rust-devtools .logo').click();
                // A wide panel shows the pill's trace next to the history; a narrow one, the history.
                await page.frameLocator('laravel-rust-devtools iframe').locator('[aria-current="true"]').waitFor();
                await page.screenshot({ path: `test-results/screens/dock-${shot}.png`, animations: 'disabled' });
                await context.close();
            });
        }
    }
}

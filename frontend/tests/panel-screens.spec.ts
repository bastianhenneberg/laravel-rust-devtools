import { test } from '@playwright/test';
import { history, html, listed, ORIGIN, serve, servePanel } from './fixture';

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
    listed('c3', { name: 'POST /orders', status: 422, warnings: 1, queries: 3, started_at_ms: minutes(2) }),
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
                await servePanel(page, history(structuredClone(TRACES)));
                await page.goto(`${ORIGIN}/_devtools?lang=${lang}`);
                await page.getByRole('listitem').first().waitFor();
                await page.screenshot({ path: `test-results/screens/panel-${shot}.png`, animations: 'disabled' });
                await page.getByRole('listitem').nth(2).getByRole('button').click();
                await page.getByRole('heading', { level: 2 }).waitFor();
                await page.screenshot({ path: `test-results/screens/trace-${shot}.png`, animations: 'disabled' });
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
                    history: history(structuredClone(TRACES)),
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

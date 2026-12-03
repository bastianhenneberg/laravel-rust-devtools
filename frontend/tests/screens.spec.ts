import { expect, test } from '@playwright/test';
import { html, ORIGIN, pill, serve } from './fixture';

// A page like an application's, for the eye: the screenshots land in test-results/screens.
const PAGE = `<style>
body { margin: 0; font: 15px/1.5 system-ui, sans-serif; background: #f8fafc; color: #0f172a; }
header { padding: 16px 24px; background: #fff; border-bottom: 1px solid #e2e8f0; font-weight: 600; }
main { padding: 24px; } table { width: 100%; border-collapse: collapse; background: #fff; }
td, th { padding: 10px 12px; border-bottom: 1px solid #e2e8f0; text-align: left; }
@media (prefers-color-scheme: dark) {
    body { background: #020617; color: #e2e8f0; } header, table { background: #0f172a; border-color: #1e293b; }
    td, th { border-color: #1e293b; }
}
</style><header>Connect Manager</header><main><h1>Orders</h1><table><tr><th>No.</th><th>Customer</th><th>Total</th></tr>
${Array.from({ length: 24 }, (_, row) => `<tr><td>${1000 + row}</td><td>Customer ${row + 1}</td><td>${(row * 37.5).toFixed(2)} €</td></tr>`).join('')}
</table></main>`;

const SCREENS = [
    { name: 'desktop', viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 },
    { name: '1170x2532', viewport: { width: 390, height: 844 }, deviceScaleFactor: 3 },
];

for (const screen of SCREENS) {
    for (const lang of ['de', 'en']) {
        for (const colorScheme of ['light', 'dark'] as const) {
            test(`${screen.name} ${lang} ${colorScheme}`, async ({ browser }) => {
                const context = await browser.newContext({
                    viewport: screen.viewport,
                    deviceScaleFactor: screen.deviceScaleFactor,
                    colorScheme,
                    locale: lang,
                });
                const page = await context.newPage();
                await serve(page, {
                    pages: { '/orders': html(PAGE, { lang }) },
                    traces: {
                        page: {
                            name: 'GET /orders',
                            duration_us: 84_000,
                            queries: Array.from({ length: 12 }, (_, n) => (n < 9 ? 'select users' : `select ${n}`)),
                            logs: ['warn'],
                        },
                    },
                });
                await page.goto(`${ORIGIN}/orders`);
                await expect(pill(page)).toContainText('84');
                await page.screenshot({
                    path: `test-results/screens/${screen.name}-${lang}-${colorScheme}.png`,
                    animations: 'disabled',
                });
                await context.close();
            });
        }
    }
}

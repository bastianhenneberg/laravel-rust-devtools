import { test } from '@playwright/test';
import { ORIGIN, servePanel } from './fixture';

// The panel's page on its own, for the eye: the screenshots land in test-results/screens.
const SCREENS = [
    { name: 'desktop', viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 },
    { name: '1170x2532', viewport: { width: 390, height: 844 }, deviceScaleFactor: 3 },
];

for (const screen of SCREENS) {
    for (const lang of ['de', 'en']) {
        for (const colorScheme of ['light', 'dark'] as const) {
            test(`panel ${screen.name} ${lang} ${colorScheme}`, async ({ browser }) => {
                const context = await browser.newContext({
                    viewport: screen.viewport,
                    deviceScaleFactor: screen.deviceScaleFactor,
                    colorScheme,
                });
                const page = await context.newPage();
                await servePanel(page);
                await page.goto(`${ORIGIN}/_devtools?lang=${lang}`);
                await page.getByRole('heading', { level: 1 }).waitFor();
                await page.screenshot({
                    path: `test-results/screens/panel-${screen.name}-${lang}-${colorScheme}.png`,
                    animations: 'disabled',
                });
                await context.close();
            });
        }
    }
}

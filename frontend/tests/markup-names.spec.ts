import { expect, test } from '@playwright/test';
import { history, listed, ORIGIN, servePanel } from './fixture';

const MARKUP = 'GET /<img src=x onerror="window.hit=1">';

test('a trace named with markup is shown as text, in the history and its head', async ({ page }) => {
    await servePanel(
        page,
        history([listed('a1', { name: MARKUP }), listed('a2', { kind: 'job', name: '<b>Job</b>' })]),
    );
    await page.goto(`${ORIGIN}/_devtools?lang=en`);

    const rows = page.getByRole('list', { name: 'History' }).getByRole('button');
    await expect(rows.first()).toContainText(MARKUP);
    await expect(rows.nth(1)).toContainText('<b>Job</b>');
    await rows.first().click();
    await expect(page.getByRole('heading', { level: 2 })).toHaveText(MARKUP);
    expect(await page.locator('img, b').count()).toBe(0);
    expect(await page.evaluate(() => (window as unknown as { hit?: number }).hit)).toBeUndefined();
});

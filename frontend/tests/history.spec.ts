import { expect, test, type Page } from '@playwright/test';
import { history, listed, ORIGIN, servePanel, type History } from './fixture';

const TRACES = [
    listed('a1', { name: 'GET /orders', queries: 7, repeated: 1 }),
    listed('a2', { kind: 'job', name: 'SendInvoice', status: null, failed: true }),
    listed('a3', { name: 'POST /orders', status: 422, warnings: 2 }),
    listed('a4', { kind: 'command', name: 'app:import', status: null }),
    listed('a5', { name: 'GET /customers' }),
];

async function show(page: Page, api: History = history(structuredClone(TRACES)), lang = 'en') {
    await servePanel(page, api);
    await page.goto(`${ORIGIN}/_devtools?lang=${lang}`);

    return api;
}

const rows = (page: Page) => page.getByRole('list', { name: 'History' }).getByRole('button');

test('the history lists every trace, the newest first, with what deserves a look', async ({ page }) => {
    await show(page);

    await expect(rows(page)).toHaveText([
        /GET \/orders/,
        /SendInvoice/,
        /POST \/orders/,
        /app:import/,
        /GET \/customers/,
    ]);
    const orders = rows(page).first();
    await expect(orders).toContainText('Request:');
    await expect(orders).toContainText('Status 200');
    await expect(orders).toContainText('12.5 ms');
    await expect(orders).toContainText('7 queries');
    await expect(orders).toContainText('1 query ran more than once');
    await expect(rows(page).nth(1)).toContainText('Job:');
    await expect(rows(page).nth(1)).toContainText('Failed');
    await expect(rows(page).nth(2)).toContainText('2 log lines at Warning or above');
});

test('kind, search and hints narrow the history down', async ({ page }) => {
    await show(page);

    await page.getByRole('combobox', { name: 'Kind', exact: true }).selectOption({ label: 'Jobs' });
    await expect(rows(page)).toHaveText([/SendInvoice/]);
    await page.getByRole('combobox', { name: 'Kind', exact: true }).selectOption({ label: 'Requests' });
    await expect(rows(page)).toHaveCount(3);

    await page.getByRole('searchbox', { name: 'Search traces' }).fill('ORDERS');
    await expect(rows(page)).toHaveText([/GET \/orders/, /POST \/orders/]);

    await page.getByRole('button', { name: 'Only with hints' }).click();
    await expect(page.getByRole('button', { name: 'Only with hints' })).toHaveAttribute('aria-pressed', 'true');
    await expect(rows(page)).toHaveText([/GET \/orders/, /POST \/orders/]);
    await page.getByRole('searchbox', { name: 'Search traces' }).fill('customers');
    await expect(page.getByText('No trace matches the filter.')).toBeVisible();

    await page.getByRole('searchbox', { name: 'Search traces' }).fill('');
    await page.getByRole('combobox', { name: 'Kind', exact: true }).selectOption({ label: 'All kinds' });
    await expect(rows(page)).toHaveText([/GET \/orders/, /SendInvoice/, /POST \/orders/]);
});

test('a chosen trace is shown next to the history', async ({ page }) => {
    await show(page);
    await expect(page.getByText('Choose a trace from the history.')).toBeVisible();

    await rows(page).nth(2).click();

    await expect(rows(page).nth(2)).toHaveAttribute('aria-current', 'true');
    await expect(page.getByRole('heading', { level: 2 })).toHaveText('POST /orders');
    await expect(page.getByRole('region', { name: 'POST /orders' })).toContainText('Status 422');
    // A narrow window has no back button to show next to the history.
    await expect(page.getByRole('button', { name: 'Back to the history' })).toBeHidden();
});

test('a narrow panel shows the history or one trace, and goes back', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await show(page);

    await rows(page).first().click();
    await expect(page.getByRole('heading', { level: 2 })).toHaveText('GET /orders');
    await expect(rows(page).first()).toBeHidden();

    await page.getByRole('button', { name: 'Back to the history' }).click();
    await expect(rows(page).first()).toBeVisible();
    await expect(page.getByRole('heading', { level: 2 })).toBeHidden();
});

test('clearing asks first, then sends the CSRF token with the request', async ({ page, context }) => {
    await context.addCookies([{ name: 'XSRF-TOKEN', value: 'token%2Bwith%3Dsigns', url: ORIGIN }]);
    const api = await show(page);
    const clear = page.getByRole('button', { name: 'Clear history' });

    await clear.click();
    const dialog = page.getByRole('alertdialog', { name: 'Clear the history?' });
    await expect(dialog).toBeVisible();
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(rows(page)).toHaveCount(5);
    expect(api.deletes).toEqual([]);

    await clear.click();
    // Escape closes the dialog, not the panel.
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
    await clear.click();
    await dialog.getByRole('button', { name: 'Clear' }).click();

    await expect(page.getByText('No trace yet')).toBeVisible();
    expect(api.deletes).toHaveLength(1);
    expect(api.deletes[0]?.['x-xsrf-token']).toBe('token+with=signs');
    await expect(clear).toBeDisabled();
});

test('clearing that fails says so, not that the history didn’t load, and tries again', async ({ page }) => {
    const api = await show(page);
    api.notClearing = true;

    await page.getByRole('button', { name: 'Clear history' }).click();
    await page.getByRole('alertdialog').getByRole('button', { name: 'Clear' }).click();

    const notCleared = page.getByRole('alert').filter({ hasText: 'The history couldn’t be cleared.' });
    await expect(notCleared).toBeVisible();
    await expect(page.getByText('The history couldn’t be loaded.')).toHaveCount(0);
    await expect(rows(page)).toHaveCount(5);
    // Looking again leaves it there; clearing again ends it.
    await page.getByRole('button', { name: 'Refresh' }).click();
    await expect(notCleared).toBeVisible();
    api.notClearing = false;
    await notCleared.getByRole('button', { name: 'Try again' }).click();
    await expect(notCleared).toBeHidden();
    await expect(page.getByText('No trace yet')).toBeVisible();
});

test('whom the developer tools no longer let in is told so, and where to log in', async ({ page }) => {
    const api = await show(page);
    await expect(rows(page)).toHaveCount(5);

    api.denied = true;
    await page.getByRole('button', { name: 'Refresh' }).click();

    await expect(page.getByText('No access any more')).toBeVisible();
    await expect(page.getByText('This browser no longer has access to the developer tools.')).toBeVisible();
    await expect(page.getByText('If its login expired, you can log in again with the key.')).toBeVisible();
    await expect(rows(page)).toHaveCount(0);
    const login = page.getByRole('link', { name: 'Log in' });
    await expect(login).toHaveAttribute('href', '/_devtools/login');
    await expect(login).toHaveAttribute('target', '_top');
});

test('kein Zugang mehr, auf Deutsch', async ({ page }) => {
    const api = history();
    api.denied = true;
    await show(page, api, 'de');

    await expect(page.getByText('Kein Zugang mehr')).toBeVisible();
    await expect(page.getByText('Dieser Browser hat keinen Zugang mehr zu den Entwicklerwerkzeugen.')).toBeVisible();
    await expect(
        page.getByText('Ist die Anmeldung abgelaufen, kannst du dich mit dem Schlüssel neu anmelden.'),
    ).toBeVisible();
    await expect(page.getByRole('link', { name: 'Anmelden' })).toBeVisible();
});

test('without a key there is no login page to point to', async ({ page }) => {
    const api = history();
    api.denied = true;
    api.login = false;
    await show(page, api);

    await expect(page.getByText('This browser no longer has access to the developer tools.')).toBeVisible();
    await expect(page.getByText('with the key')).toHaveCount(0);
    await expect(page.getByRole('link')).toHaveCount(0);
});

test('a history that fails to load says so and tries again', async ({ page }) => {
    const api = history(structuredClone(TRACES));
    api.failing = true;
    await show(page, api);

    await expect(page.getByText('The history couldn’t be loaded.')).toBeVisible();
    api.failing = false;
    await page.getByRole('button', { name: 'Try again' }).click();

    await expect(page.getByText('The history couldn’t be loaded.')).toBeHidden();
    await expect(rows(page)).toHaveCount(5);
});

test('an open panel looks again every five seconds', async ({ page }) => {
    await page.clock.install();
    const api = await show(page);
    await expect(rows(page)).toHaveCount(5);
    const asked = api.asked;

    api.traces.unshift(listed('a6', { name: 'GET /new' }));
    await page.clock.fastForward(5_000);

    await expect(rows(page).first()).toHaveText(/GET \/new/);
    expect(api.asked).toBe(asked + 1);
});

test('the history speaks German', async ({ page }) => {
    await show(page, undefined, 'de');

    await expect(page.getByRole('list', { name: 'Verlauf' }).getByRole('button')).toHaveCount(5);
    await expect(page.getByRole('combobox', { name: 'Art', exact: true })).toBeVisible();
    await expect(page.getByRole('searchbox', { name: 'Traces durchsuchen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Nur mit Hinweisen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Verlauf leeren' })).toBeVisible();
    const orders = page.getByRole('list', { name: 'Verlauf' }).getByRole('button').first();
    await expect(orders).toContainText('Anfrage:');
    await expect(orders).toContainText('12,5 ms');
    await expect(orders).toContainText('7 Abfragen');
    await expect(orders).toContainText('1 Abfrage mehrfach ausgeführt');
});

test('an application page where the list should be means no access, too', async ({ page }) => {
    await show(page);
    await expect(rows(page)).toHaveCount(5);
    // Whom the developer tools don't let in gets what an unknown path gets: here, the application's page.
    await page.route(/\/_devtools\/api\/traces\?/, (route) =>
        route.fulfill({ body: '<!DOCTYPE html><p>Home</p>', contentType: 'text/html' }),
    );

    await page.getByRole('button', { name: 'Refresh' }).click();

    await expect(page.getByText('No access any more')).toBeVisible();
});

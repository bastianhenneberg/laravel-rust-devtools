import { expect, test } from '@playwright/test';
import { ORIGIN, servePanel, violations } from './fixture';

test.beforeEach(async ({ page }) => {
    await servePanel(page);
});

test('the panel runs under its own policy without a violation', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));

    await page.goto(`${ORIGIN}/_devtools`);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    // Switching settings restyles the panel; it, too, needs nothing the policy forbids.
    await page.getByRole('radio', { name: 'Dark', exact: true }).click();
    await page.getByRole('radio', { name: 'Deutsch', exact: true }).click();

    expect(await violations(page)).toEqual([]);
    expect(errors).toEqual([]);
});

test('the panel speaks the language the page asks for, else the browser’s', async ({ browser }) => {
    for (const [locale, query, heading, lang] of [
        ['en-US', '', 'Developer tools', 'en'],
        ['de-DE', '', 'Entwicklerwerkzeuge', 'de'],
        ['en-US', '?lang=de', 'Entwicklerwerkzeuge', 'de'],
        ['de-DE', '?lang=en', 'Developer tools', 'en'],
    ] as const) {
        const page = await browser.newPage({ locale });
        await servePanel(page);
        await page.goto(`${ORIGIN}/_devtools${query}`);
        await expect(page.getByRole('heading', { level: 1 })).toHaveAccessibleName(heading);
        await expect(page.locator('html')).toHaveAttribute('lang', lang);
        await page.close();
    }
});

test('a chosen language stays, and every label follows it', async ({ page }) => {
    await page.goto(`${ORIGIN}/_devtools?lang=en`);
    await expect(page.getByRole('radiogroup', { name: 'Appearance' })).toBeVisible();
    await page.getByRole('radio', { name: 'Deutsch', exact: true }).click();

    await expect(page.getByRole('heading', { level: 1 })).toHaveAccessibleName('Entwicklerwerkzeuge');
    await expect(page.getByRole('radiogroup', { name: 'Darstellung' })).toBeVisible();
    await expect(page.getByRole('radiogroup', { name: 'Sprache' })).toBeVisible();
    for (const name of ['System', 'Hell', 'Dunkel']) {
        await expect(page.getByRole('radio', { name, exact: true })).toBeVisible();
    }
    await expect(page.getByText('Noch kein Trace')).toBeVisible();

    // The choice beats what the page asks for, once made.
    await page.goto(`${ORIGIN}/_devtools?lang=en`);
    await expect(page.getByRole('heading', { level: 1 })).toHaveAccessibleName('Entwicklerwerkzeuge');
    await expect(page.getByRole('radio', { name: 'Deutsch', exact: true })).toHaveAttribute('aria-checked', 'true');
});

test('the panel follows the system’s scheme until told otherwise, and keeps what it was told', async ({ page }) => {
    const html = page.locator('html');
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.goto(`${ORIGIN}/_devtools?lang=en`);
    await expect(html).toHaveClass(/\bdark\b/);
    await page.emulateMedia({ colorScheme: 'light' });
    await expect(html).not.toHaveClass(/\bdark\b/);

    await page.getByRole('radio', { name: 'Dark', exact: true }).click();
    await expect(html).toHaveClass(/\bdark\b/);
    await page.reload();
    await expect(html).toHaveClass(/\bdark\b/);
    await expect(page.getByRole('radio', { name: 'Dark', exact: true })).toHaveAttribute('aria-checked', 'true');

    await page.getByRole('radio', { name: 'Light', exact: true }).click();
    await page.emulateMedia({ colorScheme: 'dark' });
    await expect(html).not.toHaveClass(/\bdark\b/);
});

test('settings the browser can’t keep fall back to the defaults', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('laravel-rust-devtools:panel', '{"lang":"fr","theme":7'));
    await page.goto(`${ORIGIN}/_devtools?lang=en`);
    await expect(page.getByRole('heading', { level: 1 })).toHaveAccessibleName('Developer tools');
    await expect(page.getByRole('radio', { name: 'System', exact: true })).toHaveAttribute('aria-checked', 'true');
});

test('the policy refuses markup from text, as a second wall behind the panel’s own code', async ({ page }) => {
    await page.goto(`${ORIGIN}/_devtools`);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();

    const refused = await page.evaluate(() =>
        [
            () => {
                document.body.insertAdjacentHTML('beforeend', '<img src=x>');
            },
            () => {
                new DOMParser().parseFromString('<img src=x>', 'text/html');
            },
            () => {
                document.createElement('div').innerHTML = '<img src=x>';
            },
        ].map((sink) => {
            try {
                sink();
                return 'allowed';
            } catch (error) {
                return error instanceof TypeError ? 'refused' : String(error);
            }
        }),
    );

    expect(refused).toEqual(['refused', 'refused', 'refused']);
});

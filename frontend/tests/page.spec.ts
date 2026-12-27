import { expect, test } from '@playwright/test';
import { html, ORIGIN, pill, serve } from './fixture';

// What the page may do that the launcher must not get in the way of, or be broken by.

const TRACES = { page: { name: 'GET /orders', duration_us: 84_000 } };

test('a policy without inline styles still styles the pill', async ({ page }) => {
    await serve(page, {
        pages: { '/orders': html('<h1>Orders</h1>') },
        traces: TRACES,
        headers: { 'content-security-policy': "default-src 'self'; style-src 'self'" },
    });
    await page.goto(`${ORIGIN}/orders`);

    await expect(pill(page)).toContainText('84');
    await expect(pill(page)).toHaveCSS('position', 'fixed');
    await expect(pill(page)).toHaveCSS('border-radius', '8px 0px 0px 8px');
});

test("under a policy with a nonce, the launcher runs with the page's nonce", async ({ page }) => {
    await serve(page, {
        pages: { '/orders': html('<h1>Orders</h1>', { nonce: 'r4nd0m' }) },
        traces: TRACES,
        headers: {
            'content-security-policy':
                "default-src 'self'; script-src 'nonce-r4nd0m' 'strict-dynamic'; style-src 'self'",
        },
    });
    await page.goto(`${ORIGIN}/orders`);

    await expect(pill(page)).toContainText('84');
    await expect(pill(page)).toHaveCSS('position', 'fixed');
});

test("typing in the page's fields is the page's, Shift+Alt+D included", async ({ page }) => {
    const fields = `<input id="input"><textarea id="textarea"></textarea>
        <select id="select"><option>a</option></select><div id="editable" contenteditable>text</div>
        <div id="host"></div>
        <script>document.getElementById('host').attachShadow({ mode: 'open' }).innerHTML = '<input id="inner">';</script>`;
    await serve(page, { pages: { '/orders': html(fields) }, traces: TRACES });
    await page.goto(`${ORIGIN}/orders`);
    await expect(pill(page)).toBeVisible();
    // Listens after the launcher, so it sees what the launcher did to the key.
    await page.evaluate(() => {
        window.addEventListener('keydown', (event) => {
            (window as unknown as { prevented: boolean }).prevented = event.defaultPrevented;
        });
    });

    for (const field of ['#input', '#textarea', '#select', '#editable', '#host >> #inner']) {
        await page.locator(field).focus();
        await page.keyboard.press('Shift+Alt+KeyD');
        await expect(pill(page), field).toBeVisible();
        expect(await page.evaluate(() => (window as unknown as { prevented: boolean }).prevented), field).toBe(false);
    }

    // Outside the fields, the shortcut is the pill's.
    await page.evaluate(() => {
        const active = document.activeElement;
        ((active?.shadowRoot?.activeElement ?? active) as HTMLElement | null)?.blur();
    });
    await page.keyboard.press('Shift+Alt+KeyD');
    await expect(pill(page)).toBeHidden();
});

test('the pill stays off paper', async ({ page }) => {
    await serve(page, { pages: { '/orders': html('<h1>Orders</h1>') }, traces: TRACES });
    await page.goto(`${ORIGIN}/orders`);
    await expect(pill(page)).toContainText('84');

    await page.emulateMedia({ media: 'print' });
    await expect(pill(page)).toBeHidden();
    await page.emulateMedia({ media: 'screen' });
    await expect(pill(page)).toBeVisible();
});

for (const [what, answer] of [
    ['a page instead of a trace', '<!DOCTYPE html><html><body>App</body></html>'],
    ['a trace of another shape', '{"id": "page"}'],
] as const) {
    test(`${what} costs the page no error`, async ({ page }) => {
        const errors: string[] = [];
        page.on('pageerror', (error) => errors.push(error.message));
        await serve(page, { pages: { '/orders': html('<h1>Orders</h1>') }, traces: { page: answer } });
        const answered = page.waitForResponse(/\/summary$/);
        await page.goto(`${ORIGIN}/orders`);
        await expect(pill(page)).toContainText('/orders');
        await (await answered).finished();
        // The launcher asked once and gave up. An error thrown now comes after any of the launcher's, so it is the
        // only one, and shows that the page's errors arrive here.
        await page.evaluate(() =>
            setTimeout(() => {
                throw new Error('the last one');
            }),
        );

        await expect.poll(() => errors).toEqual(['the last one']);
    });
}

test('a trace not written yet leaves no error in the console', async ({ page }) => {
    const errors: string[] = [];
    page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));
    const { asked } = await serve(page, { pages: { '/orders': html('<h1>Orders</h1>') } });
    await page.goto(`${ORIGIN}/orders`);

    await expect.poll(() => asked.length, { timeout: 5_000 }).toBe(7);
    expect(errors).toEqual([]);
});

test('once the developer tools are closed, the pill asks no more', async ({ page }) => {
    const errors: string[] = [];
    page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));
    const { asked } = await serve(page, { pages: { '/orders': html('<h1>Orders</h1>') }, traces: { page: 404 } });
    await page.goto(`${ORIGIN}/orders`);

    await expect.poll(() => errors.length).toBe(1);
    // Longer than the pauses before the next looks.
    await page.waitForTimeout(500);
    expect(asked).toEqual(['page']);
});

test("the page's fetch still looks like fetch", async ({ page }) => {
    await serve(page, { pages: { '/orders': html('<h1>Orders</h1>') }, traces: TRACES });
    await page.goto(`${ORIGIN}/orders`);
    await expect(pill(page)).toBeVisible();

    expect(await page.evaluate(() => [window.fetch.name, window.fetch.length])).toEqual(['fetch', 1]);
});

import { expect, test, type Page } from '@playwright/test';
import { history, html, keep, listed, ORIGIN, pill, serve, type History } from './fixture';

const PAGE = 'f'.repeat(32);
const LATER = 'e'.repeat(32);
const HOST_STYLES =
    '<style>iframe { border: 9px solid red !important; height: 3px !important; } ' +
    'div { display: none !important; } body { margin: 0; background: rgb(1, 2, 3); }</style>';

const part = (page: Page, name: string) => pill(page).locator(`.${name}`);
const box = (page: Page) => page.locator('laravel-rust-devtools .panel');
const frame = (page: Page) => page.frameLocator('laravel-rust-devtools iframe');

async function visit(page: Page, options: { lang?: string; head?: string; api?: History } = {}) {
    const { lang = 'en', head = '' } = options;
    const api = options.api ?? history([listed(PAGE, { name: 'GET /orders' }), listed('b1', { name: 'GET /older' })]);
    await serve(page, {
        pages: {
            '/orders': html('<main><h1>Orders</h1></main>', { lang, head, trace: PAGE }),
        },
        traces: { [PAGE]: { name: 'GET /orders' }, [LATER]: { name: 'GET /api/later' } },
        endpoints: { '/api/later': { trace: LATER } },
        history: api,
    });
    await page.goto(`${ORIGIN}/orders`);
    await expect(part(page, 'duration')).toHaveText('84 ms');

    return api;
}

test('the logo opens the panel, docked above the pill, and closes it again', async ({ page }) => {
    await keep(page, 'bottom');
    await visit(page);
    const logo = part(page, 'logo');
    // A page the panel never opens on loads nothing of it.
    await expect(page.locator('laravel-rust-devtools iframe')).toHaveCount(0);

    await logo.click();

    await expect(box(page)).toBeVisible();
    await expect(logo).toHaveAttribute('aria-expanded', 'true');
    await expect(logo).toHaveAttribute('aria-label', 'Close the developer tools');
    await expect(page.locator('laravel-rust-devtools iframe')).toHaveAttribute('src', '/_devtools?lang=en');
    await expect(page.locator('laravel-rust-devtools iframe')).toHaveAttribute('title', 'Developer tools');
    await expect(frame(page).getByRole('heading', { level: 1 })).toHaveAccessibleName('Developer tools');
    const panel = await box(page).boundingBox();
    const bar = await pill(page).boundingBox();
    expect(Math.round(panel?.height ?? 0)).toBe(405);
    expect((panel?.y ?? 0) + (panel?.height ?? 0)).toBeLessThan(bar?.y ?? 0);

    await logo.click();
    await expect(box(page)).toBeHidden();
    await expect(logo).toHaveAttribute('aria-expanded', 'false');
});

test('Escape, the panel’s own button and the shortcut close it', async ({ page }) => {
    await visit(page);
    const logo = part(page, 'logo');

    await logo.click();
    await expect(frame(page).getByRole('heading', { level: 1 })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(box(page)).toBeHidden();
    await expect(logo).toBeFocused();

    // Escape inside the panel's frame; in its search field, it clears the search.
    await logo.click();
    const search = frame(page).getByRole('searchbox');
    await search.fill('orders');
    await page.keyboard.press('Escape');
    await expect(search).toHaveValue('');
    await expect(box(page)).toBeVisible();
    await frame(page).getByRole('heading', { level: 1 }).click();
    await page.keyboard.press('Escape');
    await expect(box(page)).toBeHidden();

    await logo.click();
    await frame(page).getByRole('button', { name: 'Close' }).click();
    await expect(box(page)).toBeHidden();

    // The shortcut is the page's: in the panel's frame, the panel's keys apply.
    await logo.click();
    await page.getByRole('heading', { name: 'Orders' }).click();
    await page.keyboard.press('Shift+Alt+KeyD');
    await expect(box(page)).toBeHidden();
    await expect(pill(page)).toBeHidden();
});

test('the panel shows the pill’s trace, and follows it to the next', async ({ page }) => {
    const api = await visit(page);
    await part(page, 'logo').click();
    const list = frame(page).getByRole('list', { name: 'History' });

    await expect(list.getByRole('button', { name: /GET \/orders/ })).toHaveAttribute('aria-current', 'true');
    await expect(frame(page).getByRole('heading', { level: 2 })).toHaveText('GET /orders');

    // A trace chosen in the list stays chosen until the page's next response.
    await list.getByRole('button', { name: /GET \/older/ }).click();
    await expect(frame(page).getByRole('heading', { level: 2 })).toHaveText('GET /older');

    api.traces.unshift(listed(LATER, { name: 'GET /api/later' }));
    await page.evaluate(() => fetch('/api/later'));
    // Looked for at once, without waiting for the five seconds.
    await expect(list.getByRole('button', { name: /GET \/api\/later/ })).toHaveAttribute('aria-current', 'true', {
        timeout: 2_000,
    });
    await expect(frame(page).getByRole('heading', { level: 2 })).toHaveText('GET /api/later');
});

test('a closed panel stops looking', async ({ page }) => {
    await page.clock.install();
    const api = await visit(page);
    await part(page, 'logo').click();
    await expect(frame(page).getByRole('list', { name: 'History' }).getByRole('button')).toHaveCount(2);
    await part(page, 'logo').click();
    await expect(box(page)).toBeHidden();
    // The panel hears of it by a message, which the browser delivers before one posted later.
    const panel = page.frames().find((candidate) => candidate.url().includes('/_devtools?'));
    await panel?.evaluate(
        () =>
            new Promise((heard) => {
                window.addEventListener('message', heard, { once: true });
                window.postMessage(null, location.origin);
            }),
    );
    const asked = api.asked;

    await page.clock.fastForward(20_000);
    // A request it sent reaches the test's API before one sent later.
    const answered = await panel?.evaluate(async () => (await fetch('/noop.js')).ok);

    expect(answered).toBe(true);
    expect(api.asked).toBe(asked);
    await part(page, 'logo').click();
    await expect.poll(() => api.asked).toBe(asked + 1);
});

test('the panel’s edge moves with the pointer and the keys, and its height stays', async ({ page }) => {
    await visit(page);
    await part(page, 'logo').click();
    const grip = page.locator('laravel-rust-devtools .grip');
    await expect(grip).toHaveAccessibleName('Height of the developer tools: drag, or use the arrow keys');
    const before = await box(page).boundingBox();

    const handle = await grip.boundingBox();
    await page.mouse.move((handle?.x ?? 0) + 100, (handle?.y ?? 0) + 5);
    await page.mouse.down();
    await page.mouse.move((handle?.x ?? 0) + 100, (handle?.y ?? 0) - 195, { steps: 6 });
    await page.mouse.up();
    const dragged = await box(page).boundingBox();
    expect(Math.round(dragged?.height ?? 0)).toBe(Math.round((before?.height ?? 0) + 200));
    // The pill keeps its place below the panel.
    expect((dragged?.y ?? 0) + (dragged?.height ?? 0)).toBe((before?.y ?? 0) + (before?.height ?? 0));

    await grip.focus();
    await page.keyboard.press('ArrowDown');
    const pressed = await box(page).boundingBox();
    expect(Math.round(pressed?.height ?? 0)).toBe(Math.round((dragged?.height ?? 0) - 40));
    await expect(grip).toHaveAttribute('aria-valuenow', String(Math.round(((pressed?.height ?? 0) / 900) * 100)));

    await page.reload();
    await part(page, 'logo').click();
    const kept = await box(page).boundingBox();
    expect(Math.round(kept?.height ?? 0)).toBe(Math.round(pressed?.height ?? 0));
});

test('on a narrow screen the panel fills the window, over the pill', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await visit(page);
    await part(page, 'logo').click();

    await expect(box(page)).toHaveClass(/full/);
    expect(await box(page).boundingBox()).toEqual({ x: 0, y: 0, width: 390, height: 844 });
    await expect(pill(page)).toBeHidden();
    await expect(page.locator('laravel-rust-devtools .grip')).toBeHidden();

    await frame(page).getByRole('button', { name: 'Close' }).click();
    await expect(box(page)).toBeHidden();
    await expect(pill(page)).toBeVisible();
});

test('the open panel leaves the page’s styles and elements alone, and theirs don’t reach it', async ({ page }) => {
    await visit(page, { head: HOST_STYLES });
    const looks = () =>
        page.evaluate(() => ({
            body: getComputedStyle(document.body).backgroundColor,
            heading: getComputedStyle(document.querySelector('h1') as Element).fontSize,
            sheets: document.styleSheets.length,
            elements: document.querySelectorAll('*').length,
            frames: document.querySelectorAll('iframe').length,
        }));
    const before = await looks();

    await part(page, 'logo').click();
    await expect(frame(page).getByRole('heading', { level: 1 })).toBeVisible();

    expect(await looks()).toEqual(before);
    const panel = await page.locator('laravel-rust-devtools iframe').boundingBox();
    expect(panel?.height ?? 0).toBeGreaterThan(300);
    await expect(page.locator('laravel-rust-devtools iframe')).toHaveCSS('border-top-width', '0px');
});

test('launcher and panel take messages only from each other, on their own origin', async ({ page }) => {
    await visit(page);
    const close = { source: 'laravel-rust-devtools', type: 'close' };
    const trace = { source: 'laravel-rust-devtools', type: 'trace', id: 'b1'.padStart(32, '0') };
    // A frame of another origin tells the launcher to close.
    await page.route('http://other.test/**', (route) =>
        route.fulfill({
            contentType: 'text/html',
            body: `<script>parent.postMessage(${JSON.stringify(close)}, '*'); parent.postMessage('sent', '*');</script>`,
        }),
    );
    // A frame of the same origin, but not the panel's page, tells the panel to show another trace.
    await page.route(`${ORIGIN}/sibling`, (route) =>
        route.fulfill({
            contentType: 'text/html',
            body: `<script>
                const host = parent.document.querySelector('laravel-rust-devtools').shadowRoot;
                host.querySelector('iframe').contentWindow.postMessage(${JSON.stringify(trace)}, '*');
                parent.postMessage(${JSON.stringify(close)}, '*');
                parent.postMessage('sent', '*');
            </script>`,
        }),
    );
    await part(page, 'logo').click();
    await expect(frame(page).getByRole('heading', { level: 2 })).toHaveText('GET /orders');

    // The page itself is no panel either.
    await page.evaluate((message) => window.postMessage(message, '*'), close);
    for (const source of ['http://other.test/', '/sibling']) {
        const sent = page.evaluate(
            (url) =>
                new Promise((resolve) => {
                    addEventListener('message', (event) => event.data === 'sent' && resolve(true));
                    const other = document.createElement('iframe');
                    other.src = url;
                    document.body.append(other);
                }),
            source,
        );
        expect(await sent).toBe(true);
    }
    // What the frames sent was delivered, and ignored: a message after it still arrives.
    await frame(page).getByRole('heading', { level: 1 }).waitFor();

    await expect(box(page)).toBeVisible();
    await expect(frame(page).getByRole('heading', { level: 2 })).toHaveText('GET /orders');
    await expect(
        frame(page)
            .getByRole('list', { name: 'History' })
            .getByRole('button', { name: /GET \/orders/ }),
    ).toHaveAttribute('aria-current', 'true');
});

test('the panel speaks the page’s language when it opens', async ({ page }) => {
    await visit(page, { lang: 'de' });
    await part(page, 'logo').click();

    await expect(page.locator('laravel-rust-devtools iframe')).toHaveAttribute('src', '/_devtools?lang=de');
    await expect(page.locator('laravel-rust-devtools iframe')).toHaveAttribute('title', 'Entwicklerwerkzeuge');
    await expect(frame(page).getByRole('heading', { level: 1 })).toHaveAccessibleName('Entwicklerwerkzeuge');
    await expect(frame(page).getByRole('button', { name: 'Schließen' })).toBeVisible();
    await expect(page.locator('laravel-rust-devtools .grip')).toHaveAccessibleName(
        'Höhe der Entwicklerwerkzeuge: ziehen oder Pfeiltasten',
    );
});

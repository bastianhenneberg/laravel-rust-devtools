import { expect, test, type Page } from '@playwright/test';
import { html, keep, ORIGIN, pill, PLACE, serve } from './fixture';

const part = (page: Page, name: string) => pill(page).locator(`.${name}`);

async function open(page: Page, lang = 'en') {
    const served = await serve(page, {
        pages: { '/orders': html('<main><h1>Orders</h1></main>', { lang }) },
        traces: {
            page: { name: 'GET /orders', queries: ['select a', 'select a', 'select b'], logs: ['warn', 'info'] },
            one: { name: 'GET /api/one', status: 201, duration_us: 1_500 },
            two: { name: 'POST /api/two', status: 500, failed: true },
            // What the server named and answered can differ from what the browser saw, as behind a proxy.
            moved: { name: 'GET /elsewhere', status: 500 },
            quick: { name: 'GET /api/quick', duration_us: 40 },
            visit: { name: 'GET /customers', status: 200, queries: ['select c'] },
        },
        endpoints: {
            '/api/one': { trace: 'one', status: 201 },
            '/api/two': { trace: 'two', status: 500 },
            '/customers': { trace: 'visit' },
            '/api/late': { trace: 'late' },
            '/api/moved': { trace: 'moved', status: 200 },
            '/api/quick': { trace: 'quick' },
            '/_devtools/api/traces': { trace: 'own' },
        },
    });
    await page.goto(`${ORIGIN}/orders`);
    await expect(part(page, 'duration')).toHaveText('84 ms');

    return served;
}

test('the pill shows the page with what its trace measured', async ({ page }) => {
    await open(page);

    await expect(part(page, 'method')).toHaveText('GET');
    await expect(part(page, 'path')).toHaveText('/orders');
    await expect(part(page, 'status')).toHaveText('200');
    await expect(part(page, 'status')).toHaveClass(/s2/);
    await expect(part(page, 'queries')).toHaveText('3');
    await expect(part(page, 'queries')).toHaveAttribute('aria-label', '3 queries');
    // A query that ran twice and a warning.
    await expect(part(page, 'hints')).toHaveText('2');
    await expect(part(page, 'hints')).toHaveAttribute(
        'title',
        '1 log line at Warning or above, 1 query ran more than once',
    );
    await expect(part(page, 'more')).toBeHidden();
    // Only a part that says something more than its text is an image with a name.
    await expect(part(page, 'duration')).not.toHaveAttribute('role');
    await expect(part(page, 'duration')).not.toHaveAttribute('aria-label');
});

test('a duration below a tenth of a millisecond reads in microseconds, as in the panel', async ({ page }) => {
    await open(page);

    await page.evaluate(() => fetch('/api/quick'));
    await expect(part(page, 'duration')).toHaveText('40 µs');
});

test('the trace adds what the browser didn’t see, not what it saw', async ({ page }) => {
    await open(page);

    await page.evaluate(() => fetch('/api/moved', { method: 'PUT' }));
    await expect(part(page, 'hints')).toHaveAttribute('title', 'Server error');
    await expect(part(page, 'method')).toHaveText('PUT');
    await expect(part(page, 'path')).toHaveText('/api/moved');
    await expect(part(page, 'status')).toHaveText('200');
});

test('the pill follows fetch, XMLHttpRequest and Inertia', async ({ page }) => {
    const { asked } = await open(page);

    await page.evaluate(() => fetch('/api/one'));
    await expect(part(page, 'path')).toHaveText('/api/one');
    await expect(part(page, 'status')).toHaveText('201');
    await expect(part(page, 'duration')).toHaveText('1.5 ms');
    await expect(part(page, 'queries')).toHaveText('0');
    await expect(part(page, 'hints')).toBeHidden();
    await expect(part(page, 'more')).toHaveText('+1');

    await page.evaluate(
        () =>
            new Promise((resolve) => {
                const request = new XMLHttpRequest();
                request.open('POST', '/api/two');
                request.addEventListener('loadend', resolve);
                request.send('{}');
            }),
    );
    await expect(part(page, 'method')).toHaveText('POST');
    await expect(part(page, 'status')).toHaveText('500');
    await expect(part(page, 'status')).toHaveClass(/s5/);
    await expect(part(page, 'hints')).toHaveAttribute('title', 'Server error');
    await expect(part(page, 'hints')).toHaveClass(/bad/);
    await expect(part(page, 'more')).toHaveText('+2');
    await expect(part(page, 'more')).toHaveAttribute('aria-label', '2 more requests since the page loaded');

    // An Inertia visit: its request, then the new page, with nothing since.
    await page.evaluate(
        () =>
            new Promise((resolve) => {
                const request = new XMLHttpRequest();
                request.open('GET', '/customers');
                request.setRequestHeader('X-Inertia', 'true');
                request.addEventListener('loadend', () => {
                    document.dispatchEvent(new CustomEvent('inertia:navigate', { detail: {} }));
                    resolve(null);
                });
                request.send();
            }),
    );
    await expect(part(page, 'path')).toHaveText('/customers');
    await expect(part(page, 'queries')).toHaveText('1');
    await expect(part(page, 'more')).toBeHidden();

    // The developer tools' own requests, and other sites', aren't the page's.
    await page.route('http://elsewhere.test/**', (route) =>
        route.fulfill({ body: '{}', headers: { 'x-devtools-trace': 'elsewhere', 'access-control-allow-origin': '*' } }),
    );
    await page.evaluate(async () => {
        await fetch('/_devtools/api/traces');
        await fetch('http://elsewhere.test/api');
    });
    await expect(part(page, 'path')).toHaveText('/customers');
    await expect(part(page, 'more')).toBeHidden();
    expect(asked).toEqual(['page', 'one', 'two', 'visit']);
});

test('until its trace is in, the pill shows what the response told', async ({ page }) => {
    const { asked } = await open(page);

    await page.evaluate(() => fetch('/api/late'));
    await expect(part(page, 'path')).toHaveText('/api/late');
    await expect(part(page, 'duration')).toHaveText('12.5 ms');
    await expect(part(page, 'queries')).toHaveText('3');
    // It asks again for a while, then keeps what it has.
    await expect.poll(() => asked.filter((id) => id === 'late').length, { timeout: 5_000 }).toBe(7);
    await expect(part(page, 'duration')).toHaveText('12.5 ms');
});

test('the pill can be dragged to an edge, where it stays', async ({ page }) => {
    await keep(page, 'bottom');
    await open(page);
    const box = await pill(page).boundingBox();
    if (!box) {
        throw new Error('no pill');
    }
    // From the bottom's middle to the left edge, in its middle.
    await page.mouse.move(box.x + 30, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(60, 470, { steps: 8 });
    await page.mouse.up();
    await expect(pill(page)).toHaveClass(/left/);
    await expect(pill(page)).toHaveClass(/vertical/);
    // On a side it lies on the edge itself, as a tab once it rests.
    const left = await pill(page).boundingBox();
    expect(left?.x).toBe(0);
    expect(Math.round((left?.y ?? 0) + (left?.height ?? 0) / 2)).toBe(450);
    // The drag isn't a click on the logo, which would open the panel.
    await expect(part(page, 'logo')).toHaveAttribute('aria-expanded', 'false');

    await page.reload();
    await expect(pill(page)).toHaveClass(/left/);

    // Near the top's middle, it snaps to it. The pointer unfolds the tab first.
    await pill(page).hover();
    await expect(pill(page)).not.toHaveClass(/folded/);
    const now = await pill(page).boundingBox();
    await page.mouse.move((now?.x ?? 0) + (now?.width ?? 0) / 2, (now?.y ?? 0) + (now?.height ?? 0) / 2);
    await page.mouse.down();
    await page.mouse.move(760, 20, { steps: 8 });
    await page.mouse.up();
    await expect(pill(page)).toHaveClass(/top/);
    const top = await pill(page).boundingBox();
    expect(Math.round((top?.x ?? 0) + (top?.width ?? 0) / 2)).toBe(720);
    expect(top?.y).toBe(12);
});

test('the keyboard collapses, moves and hides the pill', async ({ page }) => {
    await keep(page, 'bottom');
    await open(page);
    const logo = part(page, 'logo');
    const fold = part(page, 'fold');

    await fold.focus();
    await page.keyboard.press('Enter');
    await expect(fold).toHaveAttribute('aria-expanded', 'false');
    await expect(fold).toHaveAttribute('aria-label', 'Expand the developer tools');
    await expect(part(page, 'path')).toBeHidden();
    await expect(logo).toBeVisible();
    await page.keyboard.press('Space');
    await expect(fold).toHaveAttribute('aria-expanded', 'true');
    await expect(fold).toHaveAttribute('aria-label', 'Collapse the developer tools');

    await logo.focus();
    await page.keyboard.press('ArrowRight');
    await expect(pill(page)).toHaveClass(/right/);
    await page.keyboard.press('ArrowDown');
    await expect(pill(page)).toHaveClass(/bottom/);

    await page.keyboard.press('Shift+Alt+KeyD');
    await expect(pill(page)).toBeHidden();
    await page.reload();
    await expect(pill(page)).toBeHidden();
    await page.keyboard.press('Shift+Alt+KeyD');
    await expect(pill(page)).toBeVisible();
});

/** How far `name` keeps from each side of the pill, in pixels. */
const insets = (page: Page, name: string) =>
    part(page, name).evaluate((button) => {
        const outer = button.parentElement!.getBoundingClientRect();
        const inner = button.getBoundingClientRect();
        return {
            top: inner.top - outer.top,
            right: outer.right - inner.right,
            bottom: outer.bottom - inner.bottom,
            left: inner.left - outer.left,
        };
    });

for (const edge of ['bottom', 'right'] as const) {
    test(`collapsed on the ${edge} edge, the logo and the fold each sit in the middle of one end`, async ({ page }) => {
        await keep(page, edge, true);
        await open(page);
        // On a side the pill rests folded; the pointer unfolds it.
        await pill(page).hover();
        await expect(pill(page)).not.toHaveClass(/folded/);

        const logo = await insets(page, 'logo');
        const fold = await insets(page, 'fold');
        const [start, end] = edge === 'bottom' ? (['left', 'right'] as const) : (['top', 'bottom'] as const);
        const [side, otherSide] = edge === 'bottom' ? (['top', 'bottom'] as const) : (['left', 'right'] as const);
        expect(logo[start]).toBe(logo[side]);
        expect(fold[end]).toBe(fold[side]);
        for (const button of [logo, fold]) {
            expect(button[side]).toBe(button[otherSide]);
        }
    });
}

test('without the pointer, the pill rests smaller and paler', async ({ page }) => {
    await keep(page, 'bottom');
    await page.clock.install();
    await open(page);

    await page.clock.fastForward(4_000);
    await expect(pill(page)).not.toHaveClass(/resting/);
    await page.clock.fastForward(2_000);
    await expect(pill(page)).toHaveClass(/resting/);
    await pill(page).hover();
    await expect(pill(page)).not.toHaveClass(/resting/);
});

/** How far the pill's lower edge is from the window's, as the eye sees it, scaled while it rests. */
const gapBelow = (page: Page) => pill(page).evaluate((element) => innerHeight - element.getBoundingClientRect().bottom);

test('the pill keeps clear of the lower edge, with and without the pointer', async ({ browser }) => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();
    await keep(page, 'bottom');
    await page.clock.install();
    await open(page);
    await page.mouse.move(0, 0);

    const awake = await gapBelow(page);
    expect(awake).toBeGreaterThanOrEqual(12);
    await page.clock.fastForward(6_000);
    await expect(pill(page)).toHaveClass(/resting/);
    // The pill shrinks over a quarter second, in the browser's own time.
    await expect.poll(() => pill(page).evaluate((element) => element.getAnimations().length)).toBe(0);
    expect(await gapBelow(page)).toBeCloseTo(awake, 0);
    await page.screenshot({ path: 'test-results/pill-gap-desktop.png' });
    await pill(page).hover();
    await expect(pill(page)).not.toHaveClass(/resting/);
    await expect.poll(() => pill(page).evaluate((element) => element.getAnimations().length)).toBe(0);
    expect(await gapBelow(page)).toBeCloseTo(awake, 0);
    await context.close();
});

/**
 * A form as a phone shows it: fields and buttons across the whole width but the page's margin, from the
 * top of the window to its lower edge, so the pill has nowhere to go but that margin. With more `fields`
 * than the window holds, they scroll past the pill.
 */
const form = (
    fields: number,
) => `<main style="font: 16px system-ui; box-sizing: border-box; display: flex; flex-direction: column;
        gap: 16px; min-height: 100vh; margin: 0; padding: 16px 16px 0">
    <h1 style="margin: 0">New role</h1>
    ${Array.from(
        { length: fields },
        (_, i) => `<input aria-label="Field ${i + 1}" style="box-sizing: border-box; width: 100%; height: 36px">`,
    ).join('')}
    <footer style="display: flex; justify-content: flex-end; gap: 12px; margin-top: auto">
        <button type="button" style="flex: 1; height: 36px">Cancel</button>
        <button type="submit" style="flex: 1; height: 36px">Save</button>
    </footer></main>`;
const FORM = form(12);

/** The pill's box, as the eye sees it. */
const seen = (page: Page) => pill(page).evaluate((element) => element.getBoundingClientRect().toJSON() as DOMRect);

/** Which of the page's fields and buttons `box` covers. */
const covered = (page: Page, box: DOMRect) =>
    page.locator('main input, main button').evaluateAll(
        (elements, pill) =>
            elements
                .filter((element) => {
                    const own = element.getBoundingClientRect();
                    return (
                        pill.left < own.right && own.left < pill.right && pill.top < own.bottom && own.top < pill.bottom
                    );
                })
                .map((element) => element.getAttribute('aria-label') ?? element.textContent),
        box,
    );

for (const lang of ['en', 'de']) {
    for (const colorScheme of ['light', 'dark'] as const) {
        test(`on a phone, the pill rests as a tab in the page's margin, over none of its fields and buttons (${lang}, ${colorScheme})`, async ({
            browser,
        }) => {
            const context = await browser.newContext({
                viewport: { width: 390, height: 844 },
                deviceScaleFactor: 3,
                colorScheme,
            });
            const page = await context.newPage();
            await page.clock.install();
            await serve(page, {
                pages: { '/roles/create': html(FORM, { lang }) },
                traces: { page: { name: 'GET /roles/create', queries: ['select a'] } },
            });
            await page.goto(`${ORIGIN}/roles/create`);
            await expect(pill(page).locator('.duration')).not.toBeEmpty();
            await page.mouse.move(0, 0);

            // From the first moment: a page opens to be used, not to show the pill.
            await expect(pill(page)).toHaveClass(/right/);
            await expect(pill(page)).toHaveClass(/resting/);
            await expect(pill(page)).toHaveClass(/folded/);
            await expect(pill(page).locator('.fold')).toBeHidden();
            await expect.poll(() => pill(page).evaluate((element) => element.getAnimations().length)).toBe(0);
            const tab = await seen(page);
            expect(tab.right).toBe(390);
            expect(tab.width).toBeLessThanOrEqual(16);
            expect(tab.height).toBeGreaterThanOrEqual(44);
            expect(await covered(page, tab)).toEqual([]);
            await page.clock.fastForward(6_000);
            expect(await seen(page)).toEqual(tab);
            await page.screenshot({ path: `test-results/screens/rest-1170x2532-${lang}-${colorScheme}.png` });

            // Under the pointer it unfolds again, and the choice to fold it stays the browser's.
            await pill(page).hover();
            await expect(pill(page)).not.toHaveClass(/folded/);
            await expect(pill(page)).not.toHaveClass(/collapsed/);
            expect(await page.evaluate((key) => localStorage.getItem(key), PLACE)).toBeNull();
            await context.close();
        });
    }
}

for (const lang of ['en', 'de']) {
    for (const colorScheme of ['light', 'dark'] as const) {
        test(`on a wide window, the pill begins as a tab on the right side, over none of the fields that scroll past (${lang}, ${colorScheme})`, async ({
            browser,
        }) => {
            const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme });
            const page = await context.newPage();
            await page.clock.install();
            await serve(page, {
                pages: { '/users/1/edit': html(form(40), { lang }) },
                traces: { page: { name: 'GET /users/1/edit', queries: ['select a'] } },
            });
            await page.goto(`${ORIGIN}/users/1/edit`);
            await expect(pill(page).locator('.duration')).not.toBeEmpty();
            await page.mouse.move(0, 0);

            await expect(pill(page)).toHaveClass(/right/);
            await expect(pill(page)).toHaveClass(/folded/);
            await expect.poll(() => pill(page).evaluate((element) => element.getAnimations().length)).toBe(0);
            const tab = await seen(page);
            expect(tab.right).toBe(1440);
            expect(tab.width).toBeLessThanOrEqual(16);
            const height = await page.evaluate(() => document.documentElement.scrollHeight);
            expect(height).toBeGreaterThan(1800);
            for (let top = 0; top <= height; top += 150) {
                await page.evaluate((y) => scrollTo(0, y), top);
                expect(await covered(page, tab), `scrolled to ${top}`).toEqual([]);
            }
            await page.clock.fastForward(6_000);
            expect(await seen(page)).toEqual(tab);
            await page.screenshot({ path: `test-results/screens/rest-1440x900-${lang}-${colorScheme}.png` });

            // The keyboard reaches it first and unfolds it, as the pointer does.
            await page.evaluate(() => scrollTo(0, 0));
            await page.keyboard.press('Tab');
            await expect(pill(page).locator('.logo')).toBeFocused();
            await expect(pill(page)).not.toHaveClass(/folded/);
            await expect(pill(page)).toHaveClass(/vertical/);
            expect((await seen(page)).right).toBe(1440);
            await context.close();
        });
    }
}

test('the tab on the right side lies left of a scrollbar that takes room, not over it', async ({ playwright }) => {
    // Playwright hides scrollbars; a desktop browser on Windows or Linux shows them beside the page.
    const browser = await playwright.chromium.launch({ ignoreDefaultArgs: ['--hide-scrollbars'] });
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await serve(page, {
        pages: { '/users/1/edit': html(form(40)) },
        traces: { page: { name: 'GET /users/1/edit', queries: ['select a'] } },
    });
    await page.goto(`${ORIGIN}/users/1/edit`);
    await expect(pill(page)).toHaveClass(/folded/);

    const shown = await page.evaluate(() => document.documentElement.clientWidth);
    expect(shown).toBeLessThan(1440);
    expect((await seen(page)).right).toBe(shown);
    await browser.close();
});

for (const edge of ['bottom', 'top'] as const) {
    test(`on a phone, a pill the browser keeps on the ${edge} edge shows on the side, clear of the page's buttons`, async ({
        browser,
    }) => {
        const context = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 3 });
        const page = await context.newPage();
        // As a wider window or a version before the side was a phone's place left it.
        const kept = JSON.stringify({ edge, at: 0.5, collapsed: false, hidden: false });
        await page.addInitScript(([key, place]) => localStorage.setItem(key, place), [PLACE, kept] as const);
        await serve(page, {
            pages: { '/roles/create': html(FORM) },
            traces: { page: { name: 'GET /roles/create', queries: ['select a'] } },
        });
        await page.goto(`${ORIGIN}/roles/create`);
        await expect(pill(page).locator('.duration')).not.toBeEmpty();

        await expect(pill(page)).toHaveClass(/right/);
        await expect(pill(page)).toHaveClass(/vertical/);
        const shown = await seen(page);
        expect(shown.right).toBe(390);
        expect(await covered(page, shown)).toEqual([]);
        // The browser keeps the edge it was given: in a wide window the pill is there again.
        expect(await page.evaluate((key) => localStorage.getItem(key), PLACE)).toBe(kept);
        await page.setViewportSize({ width: 1440, height: 900 });
        await expect(pill(page)).toHaveClass(new RegExp(edge));
        await expect(pill(page)).not.toHaveClass(/vertical/);
        await context.close();
    });
}

test('on a phone, the pill dragged toward the lower edge lands on the nearer side', async ({ browser }) => {
    const context = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 3 });
    const page = await context.newPage();
    await serve(page, {
        pages: { '/roles/create': html(FORM) },
        traces: { page: { name: 'GET /roles/create', queries: ['select a'] } },
    });
    await page.goto(`${ORIGIN}/roles/create`);
    const box = await pill(page).boundingBox();
    if (!box) {
        throw new Error('no pill');
    }

    await page.mouse.move(box.x + box.width / 2, box.y + 10);
    await page.mouse.down();
    await page.mouse.move(100, 830, { steps: 8 });
    await page.mouse.up();

    await expect(pill(page)).toHaveClass(/left/);
    const left = await pill(page).boundingBox();
    expect(left?.x).toBe(0);
    expect(JSON.parse((await page.evaluate((key) => localStorage.getItem(key), PLACE)) ?? '{}').edge).toBe('left');
    await context.close();
});

test('on a touch screen, one tap on the resting logo opens the panel', async ({ browser }) => {
    const context = await browser.newContext({
        viewport: { width: 390, height: 844 },
        deviceScaleFactor: 3,
        isMobile: true,
        hasTouch: true,
    });
    const page = await context.newPage();
    await page.clock.install();
    await serve(page, {
        pages: { '/roles/create': html(FORM) },
        traces: { page: { name: 'GET /roles/create', queries: ['select a'] } },
    });
    await page.goto(`${ORIGIN}/roles/create`);
    await expect(pill(page).locator('.duration')).not.toBeEmpty();
    await page.clock.fastForward(6_000);
    await expect(pill(page)).toHaveClass(/folded/);

    const logo = await part(page, 'logo').boundingBox();
    await page.touchscreen.tap((logo?.x ?? 0) + (logo?.width ?? 0) / 2, (logo?.y ?? 0) + (logo?.height ?? 0) / 2);
    await expect(part(page, 'logo')).toHaveAttribute('aria-expanded', 'true');
    await context.close();
});

test('on a wide window, a resting pill on the lower edge keeps its length', async ({ page }) => {
    await keep(page, 'bottom');
    await page.clock.install();
    await open(page);
    await page.mouse.move(0, 0);

    await page.clock.fastForward(6_000);
    await expect(pill(page)).toHaveClass(/resting/);
    await expect(pill(page)).not.toHaveClass(/folded/);
});

test("the pill speaks the page's language", async ({ page }) => {
    await open(page, 'de');

    await expect(pill(page)).toHaveAttribute('aria-label', 'Entwicklerwerkzeuge');
    await expect(part(page, 'logo')).toHaveAttribute('aria-label', 'Entwicklerwerkzeuge öffnen');
    await expect(part(page, 'fold')).toHaveAttribute('aria-label', 'Entwicklerwerkzeuge einklappen');
    await expect(part(page, 'queries')).toHaveAttribute('aria-label', '3 Abfragen');
    await expect(part(page, 'hints')).toHaveAttribute('title', '1 Log-Zeile ab Warnung, 1 Abfrage mehrfach ausgeführt');
    await page.evaluate(() => fetch('/api/one'));
    await expect(part(page, 'duration')).toHaveText('1,5 ms');
    await expect(part(page, 'more')).toHaveAttribute('aria-label', '1 weitere Anfrage seit dem Laden der Seite');
});

test('a script loaded twice makes one pill', async ({ page }) => {
    await open(page);
    await page.addScriptTag({ url: '/_devtools/launcher.js?v=2', type: 'module' });

    await expect(page.locator('laravel-rust-devtools')).toHaveCount(1);
});

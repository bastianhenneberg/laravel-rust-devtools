import { expect, test, type Page } from '@playwright/test';
import { history, listed, ORIGIN, servePanel, span, violations, whole, type History } from './fixture';

const ORDERS = listed('b1', { name: 'GET /orders', queries: 3, duration_us: 40_000 });

const SPANS = [
    span('handle orders', { kind: 'other', target: 'shop::orders', start_us: 1_000, duration_us: 30_000 }),
    span('SELECT orders', {
        parent: 0,
        start_us: 2_000,
        duration_us: 4_000,
        fields: { 'db.query.text': 'select * from orders where customer_id = ?' },
    }),
    span('render', { parent: 0, kind: 'other', target: 'shop::views', start_us: 10_000, duration_us: 20_000 }),
    span('SELECT customers', { parent: 2, start_us: 12_000, duration_us: 2_000 }),
    span('cache get', { kind: 'cache', target: 'laravel::cache', start_us: 32_000, duration_us: 500 }),
    span('GET api.example.com', {
        kind: 'http',
        target: 'laravel::http',
        start_us: 33_000,
        duration_us: 6_000,
        open: true,
    }),
];
const LOGS = [
    { at_us: 3_000, level: 'info', target: 'shop', message: 'loading orders', span: 1, fields: {} },
    { at_us: 13_000, level: 'warn', target: 'shop', message: 'customer without address', span: 3, fields: {} },
    { at_us: 35_000, level: 'info', target: 'shop', message: 'done', span: null, fields: {} },
];

function api(change: Record<string, unknown> = {}): History {
    const api = history([structuredClone(ORDERS)]);
    api.whole[ORDERS.id] = whole(ORDERS, {
        fields: { 'http.request.header.cookie': '[masked]', route: '/orders' },
        spans: SPANS,
        logs: LOGS,
        dropped: { spans: 2, logs: 1 },
        ...change,
    });

    return api;
}

async function open(page: Page, served: History = api(), lang = 'en') {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await servePanel(page, served);
    await page.goto(`${ORIGIN}/_devtools?lang=${lang}`);
    await page
        .getByRole('list', { name: lang === 'de' ? 'Verlauf' : 'History' })
        .getByRole('button')
        .first()
        .click();

    return errors;
}

const rows = (page: Page) => page.getByRole('list', { name: 'Timeline' }).getByRole('button');

test('the overview counts what ran and what was logged, and says what the trace left out', async ({ page }) => {
    const errors = await open(page);

    await expect(page.getByRole('tab', { name: 'Overview' })).toHaveAttribute('aria-selected', 'true');
    const ran = page.getByRole('region', { name: 'What ran' });
    await expect(ran.getByRole('listitem')).toHaveText([
        '2 queries',
        '1 cache operation',
        '1 outgoing HTTP request',
        '2 other spans',
    ]);
    await expect(page.getByRole('region', { name: 'What was logged' }).getByRole('listitem')).toHaveText([
        'Info: 2',
        'Warning: 1',
    ]);
    await expect(page.getByText('the trace left out 2 spans and 1 log line')).toBeVisible();
    await expect(page.getByText('1 span was still open when the work ended')).toBeVisible();
    const fields = page.getByRole('region', { name: 'Fields of the work' });
    await expect(fields.getByRole('definition')).toHaveText(['[masked]', '/orders']);

    expect(await violations(page)).toEqual([]);
    expect(errors).toEqual([]);
});

test('the timeline puts every span on one axis, in order, inside the span around it', async ({ page }) => {
    await open(page);
    await page.getByRole('tab', { name: /Timeline/ }).click();

    await expect(rows(page)).toHaveText([
        /handle orders/,
        /SELECT orders/,
        /render/,
        /SELECT customers/,
        /cache get/,
        /GET api\.example\.com/,
    ]);
    // Each level of nesting moves the name right.
    const left = async (n: number) => (await rows(page).nth(n).locator('.truncate').boundingBox())!.x;
    expect(await left(1)).toBeGreaterThan(await left(0));
    expect(await left(3)).toBeGreaterThan(await left(2));
    expect(await left(2)).toBe(await left(1));
    expect(await left(4)).toBe(await left(0));

    // Bars sit where their spans ran, out of the trace's 40 ms.
    const bar = (n: number) => rows(page).nth(n).locator('svg[preserveAspectRatio] rect');
    await expect(bar(2)).toHaveAttribute('x', '250');
    await expect(bar(2)).toHaveAttribute('width', '500');
    await expect(bar(5)).toHaveAttribute('stroke-dasharray', '4 3');
    await expect(rows(page).nth(5)).toHaveAccessibleName(/still open/);
    await expect(rows(page).nth(1)).toHaveAccessibleName('SELECT orders, Query, after 2 ms, 4 ms');

    // Log lines are marks on the same axis.
    const marks = page.locator('svg[preserveAspectRatio] line');
    await expect(marks).toHaveCount(3);
    await expect(marks.nth(1)).toHaveAttribute('x1', '325');
    expect(await violations(page)).toEqual([]);
});

test('a span shows its fields, the lines written in it, and the span around it', async ({ page }) => {
    await open(page);
    await page.getByRole('tab', { name: /Timeline/ }).click();
    await rows(page).nth(3).click();

    const details = page.getByRole('region', { name: 'SELECT customers' });
    await expect(rows(page).nth(3)).toHaveAttribute('aria-pressed', 'true');
    await expect(details.getByRole('definition').first()).toHaveText('Query');
    await expect(details).toContainText('laravel::db');
    await expect(details).toContainText('12 ms');
    await expect(details.getByRole('region', { name: 'Log lines in this span' })).toContainText(
        'customer without address',
    );

    await details.getByRole('button', { name: 'render' }).click();
    const parent = page.getByRole('region', { name: 'render' });
    await expect(parent).toContainText('shop::views');
    await parent.getByRole('button', { name: 'handle orders' }).click();
    await expect(page.getByRole('region', { name: 'handle orders' })).toContainText('None, directly in the work');

    await page.getByRole('region', { name: 'handle orders' }).getByRole('button', { name: 'Close the span' }).click();
    await expect(page.getByRole('region', { name: 'handle orders' })).toHaveCount(0);
    await expect(rows(page).first()).toBeFocused();
});

test('a narrow panel shows the timeline or one span, and goes back to its row', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await open(page);
    await page.getByRole('tab', { name: /Timeline/ }).click();
    await rows(page).nth(4).click();

    await expect(page.getByRole('region', { name: 'cache get' })).toBeVisible();
    await expect(page.getByRole('list', { name: 'Timeline' })).toBeHidden();
    await page.getByRole('button', { name: 'Close the span' }).click();
    await expect(page.getByRole('list', { name: 'Timeline' })).toBeVisible();
    await expect(rows(page).nth(4)).toBeFocused();
});

test('beside a span, the axis keeps its ticks on one line and a value breaks only where it must', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await open(page);
    await page.getByRole('tab', { name: /Timeline/ }).click();
    await rows(page).nth(1).click();

    const ticks = page.getByText('0 ms', { exact: true }).locator('..').locator('span').filter({ visible: true });
    await expect(ticks).toHaveCount(3);
    for (const tick of await ticks.all()) {
        expect((await tick.boundingBox())?.height).toBeLessThan(20);
    }
    const query = page.getByText('select * from orders where customer_id = ?');
    expect(await query.evaluate((element) => getComputedStyle(element).overflowWrap)).toBe('anywhere');
    expect(await query.evaluate((element) => getComputedStyle(element).wordBreak)).toBe('normal');

    await page.getByRole('button', { name: 'Close the span' }).click();
    await expect(ticks).toHaveCount(5);
});

test('indices that point nowhere they may are counted and read as the work’s own', async ({ page }) => {
    const deep: Record<string, unknown> = {};
    let level = deep;
    for (let n = 0; n < 10; n += 1) {
        level.next = {};
        level = level.next as Record<string, unknown>;
    }
    const broken = [
        span('fine'),
        span('itself', { parent: 1 }),
        span('ahead', { parent: 5 }),
        span('negative', { parent: -1 }),
        span('half', { parent: 0.5 }),
        span('text', { parent: '0' }),
        span('far', { parent: 10_000 }),
        null,
        7,
        span('odd values', {
            kind: 'teleport',
            start_us: 'soon',
            duration_us: -4,
            fields: { deep, long: 'x'.repeat(10_000), list: Array.from({ length: 200 }, (_, n) => n) },
        }),
        span('child of fine', { parent: 0 }),
    ];
    const logs = [
        { at_us: 1, level: 'info', message: 'nowhere', span: 99 },
        { at_us: 'later', level: 'loud', message: 7, span: -1 },
        { at_us: 2, level: 'warn', message: 'in fine', span: 0 },
    ];
    const errors = await open(page, api({ spans: broken, logs, dropped: 'none', fields: [1, 2] }));

    // Six spans and two lines point nowhere they may; nothing else is guessed.
    await expect(page.getByText('8 references in this trace pointed to no span before them')).toBeVisible();
    await page.getByRole('tab', { name: /Timeline/ }).click();
    await expect(rows(page)).toHaveCount(broken.length);
    const left = async (n: number) => (await rows(page).nth(n).locator('.truncate').boundingBox())!.x;
    for (const n of [1, 2, 3, 4, 5, 6]) {
        expect(await left(n)).toBe(await left(0));
    }
    expect(await left(10)).toBeGreaterThan(await left(0));

    await rows(page).nth(9).click();
    const odd = page.getByRole('region', { name: 'odd values' });
    await expect(odd.getByRole('definition').first()).toHaveText('Other');
    await expect(odd).toContainText('… 5904 more characters');
    await expect(odd).toContainText('{"next":{"next":{"next":{"next":"{…}"}}}}');
    await expect(odd).toContainText('49]');
    await expect(odd).not.toContainText('50]');

    expect(errors).toEqual([]);
    expect(await violations(page)).toEqual([]);
});

test('a thousand spans, the collector’s limit, are drawn in less than half a second', async ({ page }) => {
    const many = Array.from({ length: 1000 }, (_, n) =>
        span(`span ${n}`, {
            parent: n === 0 ? null : n % 10 === 0 ? 0 : n - 1,
            kind: ['query', 'cache', 'http', 'other'][n % 4],
            start_us: n * 40,
            duration_us: 400,
        }),
    );
    await open(page, api({ spans: many, logs: [] }));
    await expect(page.getByRole('tab', { name: /Timeline/ })).toContainText('1000');

    const took = await page.evaluate(
        () =>
            new Promise<number>((resolve) => {
                const tab = [...document.querySelectorAll('[role="tab"]')].find((element) =>
                    element.textContent?.includes('Timeline'),
                ) as HTMLElement;
                const started = performance.now();
                tab.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
                tab.click();
                const look = () => {
                    const drawn = document.querySelectorAll('ol[aria-label="Timeline"] > li').length;
                    if (drawn === 1000) {
                        requestAnimationFrame(() => resolve(performance.now() - started));
                    } else {
                        requestAnimationFrame(look);
                    }
                };
                look();
            }),
    );
    console.log(`1000 spans drawn in ${Math.round(took)} ms`);
    expect(took).toBeLessThan(500);
    await expect(rows(page)).toHaveCount(1000);
});

test('what a trace says is shown as text, never as markup', async ({ page }) => {
    const evil = [
        '<img src=x onerror="window.hit=1">',
        '<script>window.hit=1</script>',
        'javascript:window.hit=1',
        '</textarea><b>bold</b>',
        '{{constructor.constructor("window.hit=1")()}}',
    ];
    let dialogs = 0;
    page.on('dialog', (dialog) => {
        dialogs += 1;
        void dialog.dismiss();
    });
    const errors = await open(
        page,
        api({
            fields: Object.fromEntries(evil.map((text, n) => [`${text}${n}`, text])),
            spans: evil.map((text, n) =>
                span(text, { target: text, fields: { [text]: text }, start_us: n * 1000, kind: 'other' }),
            ),
            logs: evil.map((text, n) => ({
                at_us: n,
                level: 'warn',
                target: text,
                message: text,
                span: n,
                fields: {},
            })),
        }),
    );

    await expect(page.getByRole('region', { name: 'Fields of the work' })).toContainText(evil[0]!);
    await page.getByRole('tab', { name: /Timeline/ }).click();
    for (const [n, text] of evil.entries()) {
        await rows(page).nth(n).click();
        await expect(page.getByRole('heading', { level: 3, name: text })).toBeVisible();
    }

    expect(await page.locator('img, b, script:not([src])').count()).toBe(0);
    expect(await page.evaluate(() => (window as unknown as { hit?: number }).hit)).toBeUndefined();
    expect(dialogs).toBe(0);
    expect(errors).toEqual([]);
    expect(await violations(page)).toEqual([]);
});

test('a trace gone from the history says so; one that fails to load tries again', async ({ page }) => {
    const served = api();
    delete served.whole[ORDERS.id];
    await open(page, served);
    await expect(page.getByText('This trace is no longer in the history.')).toBeVisible();

    served.whole[ORDERS.id] = 500;
    await page.reload();
    await page.getByRole('list', { name: 'History' }).getByRole('button').first().click();
    await expect(page.getByText('The trace couldn’t be loaded.')).toBeVisible();
    served.whole[ORDERS.id] = whole(ORDERS, { spans: SPANS });
    await page.getByRole('button', { name: 'Try again' }).click();
    await expect(page.getByRole('region', { name: 'What ran' })).toContainText('2 queries');
});

test('the chosen view stays when another trace is chosen', async ({ page }) => {
    const served = api();
    const other = listed('b2', { name: 'GET /customers' });
    served.traces.push(other);
    served.whole[other.id] = whole(other, { spans: [span('SELECT customers')] });
    await open(page, served);
    await page.getByRole('tab', { name: /Timeline/ }).click();
    await rows(page).first().click();

    await page.getByRole('list', { name: 'History' }).getByRole('button').nth(1).click();
    await expect(page.getByRole('tab', { name: /Timeline/ })).toHaveAttribute('aria-selected', 'true');
    await expect(rows(page)).toHaveText([/SELECT customers/]);
    await expect(rows(page).first()).toHaveAttribute('aria-pressed', 'false');
});

test('the trace speaks German', async ({ page }) => {
    await open(page, api(), 'de');

    await expect(page.getByRole('tablist', { name: 'Ansichten des Traces' })).toBeVisible();
    await expect(page.getByRole('region', { name: 'Was lief' }).getByRole('listitem')).toHaveText([
        '2 Abfragen',
        '1 Cache-Zugriff',
        '1 ausgehende HTTP-Anfrage',
        '2 sonstige Spans',
    ]);
    await expect(page.getByText('ließ der Trace 2 Spans und 1 Log-Zeile aus')).toBeVisible();
    await page.getByRole('tab', { name: /Zeitleiste/ }).click();
    await expect(page.getByRole('list', { name: 'Zeitleiste' }).getByRole('button').nth(1)).toHaveAccessibleName(
        'SELECT orders, Abfrage, nach 2 ms, 4 ms',
    );
    await page.getByRole('list', { name: 'Zeitleiste' }).getByRole('button').nth(5).click();
    await expect(page.getByText('Der Span war noch offen, als die Arbeit endete')).toBeVisible();
});

test('a span never left says once that it is still open', async ({ page }) => {
    await open(
        page,
        api({
            spans: [
                span('left, then open', { kind: 'other', start_us: 1_000, duration_us: 3_000, open: true }),
                span('never left', { kind: 'other', start_us: 2_000, duration_us: null, open: true }),
            ],
            logs: [],
        }),
    );
    await page.getByRole('tab', { name: /^Timeline/ }).click();

    await expect(rows(page).nth(0)).toHaveAccessibleName('left, then open, Other, after 1 ms, 3 ms, still open');
    await expect(rows(page).nth(1)).toHaveAccessibleName('never left, Other, after 2 ms, still open');
});

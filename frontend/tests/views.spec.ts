import { expect, test, type Page } from '@playwright/test';
import { history, listed, ORIGIN, servePanel, span, violations, whole, type History } from './fixture';

const USERS = 'select * from "users" where "id" = ?';
const ORDERS = listed('c1', { name: 'POST /orders', status: 500, failed: true, queries: 15, repeated: 1 });

const SPANS = [
    span('handle orders', { kind: 'other', target: 'shop::orders', start_us: 1_000, duration_us: 200_000 }),
    span('BEGIN', { boundary: 'begin', parent: 0, start_us: 2_000, duration_us: 100 }),
    span('INSERT orders', {
        parent: 0,
        start_us: 2_200,
        duration_us: 500,
        fields: { 'db.query.text': 'insert into "orders" ("total") values (?)' },
    }),
    span('ROLLBACK', { boundary: 'rollback', parent: 0, start_us: 2_800, duration_us: 100 }),
    span('render', { parent: 0, kind: 'other', target: 'shop::views', start_us: 3_000, duration_us: 20_000 }),
    ...Array.from({ length: 8 }, (_, n) =>
        span('SELECT users', {
            parent: 4,
            start_us: 3_100 + n * 100,
            duration_us: 50,
            fields: { 'db.query.text': USERS },
        }),
    ),
    ...Array.from({ length: 2 }, (_, n) =>
        span('SELECT users', {
            parent: 0,
            start_us: 24_000 + n * 100,
            duration_us: 80,
            fields: { 'db.query.text': USERS },
        }),
    ),
    span('SELECT orders', {
        parent: 0,
        start_us: 30_000,
        duration_us: 150_000,
        fields: { 'db.query.text': 'select * from "orders" where "total" > 100' },
    }),
    span('SELECT payments', {
        parent: 0,
        start_us: 181_000,
        duration_us: 2_000,
        failed: true,
        fields: { 'db.query.text': 'select * from "payments"', 'error.type': '22P02' },
    }),
    span('GET', {
        parent: 0,
        kind: 'http',
        target: 'laravel::http::client',
        start_us: 184_000,
        duration_us: 9_000,
        failed: true,
        fields: {
            'url.full': 'https://api.example.com/charges?key=REDACTED',
            'http.response.status_code': 503,
            'error.type': '503',
        },
    }),
    span('cache.get', {
        parent: 0,
        kind: 'cache',
        target: 'laravel::cache',
        start_us: 194_000,
        duration_us: 30,
        fields: { 'cache.key': 'orders:42' },
    }),
];
const LOGS = [
    { at_us: 3_150, level: 'info', target: 'shop', message: 'loading orders', span: 5, fields: {} },
    { at_us: 3_250, level: 'warn', target: 'shop', message: 'customer without address', span: 6, fields: {} },
    {
        at_us: 182_000,
        level: 'error',
        target: 'laravel::errors',
        message: '[masked]',
        span: 16,
        fields: { error: '[masked]' },
    },
    { at_us: 194_010, level: 'debug', target: 'laravel::cache', message: 'cache miss', span: 18, fields: {} },
];

function api(change: Record<string, unknown> = {}): History {
    const api = history([structuredClone(ORDERS)]);
    api.whole[ORDERS.id] = whole(ORDERS, { duration_us: 400_000, spans: SPANS, logs: LOGS, ...change });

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
    await page.getByRole('tab').first().waitFor();

    return errors;
}

const tab = (page: Page, name: RegExp) => page.getByRole('tab', { name });

test('each view’s tab counts what it shows, and an empty one stays open to say why', async ({ page }) => {
    await open(page);

    await expect(page.getByRole('tab')).toHaveText(['Overview', 'Timeline19', 'SQL15', 'Logs4', 'More4', 'Errors4']);

    await page.goto('about:blank');
    await open(page, api({ spans: [], logs: [], duration_us: 0 }));
    await expect(tab(page, /^SQL/)).toHaveClass(/opacity-60/);
    await tab(page, /^SQL/).click();
    await expect(page.getByText('The work ran no query.')).toBeVisible();
    await tab(page, /^Logs/).click();
    await expect(page.getByText('No log line was written.')).toBeVisible();
    await tab(page, /^More/).click();
    await expect(page.getByText(/^Nothing else ran/)).toBeVisible();
    await expect(page.getByText(/^Events don’t make spans/)).toBeVisible();
    await expect(tab(page, /^Errors/)).toHaveText('Errors1');
});

test('SQL marks duplicates, N+1, slow and failed queries, and transactions, as the history counts them', async ({
    page,
}) => {
    const errors = await open(page);
    await tab(page, /^SQL/).click();

    await expect(page.getByText('15 queries, 153.3 ms in all')).toBeVisible();
    await expect(page.getByText(`${ORDERS.repeated} statement ran more than once`)).toBeVisible();
    await expect(page.getByText('1 slow', { exact: true })).toBeVisible();
    await expect(page.getByRole('alert')).toHaveCount(1);
    await expect(page.getByRole('alert')).toContainText('The same query ran 8 times inside render');

    const rows = page.getByRole('list', { name: 'In order' }).getByRole('listitem');
    await expect(rows).toHaveCount(15);
    await expect(rows.nth(0)).toContainText('Transaction began');
    await expect(rows.nth(1)).toContainText('in a transaction');
    await expect(rows.nth(2)).toContainText('Transaction rolled back');
    await expect(rows.nth(3)).not.toContainText('in a transaction');
    await expect(rows.nth(3)).toContainText('ran 10 times');
    await expect(rows.nth(3)).toContainText('50 µs');
    await expect(rows.nth(13)).toContainText('slow');
    await expect(rows.nth(14)).toContainText('22P02');

    await page.getByRole('radio', { name: 'By statement', exact: true }).click();
    const groups = page.getByRole('list', { name: 'By statement' }).getByRole('listitem');
    await expect(groups).toHaveCount(4);
    await expect(groups.first()).toContainText(USERS);
    await expect(groups.first()).toContainText('ran 10 times');
    expect(errors).toEqual([]);
    expect(await violations(page)).toEqual([]);
});

test('the same SELECT under different spans is a duplicate, not N+1', async ({ page }) => {
    const items = Array.from({ length: 8 }, (_, n) =>
        span(`item ${n}`, { kind: 'other', start_us: n * 1_000, duration_us: 900 }),
    );
    const selects = Array.from({ length: 8 }, (_, n) =>
        span('SELECT users', { parent: n, start_us: n * 1_000 + 100, fields: { 'db.query.text': USERS } }),
    );
    await open(page, api({ spans: [...items, ...selects], logs: [] }));
    await tab(page, /^SQL/).click();

    await expect(page.getByText('1 statement ran more than once')).toBeVisible();
    await expect(page.getByRole('alert')).toHaveCount(0);
});

test('the same SELECT in each call of a function, as tracing::instrument wraps it, is N+1 too', async ({ page }) => {
    const spans = Array.from({ length: 8 }, (_, n) => [
        span('popular_posts', { kind: 'other', start_us: n * 1_000, duration_us: 900 }),
        span('SELECT posts', { parent: n * 2, start_us: n * 1_000 + 100, fields: { 'db.query.text': USERS } }),
    ]).flat();
    await open(page, api({ spans, logs: [] }));
    await tab(page, /^SQL/).click();

    await expect(page.getByRole('alert')).toContainText('The same query ran 8 times inside popular_posts');
});

test('transactions begun and committed more than once are no repeated statement', async ({ page }) => {
    const spans = [0, 1].flatMap((n) => [
        span('BEGIN', { boundary: 'begin', start_us: n * 100, fields: { 'db.query.text': 'BEGIN' } }),
        span('INSERT orders', {
            start_us: n * 100 + 10,
            fields: { 'db.query.text': `insert into "t${n}" values (?)` },
        }),
        span('COMMIT', { boundary: 'commit', start_us: n * 100 + 20, fields: { 'db.query.text': 'COMMIT' } }),
    ]);
    await open(page, api({ spans, logs: [] }));
    await tab(page, /^SQL/).click();

    await expect(page.getByText('6 queries')).toBeVisible();
    await expect(page.getByRole('tabpanel').getByText(/ran more than once/)).toHaveCount(0);
});

test('the same SELECT three times in the work itself, as a check run per call, is pointed out too', async ({
    page,
}) => {
    const flags = 'select "name", "value" from "features" where "name" in ($1)';
    await open(
        page,
        api({
            spans: [0, 1, 2].map((n) =>
                span('SELECT features', { start_us: n * 1_000, fields: { 'db.query.text': flags } }),
            ),
            logs: [],
        }),
    );
    await tab(page, /^SQL/).click();

    await expect(page.getByRole('alert')).toContainText('The same query ran 3 times in the work itself');
});

test('a query opens its span in the timeline', async ({ page }) => {
    await open(page);
    await tab(page, /^SQL/).click();
    await page.getByRole('button', { name: 'Show SELECT payments in the timeline' }).click();

    await expect(tab(page, /^Timeline/)).toHaveAttribute('aria-selected', 'true');
    await expect(page.getByRole('heading', { level: 3, name: 'SELECT payments' })).toBeVisible();
});

test('log lines filter by level and by what they say', async ({ page }) => {
    await open(page);
    await tab(page, /^Logs/).click();
    const lines = page.getByRole('list', { name: 'Logs' }).getByRole('listitem');

    await expect(lines).toHaveCount(4);
    await page.getByRole('button', { name: 'Debug 1' }).click();
    await expect(lines).toHaveCount(3);
    await page.getByRole('searchbox', { name: 'Search the log lines' }).fill('ADDRESS');
    await expect(lines).toHaveCount(1);
    await expect(lines.first()).toContainText('customer without address');
    await expect(lines.first()).toContainText('SELECT users');
    await page.getByRole('searchbox', { name: 'Search the log lines' }).fill('nothing like it');
    await expect(page.getByText('No log line matches the filter.')).toBeVisible();
});

test('a level without lines is off and can’t be chosen', async ({ page }) => {
    const line = { at_us: 5, level: 'info', target: 'shop', message: 'done', span: null, fields: {} };
    await open(page, api({ logs: [line] }));
    await tab(page, /^Logs/).click();

    await expect(page.getByRole('button', { name: 'Info 1' })).toHaveAttribute('aria-pressed', 'true');
    for (const name of ['Debug 0', 'Warning 0', 'Error 0']) {
        await expect(page.getByRole('button', { name })).toHaveAttribute('aria-pressed', 'false');
        await expect(page.getByRole('button', { name })).toBeDisabled();
    }
});

test('errors name the failed work, spans and lines, and how to see a masked text', async ({ page }) => {
    await open(page);
    await tab(page, /^Errors/).click();

    await expect(page.getByText('The work itself failed with status 500.')).toBeVisible();
    const failed = page.getByRole('region', { name: 'Spans that failed' }).getByRole('listitem');
    await expect(failed).toHaveCount(2);
    await expect(failed.nth(0)).toContainText('SELECT payments');
    await expect(failed.nth(0)).toContainText('22P02');
    await expect(failed.nth(1)).toContainText('GET 503');
    await expect(failed.nth(1)).toContainText('https://api.example.com/charges?key=REDACTED');
    await expect(page.getByText(/DEVTOOLS_ERROR_TEXT=true records it/)).toBeVisible();
});

test('a server error is a failure of the work, also where the trace doesn’t say it failed', async ({ page }) => {
    await open(page, api({ status: 503, failed: false, spans: [], logs: [] }));

    await expect(tab(page, /^Errors/)).toContainText('1');
    await tab(page, /^Errors/).click();
    await expect(page.getByText('The work itself failed with status 503.')).toBeVisible();
    await expect(page.getByText('Nothing failed.')).toHaveCount(0);
});

test('more groups what else ran by kind, with what each worked on', async ({ page }) => {
    await open(page);
    await tab(page, /^More/).click();

    await expect(page.getByRole('heading', { level: 3 })).toHaveText([
        '1 cache operation',
        '1 outgoing HTTP request',
        '2 other spans',
    ]);
    const cache = page.getByRole('region', { name: '1 cache operation' });
    await expect(cache).toContainText('orders:42');
    await expect(cache).toContainText('30 µs');
});

test('time outside every span is pointed out', async ({ page }) => {
    await open(page);
    const hint = 'ran outside every span';

    await expect(page.getByText(`200 ms of 400 ms ${hint}`, { exact: false })).toBeVisible();
    await tab(page, /^Timeline/).click();
    await expect(page.getByText(`200 ms of 400 ms ${hint}`, { exact: false })).toBeVisible();

    await page.goto('about:blank');
    // Spans that overlap cover their time once: counted twice, they would hide 110 ms outside them.
    await open(
        page,
        api({
            duration_us: 200_000,
            spans: [
                span('a', { kind: 'other', start_us: 0, duration_us: 90_000 }),
                span('b', { kind: 'other', start_us: 0, duration_us: 90_000 }),
            ],
            logs: [],
        }),
    );
    await expect(page.getByText(`110 ms of 200 ms ${hint}`, { exact: false })).toBeVisible();

    await page.goto('about:blank');
    // Less than a fifth of the work outside every span is not worth a word.
    await open(
        page,
        api({ duration_us: 200_000, spans: [span('a', { kind: 'other', duration_us: 170_000 })], logs: [] }),
    );
    await expect(page.getByText(hint, { exact: false })).toHaveCount(0);
});

test('what a query, a line or a field says is shown as text in every view', async ({ page }) => {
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
            failed: true,
            spans: evil.flatMap((text, n) => [
                span(text, {
                    start_us: n * 1_000,
                    failed: true,
                    fields: { 'db.query.text': `select '${text}' from "${text}"`, 'error.type': text },
                }),
                span(text, {
                    kind: 'http',
                    start_us: n * 1_000 + 500,
                    fields: { 'url.full': text, 'cache.key': text },
                }),
            ]),
            logs: evil.map((text, n) => ({
                at_us: n,
                level: 'error',
                target: text,
                message: text,
                span: n * 2,
                fields: { [text]: text },
            })),
        }),
    );

    for (const view of [/^SQL/, /^Logs/, /^More/, /^Errors/]) {
        await tab(page, view).click();
        await expect(page.getByRole('tabpanel')).toContainText(evil[0]!);
        expect(await page.locator('img, b, script:not([src])').count()).toBe(0);
    }
    expect(await page.evaluate(() => (window as unknown as { hit?: number }).hit)).toBeUndefined();
    expect(dialogs).toBe(0);
    expect(errors).toEqual([]);
    expect(await violations(page)).toEqual([]);
});

test('a thousand queries are listed once each, without the panel stalling', async ({ page }) => {
    const spans = [
        span('import', { kind: 'other', duration_us: 900_000 }),
        ...Array.from({ length: 999 }, (_, n) =>
            span('SELECT users', {
                parent: 0,
                start_us: n * 900,
                duration_us: 800,
                fields: { 'db.query.text': USERS },
            }),
        ),
    ];
    await open(page, api({ spans, logs: [] }));

    const listed = await page.evaluate(async () => {
        // Every row the list ever puts into the page, so that one built more than once shows.
        let rows = 0;
        new MutationObserver((changes) => {
            for (const change of changes) {
                for (const node of change.addedNodes) {
                    if (!(node instanceof Element)) continue;
                    const list = '[aria-label="In order"]';
                    rows += (node.matches(`${list} > li`) ? 1 : 0) + node.querySelectorAll(`${list} > li`).length;
                }
            }
        }).observe(document.body, { childList: true, subtree: true });
        const started = performance.now();
        const sql = [...document.querySelectorAll('[role=tab]')].find((tab) => tab.textContent?.startsWith('SQL'));
        sql?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0 }));
        while (document.querySelectorAll('[aria-label="In order"] > li').length < 999) {
            await new Promise((done) => requestAnimationFrame(done));
        }
        await new Promise((done) => requestAnimationFrame(done));
        return { took: performance.now() - started, rows };
    });

    test.info().annotations.push({ type: 'render', description: `${Math.round(listed.took)} ms` });
    expect(listed.rows).toBe(999);
    // A time is no measure under load: alone the list took about 220 ms, beside the parallel tests up to 550 ms.
    // The bound catches only a list an order of magnitude slower, such as work growing with the square of its rows.
    expect(listed.took).toBeLessThan(3_000);
    await expect(page.getByRole('alert')).toContainText('The same query ran 999 times inside import');
});

test('the views speak German', async ({ page }) => {
    await open(page, api(), 'de');

    await expect(page.getByRole('tab')).toHaveText([
        'Übersicht',
        'Zeitleiste19',
        'SQL15',
        'Logs4',
        'Weitere4',
        'Fehler4',
    ]);
    await tab(page, /^SQL/).click();
    await expect(page.getByRole('alert')).toContainText('Dieselbe Abfrage lief 8-mal in render');
    await expect(page.getByText('1 Anweisung mehrfach ausgeführt')).toBeVisible();
    await tab(page, /^Fehler/).click();
    await expect(page.getByText('Die Arbeit selbst ist mit Status 500 fehlgeschlagen.')).toBeVisible();
});

test('code is shown as written, with no ligature joining its characters', async ({ page }) => {
    await open(page);
    await tab(page, /^SQL/).click();

    const sql = page.getByText('select * from "orders" where "total" > 100').first();
    await expect(sql).toHaveCSS('font-feature-settings', '"calt" 0, "liga" 0');
});

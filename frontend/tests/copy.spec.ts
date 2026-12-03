import { expect, test, type Page } from '@playwright/test';
import { history, listed, ORIGIN, servePanel, span, violations, whole, type History } from './fixture';

test.use({ permissions: ['clipboard-read', 'clipboard-write'] });

/** The clipboard exists in a secure context only, and the fixture's origin is plain HTTP. */
const SECURE = ORIGIN.replace('http:', 'https:');

const USERS = 'select * from "users" where "id" = ?';
const ORDERS = listed('c1', {
    name: 'POST /orders',
    status: 500,
    failed: true,
    queries: 5,
    repeated: 1,
    logs: 2,
    warnings: 1,
});
/** A message that tries to end its code block and write Markdown of its own. */
const BREAKOUT = 'before\n```\n# not a heading\n````\nafter';

function api(change: Record<string, unknown> = {}): History {
    const api = history([structuredClone(ORDERS)]);
    api.whole[ORDERS.id] = whole(ORDERS, {
        duration_us: 400_000,
        fields: { 'http.request.method': 'POST', 'user.email': '[masked]' },
        spans: [
            span('handle orders', { kind: 'other', target: 'shop::orders', start_us: 1_000, duration_us: 380_000 }),
            span('render', { parent: 0, kind: 'other', target: 'shop::views', start_us: 2_000, duration_us: 20_000 }),
            ...[0, 1, 2].map((n) =>
                span('SELECT users', {
                    parent: 1,
                    start_us: 2_100 + n * 100,
                    duration_us: 50,
                    fields: { 'db.query.text': USERS },
                }),
            ),
            span('SELECT payments', {
                parent: 0,
                start_us: 30_000,
                duration_us: 150_000,
                failed: true,
                fields: { 'db.query.text': 'select * from "payments" where "token" = ?', 'error.type': '22P02' },
            }),
        ],
        logs: [
            { at_us: 2_150, level: 'info', target: 'shop', message: 'loading orders', span: 2, fields: {} },
            {
                at_us: 181_000,
                level: 'warn',
                target: 'shop`s',
                message: BREAKOUT,
                span: 5,
                fields: { password: '[masked]' },
            },
        ],
        ...change,
    });

    return api;
}

async function open(page: Page, served: History = api(), lang = 'en', origin = SECURE) {
    await servePanel(page, served, origin);
    await page.goto(`${origin}/_devtools?lang=${lang}`);
    await page
        .getByRole('list', { name: lang === 'de' ? 'Verlauf' : 'History' })
        .getByRole('button')
        .first()
        .click();
    await page.getByRole('tab').first().waitFor();
}

const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText());

const MARKDOWN = `# \`POST /orders\` (Request)

Status 500 · Failed · Duration: 400 ms · Started: 2026-12-03T09:30:00.000Z

## Timeline

- 1 ms +380 ms \`handle orders\` (Other)
  - 2 ms +20 ms \`render\` (Other)
    - 2.1 ms +50 µs \`SELECT users\` (Query)
    - 2.2 ms +50 µs \`SELECT users\` (Query)
    - 2.3 ms +50 µs \`SELECT users\` (Query)
  - 30 ms +150 ms \`SELECT payments\` (Query) — Ended in an error

## SQL

4 queries, 150.2 ms in all

> The same query ran 3 times inside \`render\`: perhaps once per row or call, where one query for all of them would do.

- ran 3 times, 0.2 ms in all

\`\`\`sql
select * from "users" where "id" = ?
\`\`\`

- ran once, 150 ms in all, slow

\`\`\`sql
select * from "payments" where "token" = ?
\`\`\`

## Errors

The work itself failed with status 500.

- \`SELECT payments\` (Query, Error type: \`22P02\`)

## Log lines at Warning or above

- Warning · 181 ms · \`\`shop\`s\`\` · In \`SELECT payments\`

\`\`\`\`\`
before
\`\`\`
# not a heading
\`\`\`\`
after
\`\`\`\`\`

\`\`\`json
{
  "password": "[masked]"
}
\`\`\`

## Fields of the work

\`\`\`json
{
  "http.request.method": "POST",
  "user.email": "[masked]"
}
\`\`\`
`;

test('copy for AI puts the trace on the clipboard as Markdown, masked as collected, no fence broken out of', async ({
    page,
}) => {
    await open(page);
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    await expect(page.getByRole('status')).toHaveText('Copied as Markdown');
    expect(await clipboard(page)).toBe(MARKDOWN);
    expect(await violations(page)).toEqual([]);
});

test('in German, the Markdown speaks German', async ({ page }) => {
    await open(page, api(), 'de');
    await page.getByRole('button', { name: 'Für KI kopieren' }).click();

    await expect(page.getByRole('status')).toHaveText('Als Markdown kopiert');
    const copied = await clipboard(page);
    expect(copied).toContain('Status 500 · Fehlgeschlagen · Dauer: 400 ms');
    expect(copied).toContain('## Zeitleiste');
    expect(copied).toContain('> Dieselbe Abfrage lief 3-mal in `render`');
    expect(copied).toContain('- 3-mal ausgeführt, zusammen 0,2 ms');
    expect(copied).toContain('## Log-Zeilen ab Warnung');
});

test('a long trace keeps the first 60 spans of its timeline and counts the rest', async ({ page }) => {
    await open(
        page,
        api({
            spans: Array.from({ length: 75 }, (_, n) => span(`step ${n}`, { kind: 'other', start_us: n })),
            logs: [],
        }),
    );
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    const copied = await clipboard(page);
    expect(copied).toContain('`step 59`');
    expect(copied).not.toContain('`step 60`');
    expect(copied).toContain('- … and 15 more');
});

test('a line in a span without a name names the span’s kind', async ({ page }) => {
    const unnamed = span('', { kind: 'query' });
    const line = { at_us: 5, level: 'warn', target: 'shop', message: 'slow lookup', span: 0, fields: {} };
    await open(page, api({ spans: [unnamed], logs: [line] }));
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    expect(await clipboard(page)).toContain('- Warning · 5 µs · `shop` · In `Query`');
});

test('each list keeps its first 30 entries and counts the rest', async ({ page }) => {
    const statements = Array.from({ length: 75 }, (_, n) =>
        span(`SELECT t${n}`, { start_us: n, fields: { 'db.query.text': `select * from "t${n}"` } }),
    );
    const lines = Array.from({ length: 40 }, (_, n) => ({
        at_us: n,
        level: 'warn',
        target: 'shop',
        message: `line ${n}`,
        span: null,
        fields: {},
    }));
    await open(page, api({ spans: statements, logs: lines }));
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    const copied = await clipboard(page);
    expect(copied).toContain('select * from "t29"');
    expect(copied).not.toContain('select * from "t30"');
    expect(copied).toContain('- … and 45 more');
    expect(copied).toContain('line 29');
    expect(copied).not.toContain('line 30');
    expect(copied).toContain('- … and 10 more');
});

test('Markdown at the collector’s limits stops at 100 000 characters, between two entries, and says so', async ({
    page,
}) => {
    const long = (n: number) => `${n} ${'x'.repeat(4_000)}`;
    const spans = Array.from({ length: 1_000 }, (_, n) =>
        span(`SELECT t${n}`, { start_us: n, failed: n % 2 === 0, fields: { 'db.query.text': `select ${long(n)}` } }),
    );
    const logs = Array.from({ length: 500 }, (_, n) => ({
        at_us: n,
        level: 'warn',
        target: 'shop',
        message: long(n),
        span: n,
        fields: Object.fromEntries(Array.from({ length: 10 }, (_, f) => [`field ${f}`, long(f)])),
    }));
    await open(page, api({ spans, logs, name: 'n'.repeat(100_000) }));
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    const copied = await clipboard(page);
    expect(copied.length).toBeLessThan(100_200);
    expect(copied.length).toBeGreaterThan(50_000);
    expect(copied.split('\n')[0].length).toBeLessThan(2_100);
    expect(copied).toContain('## Errors');
    expect(
        copied
            .trimEnd()
            .endsWith('The Markdown is cut here, at 100,000 characters. Export the trace as JSON for all of it.'),
    ).toBe(true);
    // Every code block that opens closes before the note.
    const fences = copied.split('\n').filter((line) => /^`{3,}/.test(line));
    expect(fences.length % 2).toBe(0);
});

test('a name that is Markdown, or tries to end its code, stays code', async ({ page }) => {
    await open(page, api({ name: '`x` # <b>y</b>\n## z', spans: [], logs: [], fields: {} }));
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    expect((await clipboard(page)).split('\n')[0]).toBe('# `` `x` # <b>y</b> ## z `` (Request)');
});

test('a carriage return in a name ends no line of the Markdown', async ({ page }) => {
    await open(
        page,
        api({ name: 'GET /a\r# not a heading\r\n[x](https://example.com)', spans: [], logs: [], fields: {} }),
    );
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    const copied = await clipboard(page);
    expect(copied).not.toContain('\r');
    expect(copied.split('\n')[0]).toBe('# `GET /a # not a heading [x](https://example.com)` (Request)');
});

test('no other line separator ends a line of the Markdown inside code either', async ({ page }) => {
    await open(
        page,
        api({
            name: 'GET /a',
            spans: [span('a\u2028# b\u2029# c\u0085# d', { kind: 'other' })],
            logs: [],
            fields: {},
        }),
    );
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    const copied = await clipboard(page);
    expect(copied).not.toMatch(/[\u0085\u2028\u2029]/);
    expect(copied).toContain('`a # b # c # d` (Other)');
});

test('without a clipboard, as over plain HTTP, the panel says so and points to the export', async ({ page }) => {
    await open(page, api(), 'en', ORIGIN);
    await page.getByRole('button', { name: 'Copy for AI' }).click();

    await expect(page.getByRole('status')).toHaveText(/^The browser didn’t let the panel copy/);
});

test('export saves the trace exactly as the API gave it', async ({ page }) => {
    const served = api();
    await open(page, served);
    const saving = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Export as JSON' }).click();
    const download = await saving;

    expect(download.suggestedFilename()).toBe(`trace-${ORDERS.id}.json`);
    const saved = await download.createReadStream().then(async (stream) => {
        const chunks: Buffer[] = [];
        for await (const chunk of stream) {
            chunks.push(chunk as Buffer);
        }
        return Buffer.concat(chunks).toString('utf8');
    });
    expect(saved).toBe(JSON.stringify(served.whole[ORDERS.id]));
    expect(saved).toContain('"user.email":"[masked]"');
    expect(await violations(page)).toEqual([]);
});

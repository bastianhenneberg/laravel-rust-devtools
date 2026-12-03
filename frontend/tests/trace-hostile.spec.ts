import { expect, test, type Page } from '@playwright/test';
import { history, listed, ORIGIN, servePanel, span, violations, whole } from './fixture';

const HOSTILE = listed('c1', { name: 'GET /hostile' });

async function open(page: Page, change: Record<string, unknown>) {
    const errors: string[] = [];
    let dialogs = 0;
    page.on('pageerror', (error) => errors.push(error.message));
    page.on('dialog', (dialog) => {
        dialogs += 1;
        void dialog.dismiss();
    });
    const api = history([structuredClone(HOSTILE)]);
    api.whole[HOSTILE.id] = whole(HOSTILE, change);
    await servePanel(page, api);
    await page.goto(`${ORIGIN}/_devtools?lang=en`);
    await page.getByRole('list', { name: 'History' }).getByRole('button').first().click();

    return { errors, dialogs: () => dialogs };
}

const rows = (page: Page) => page.getByRole('list', { name: 'Timeline' }).getByRole('button');

test('markup in kinds, levels, nested values, prototype names and log titles stays text', async ({ page }) => {
    const evil = [
        '</title><img src=x onerror="window.hit=1">',
        '<svg onload="window.hit=1"></svg>',
        '<iframe srcdoc="<script>parent.hit=1</script>"></iframe>',
        '<a href="javascript:window.hit=1">link</a>',
        '‮<b>rtl</b>\u0000',
    ];
    const nested = Object.fromEntries(evil.map((text, n) => [text, { [`${n}${text}`]: [text, { text }] }]));
    const { errors, dialogs } = await open(page, {
        kind: evil[0],
        // As JSON brings it: `__proto__` as a name of its own, not the object's prototype.
        fields: {
            ...JSON.parse(`{"__proto__": {"polluted": ${JSON.stringify(evil[1])}}}`),
            constructor: evil[2],
            toString: evil[3],
            nested,
        },
        spans: evil.map((text, n) =>
            span(text, { kind: text, target: text, start_us: n, fields: { nested, [text]: { [text]: text } } }),
        ),
        logs: evil.map((text, n) => ({ at_us: n, level: text, target: text, message: text, span: n, fields: nested })),
    });

    await expect(page.getByRole('region', { name: 'Fields of the work' })).toContainText('polluted');
    await page.getByRole('tab', { name: /Timeline/ }).click();
    for (const [n, text] of evil.entries()) {
        await rows(page).nth(n).click();
        await expect(page.getByRole('heading', { level: 3, name: text })).toBeVisible();
        await expect(page.getByRole('region', { name: text })).toContainText('Other');
    }
    // Log lines with an unknown level are read as info, and their marks carry the message as a title's text.
    const titles = await page.locator('svg title').allTextContents();
    expect(titles).toContain(`Info: ${evil[0]}`);

    expect(await page.locator('img, b, a[href^="javascript"], iframe, svg[onload]').count()).toBe(0);
    expect(await page.evaluate(() => (window as unknown as { hit?: number }).hit)).toBeUndefined();
    expect(await page.evaluate(() => ({}) as Record<string, unknown>)).not.toHaveProperty('polluted');
    expect(dialogs()).toBe(0);
    expect(errors).toEqual([]);
    expect(await violations(page)).toEqual([]);
});

test('a span list that tries to loop, nest deeply or grow huge is drawn once and quickly', async ({ page }) => {
    // Each span names the next or itself as its parent: no loop can form, and every one is broken.
    const looping = Array.from({ length: 500 }, (_, n) => span(`loop ${n}`, { parent: n % 2 === 0 ? n + 1 : n }));
    // A chain of 500 nested spans, each in the one before.
    const chain = Array.from({ length: 500 }, (_, n) => span(`chain ${n}`, { parent: n === 0 ? null : 500 + n - 1 }));
    const wide = Object.fromEntries(Array.from({ length: 2_000 }, (_, n) => [`field ${n}`, 'x'.repeat(100)]));
    const { errors } = await open(page, {
        spans: [...looping, ...chain],
        logs: Array.from({ length: 1_000 }, (_, n) => ({ at_us: n, level: 'info', message: `line ${n}`, span: n })),
        fields: wide,
        name: 'n'.repeat(100_000),
    });

    await expect(page.getByText('500 references in this trace pointed to no span before them')).toBeVisible();
    await page.getByRole('tab', { name: /Timeline/ }).click();
    await expect(rows(page)).toHaveCount(1_000);
    const left = async (n: number) => (await rows(page).nth(n).locator('.truncate').boundingBox())!.x;
    expect(await left(999)).toBeGreaterThan(await left(500));
    expect(await left(999)).toBe(await left(509));

    expect(errors).toEqual([]);
    expect(await violations(page)).toEqual([]);
});

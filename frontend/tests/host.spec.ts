import { expect, test, type Page } from '@playwright/test';
import { html, ORIGIN, pill, serve } from './fixture';

/** Rules a page may have that would reach anything put into it the usual way. */
const HOSTILE = `<style>
* { box-sizing: content-box !important; font: italic 30px/3 serif; letter-spacing: 4px; color: red; }
div, span, button, svg { display: block; margin: 7px; padding: 9px; border: 3px dashed lime; }
button { background: yellow; text-transform: uppercase; width: 200px; }
svg { width: 80px !important; height: 80px !important; fill: red; stroke: blue; }
[role], [title], [aria-label] { outline: 5px solid purple; }
body > :last-child, html > :last-child, :last-child { text-decoration: underline; }
:first-child { font-weight: 900; } body > * + * { margin-top: 13px; }
:root { --surface: red; --ink: lime; }
</style>`;

const PAGE = `<main id="app"><header><h1>Orders</h1><nav><a href="/">Home</a> <a href="/orders">Orders</a></nav></header>
<section><p class="lead">Twelve orders <span>this week</span>.</p><button type="button">New order</button>
<ul><li>First</li><li>Second</li><li>Third</li></ul><table><tr><th>No.</th><td>7</td></tr></table>
<svg viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg><div><div>nested</div></div></section></main>`;

/** Every computed style of every element of the page outside the launcher, and what else it has. */
async function snapshot(page: Page) {
    return page.evaluate(() => {
        const elements = [...document.querySelectorAll('*')].filter(
            (element) => element.localName !== 'laravel-rust-devtools',
        );
        return {
            styles: elements.map((element) => {
                const style = getComputedStyle(element);
                return `${element.localName}: ${[...style].map((name) => `${name}=${style.getPropertyValue(name)}`).join(';')}`;
            }),
            sheets: document.styleSheets.length,
            adopted: document.adoptedStyleSheets.length,
            bodyChildren: document.body.childElementCount,
            globals: Object.keys(window).sort(),
            classes: [document.documentElement.className, document.body.className],
        };
    });
}

test('the page looks the same to itself with the launcher as without', async ({ page }) => {
    const { asked } = await serve(page, {
        pages: { '/without': html(PAGE, { head: HOSTILE, trace: null }), '/with': html(PAGE, { head: HOSTILE }) },
        traces: { page: { name: 'GET /with' } },
    });

    await page.goto(`${ORIGIN}/without`);
    const without = await snapshot(page);
    await page.goto(`${ORIGIN}/with`);
    await expect(pill(page)).toContainText('/with');
    const withLauncher = await snapshot(page);

    expect(withLauncher).toEqual(without);
    expect(asked).toEqual(['page']);
});

test('the pill looks the same on a page with rules of its own', async ({ page }) => {
    const shot = async (head: string) => {
        // The page keeps to its top, so the glass shows the same plain background behind the pill.
        const top = `<div style="height: 120px; overflow: hidden">${PAGE}</div>`;
        await serve(page, {
            pages: { '/': html(top, { head }) },
            traces: { page: { name: 'GET /', queries: ['a', 'a'] } },
        });
        await page.goto(`${ORIGIN}/`);
        await expect(pill(page)).toContainText('84');
        // Custom properties inherit into a shadow root; the pill sets each one it uses itself.
        const styles = await page.evaluate(() =>
            [...(document.querySelector('laravel-rust-devtools')?.shadowRoot?.querySelectorAll('*') ?? [])].map(
                (element) => {
                    const style = getComputedStyle(element);
                    return [...style]
                        .filter((name) => !name.startsWith('--'))
                        .map((name) => `${name}=${style.getPropertyValue(name)}`)
                        .join(';');
                },
            ),
        );
        const host = await page.evaluate(() => {
            const style = getComputedStyle(document.querySelector('laravel-rust-devtools') as Element);
            return [style.position, style.zIndex, style.transform, style.filter, style.display].join(' ');
        });
        await page.unroute(`${ORIGIN}/**`);
        return { styles, host, image: await pill(page).screenshot({ animations: 'disabled' }) };
    };

    const clean = await shot('');
    const hostile = await shot(
        `${HOSTILE}<style>laravel-rust-devtools { transform: scale(2); filter: blur(4px); display: none; position: static; }</style>`,
    );

    expect(hostile.styles).toEqual(clean.styles);
    expect(hostile.host).toBe('fixed 2147483647 none none block');
    expect(hostile.host).toBe(clean.host);
    await test.info().attach('clean', { body: clean.image, contentType: 'image/png' });
    await test.info().attach('hostile', { body: hostile.image, contentType: 'image/png' });
    expect(hostile.image.equals(clean.image)).toBe(true);
});

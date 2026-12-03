import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';

// Whatever a trace holds is someone else's text: the panel only ever sets it as text. oxlint has
// no rule for these (react/no-danger, no-restricted-properties), so this test reads the sources.
const MARKUP =
    /dangerouslySetInnerHTML|innerHTML|outerHTML|insertAdjacentHTML|setHTMLUnsafe|parseHTMLUnsafe|DOMParser|parseFromString|document\.write|srcdoc|createContextualFragment/;
const ROOT = decodeURIComponent(new URL('../src/panel', import.meta.url).pathname);

function sources(directory: string): string[] {
    return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
        const path = join(directory, entry.name);
        return entry.isDirectory() ? sources(path) : [path];
    });
}

test('the panel never parses text as markup', () => {
    const files = sources(ROOT);
    expect(files.length).toBeGreaterThan(0);
    for (const file of files) {
        expect(readFileSync(file, 'utf8'), file).not.toMatch(MARKUP);
    }
});

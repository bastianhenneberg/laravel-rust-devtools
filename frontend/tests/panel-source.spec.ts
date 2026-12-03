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

// shadcn adds whole component files; what the panel doesn't use of them goes again.
test('every export of the panel’s code is used by another file', () => {
    const files = [...sources(ROOT), ...sources(join(ROOT, '..', 'launcher')), join(ROOT, '..', 'protocol.ts')];
    const texts = new Map(files.map((file) => [file, readFileSync(file, 'utf8')]));
    const unused: string[] = [];
    for (const [file, text] of texts) {
        const names = [
            ...[...text.matchAll(/export (?:const|function|type|interface|class) (\w+)/g)].map((match) => match[1]),
            ...[...text.matchAll(/export \{([^}]*)\}/g)].flatMap((match) =>
                (match[1] ?? '').split(',').map((name) => name.trim()),
            ),
        ].filter((name): name is string => Boolean(name));
        for (const name of names) {
            // Another module can only use it through an import.
            const imported = new RegExp(`import\\s+(?:type\\s+)?\\{[^}]*\\b${name}\\b[^}]*\\}\\s+from`);
            const used = [...texts].some(([other, body]) => other !== file && imported.test(body));
            if (!used) {
                unused.push(`${file.slice(ROOT.length - 'panel'.length)}: ${name}`);
            }
        }
    }

    expect(unused).toEqual([]);
});

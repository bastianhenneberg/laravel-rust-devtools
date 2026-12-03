import { expect, test } from '@playwright/test';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { built } from './fixture';

const NOTICES = readFileSync(built('THIRD-PARTY-LICENSES.txt'), 'utf8');
const SECTIONS = NOTICES.split(`\n${'-'.repeat(80)}\n`).slice(1);
const LISTED = new Set(SECTIONS.map((section) => section.trim().split(' ')[0]));
const ROOT = new URL('..', import.meta.url).pathname;

function sources(dir: string): string[] {
    return readdirSync(dir).flatMap((name) => {
        const path = join(dir, name);
        return statSync(path).isDirectory() ? sources(path) : /\.tsx?$/.test(name) ? [path] : [];
    });
}

/** The packages the launcher's and the panel's code imports at run time, not only for its types. */
function imported(): Set<string> {
    const found = new Set<string>();
    for (const file of sources(join(ROOT, 'src'))) {
        for (const [, kind, specifier] of readFileSync(file, 'utf8').matchAll(
            /import\s+(type\s+)?[^'"]*?from\s+'([^'.@/][^']*|@[^/'][^']*)'/g,
        )) {
            if (!kind && specifier && !specifier.startsWith('@/')) {
                found.add(specifier.match(/^(@[^/]+\/[^/]+|[^/]+)/)?.[1] ?? specifier);
            }
        }
    }
    return found;
}

test('every licence the notices hold has its text', () => {
    expect(SECTIONS.length).toBeGreaterThan(0);
    for (const section of SECTIONS) {
        expect(section, section.slice(0, 80)).toMatch(/Copyright|Apache License/);
        expect(section, section.slice(0, 80)).toMatch(
            /\((MIT|ISC|Apache-2\.0|0BSD|BSD-[23]-Clause)\), in (launcher\.js|panel\.js|panel\.css)/,
        );
    }
});

// The build writes the notices from what it bundles, and CI holds `dist` to the build; this test
// catches notices left behind when the code imports a package they don't name.
test('each package the code imports at run time is in the notices, or the packages it is made of', () => {
    const missing = [...imported()].filter((name) => {
        if (LISTED.has(name)) {
            return false;
        }
        const manifest = JSON.parse(readFileSync(join(ROOT, 'node_modules', name, 'package.json'), 'utf8')) as {
            dependencies?: Record<string, string>;
        };
        return !Object.keys(manifest.dependencies ?? {}).some((dependency) => LISTED.has(dependency));
    });

    expect(imported().size).toBeGreaterThan(5);
    expect(missing).toEqual([]);
});

test('the panel’s script names where its licences are; the launcher holds none of others', () => {
    expect(readFileSync(built('panel.js'), 'utf8')).toMatch(
        /^\/\*! Licences of the code bundled here: THIRD-PARTY-LICENSES\.txt \*\//,
    );
    expect(NOTICES).not.toMatch(/, in [^\n]*launcher\.js/);
});

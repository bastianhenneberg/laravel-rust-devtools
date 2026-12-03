import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import type { Plugin } from 'vite';

/** Where the notices go, next to the files whose code they cover. */
export const NOTICES = 'THIRD-PARTY-LICENSES.txt';

interface Package {
    name: string;
    version: string;
    license: string;
    author?: string | { name?: string };
}

/** The directory of the package that holds `file`, if it came from `node_modules`. */
function packageDir(file: string): string | null {
    const match = file.match(/^(.*\/node_modules\/(?:@[^/]+\/)?[^/]+)\//);

    return match?.[1] ?? null;
}

/**
 * The package's own licence text; for an MIT or ISC package that ships none, the licence it names,
 * with the author its manifest gives as the holder.
 */
function text(dir: string, manifest: Package): string | null {
    const file = readdirSync(dir).find((name) => /^(licen[cs]e|copying)(\.(md|txt))?$/i.test(name));
    if (file) {
        return readFileSync(join(dir, file), 'utf8').trim();
    }
    const author = typeof manifest.author === 'string' ? manifest.author : manifest.author?.name;
    if (!author) {
        return null;
    }
    if (manifest.license === 'MIT') {
        return `MIT License\n\nCopyright (c) ${author}\n\n${MIT}`;
    }
    if (manifest.license === 'ISC') {
        return `ISC License\n\nCopyright (c) ${author}\n\n${ISC}`;
    }

    return null;
}

/**
 * Writes the licences of the third-party code in the build's files into `NOTICES`, and points each
 * script that holds some to it: every package
 * of which some code remains after tree-shaking, as the bundle says, and Tailwind for the
 * stylesheet whose banner names it. A package without a licence text stops the build.
 */
export function licenses(): Plugin {
    return {
        name: 'laravel-rust-devtools:licenses',
        apply: 'build',
        generateBundle(_options, bundle) {
            const packages = new Map<string, { manifest: Package; dir: string; files: Set<string> }>();
            const add = (dir: string, file: string) => {
                const manifest = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8')) as Package;
                const key = `${manifest.name}@${manifest.version}`;
                const known = packages.get(key) ?? { manifest, dir, files: new Set<string>() };
                known.files.add(file);
                packages.set(key, known);
            };
            for (const output of Object.values(bundle)) {
                if (output.type === 'chunk') {
                    let foreign = false;
                    for (const [id, module] of Object.entries(output.modules)) {
                        const dir = packageDir(id);
                        if (dir && module.renderedLength > 0) {
                            add(dir, output.fileName);
                            foreign = true;
                        }
                    }
                    // After minifying, which drops comments: a script with others' code says where their licences are.
                    if (foreign) {
                        output.code = `/*! Licences of the code bundled here: ${NOTICES} */\n${output.code}`;
                    }
                } else if (String(output.source).includes('/*! tailwindcss')) {
                    const resolved = import.meta.resolve('tailwindcss/package.json');
                    add(dirname(decodeURIComponent(new URL(resolved).pathname)), output.fileName);
                }
            }

            const sections = [...packages.values()]
                .sort((a, b) => a.manifest.name.localeCompare(b.manifest.name))
                .map(({ manifest, dir, files }) => {
                    const licence = text(dir, manifest);
                    if (licence === null) {
                        this.error(`${manifest.name} ${manifest.version} is bundled, but ships no licence text`);
                    }
                    return [
                        `${manifest.name} ${manifest.version} (${manifest.license}), in ${[...files].sort().join(', ')}`,
                        '',
                        licence,
                    ].join('\n');
                });

            this.emitFile({
                type: 'asset',
                fileName: NOTICES,
                source: [HEADER, ...sections].join(`\n\n${'-'.repeat(80)}\n\n`) + '\n',
            });
        },
    };
}

const HEADER =
    'Third-party software in the built files of laravel-rust-devtools\n\n' +
    'launcher.js, panel.js and panel.css hold code of the packages below, each under its own\n' +
    'licence. The rest of them is laravel-rust-devtools’ own, under its licence. This file is\n' +
    'written by the build (frontend/licenses.ts); do not edit it.';

const MIT =
    'Permission is hereby granted, free of charge, to any person obtaining a copy of this software\n' +
    'and associated documentation files (the "Software"), to deal in the Software without\n' +
    'restriction, including without limitation the rights to use, copy, modify, merge, publish,\n' +
    'distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the\n' +
    'Software is furnished to do so, subject to the following conditions:\n\n' +
    'The above copyright notice and this permission notice shall be included in all copies or\n' +
    'substantial portions of the Software.\n\n' +
    'THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING\n' +
    'BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND\n' +
    'NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,\n' +
    'DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\n' +
    'OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.';

const ISC =
    'Permission to use, copy, modify, and/or distribute this software for any purpose with or\n' +
    'without fee is hereby granted, provided that the above copyright notice and this permission\n' +
    'notice appear in all copies.\n\n' +
    'THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS\n' +
    'SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE\n' +
    'AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES\n' +
    'WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT,\n' +
    'NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE\n' +
    'OF THIS SOFTWARE.';

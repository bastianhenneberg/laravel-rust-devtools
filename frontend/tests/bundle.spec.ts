import { readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { expect, test } from '@playwright/test';
import { built } from './fixture';

// What each built file may weigh, gzipped at the highest level, in bytes. A file over its limit
// loses a library, not its limit (plan §10.17).
const LIMITS = { 'launcher.js': 7_000, 'panel.js': 120_000, 'panel.css': 15_000 };

for (const [file, limit] of Object.entries(LIMITS)) {
    test(`${file} stays within ${limit} bytes gzipped`, () => {
        const size = gzipSync(readFileSync(built(file)), { level: 9 }).length;
        test.info().annotations.push({ type: 'gzip', description: `${file}: ${size} bytes` });
        expect(size).toBeLessThanOrEqual(limit);
    });
}

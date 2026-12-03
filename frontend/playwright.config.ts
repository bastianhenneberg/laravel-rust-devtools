import { defineConfig } from '@playwright/test';

// The tests serve their pages themselves (`page.route`): no server, no network.
export default defineConfig({
    testDir: 'tests',
    outputDir: 'test-results/output',
    fullyParallel: true,
    reporter: 'list',
    use: { browserName: 'chromium', headless: true, viewport: { width: 1440, height: 900 } },
});

import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite';
import { licenses } from './licenses';

// The launcher and the panel are built into the crate, where the application serves them from
// memory: one file each, with fixed names, that applications need no Node to get.
export default defineConfig({
    plugins: [tailwindcss(), licenses()],
    resolve: { alias: { '@': decodeURIComponent(new URL('src/panel', import.meta.url).pathname) } },
    oxc: { jsx: { runtime: 'automatic' } },
    build: {
        outDir: '../crates/laravel-rust-devtools/dist',
        emptyOutDir: true,
        target: 'es2022',
        modulePreload: false,
        cssCodeSplit: true,
        rolldownOptions: {
            input: { launcher: 'src/launcher/index.ts', panel: 'src/panel/main.tsx' },
            output: {
                format: 'es',
                entryFileNames: '[name].js',
                assetFileNames: '[name][extname]',
            },
            // Radix marks its modules "use client" for React Server Components; the panel has none.
            onLog(level, log, handler) {
                if (log.code !== 'MODULE_LEVEL_DIRECTIVE') {
                    handler(level, log);
                }
            },
        },
    },
});

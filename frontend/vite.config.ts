import { defineConfig } from 'vite';

// The launcher is built into the crate, where the application serves it from memory: one file,
// with a fixed name, that applications need no Node to get.
export default defineConfig({
    build: {
        outDir: '../crates/laravel-rust-devtools/dist',
        emptyOutDir: true,
        target: 'es2022',
        modulePreload: false,
        rolldownOptions: {
            input: 'src/launcher/index.ts',
            output: { format: 'es', entryFileNames: 'launcher.js' },
        },
    },
});

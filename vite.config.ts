import tailwindcss from '@tailwindcss/vite';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';
import { designTokens } from './vite/design-tokens';

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'storage/**', 'target/**'],
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**', 'resources/css/tokens.css'],
    },
    plugins: lazyPlugins(() => [
        designTokens(),
        laravel({
            input: ['resources/css/app.css', 'resources/js/admin.js'],
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        tailwindcss(),
    ]),
    server: {
        // Listen on every interface so a browser on the VM host can reach it through a port forward...
        host: '0.0.0.0',
        origin: 'http://localhost:5173',
        cors: { origin: 'http://localhost:8000' },
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});

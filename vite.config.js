import { resolve } from 'node:path';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

const host = process.env.TAURI_DEV_HOST;
export default defineConfig({
  plugins: [svelte({ configFile: false })],
  resolve: {
    preserveSymlinks: process.env.GP_VITE_LINK === '1',
    alias: { $lib: resolve('src/lib') },
  },
  build: { outDir: 'build', target: 'es2022' },
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 5174 } : undefined,
    watch: { ignored: ['**/src-tauri/**', '**/test-results/**'] },
  },
});

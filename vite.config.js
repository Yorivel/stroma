/// <reference types="vitest/config" />
import { defineConfig } from 'vite';
import { sveltekit } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import adapter from '@sveltejs/adapter-static';

const host = process.env.TAURI_DEV_HOST;

// Monaco's stylesheets (src/lib/editor/) share their class names with Stroma's own lists and icons, both being VS Code's:
// they apply inside the text editor's box only. Its icon font is left out, Stroma has the same.
// (Vite 8 pre-bundles dependencies with their stylesheets left as imports, so this transform sees them all.)
const MONACO_CSS = /[\\/]monaco-editor[\\/].*\.css$/;
const inEditor = (/** @type {string} */ id, /** @type {string} */ css) =>
  id.endsWith('codicon.css') ? '' : `@scope (.monaco-box) {\n${css}\n}`;
/** @type {import('vite').Plugin} */
const monacoStyles = {
  name: 'monaco-styles',
  enforce: 'pre',
  transform: (css, id) => (MONACO_CSS.test(id) ? { code: inEditor(id, css), map: null } : undefined),
};

// Monaco's JSON support starts its worker through internal/common/workers.js, which also imports nearly every editor
// feature for their side effects. Loaded late (as the first JSON file opens), those register after the editor's
// services were made, and the ones needing a service Stroma never loads fail ("depends on UNKNOWN service
// ICodeLensCache"); the rest would add features Stroma didn't choose (monaco.ts picks them). Only the worker code stays.
const MONACO_WORKERS = /[\\/]monaco-editor[\\/]esm[\\/]vs[\\/]internal[\\/]common[\\/]workers\.js$/;
/** @type {import('vite').Plugin} */
const monacoWorkersOnly = {
  name: 'monaco-workers-only',
  enforce: 'pre',
  transform: (code, id) =>
    MONACO_WORKERS.test(id) ? { code: code.replace(/^import '[^']+';\r?\n/gm, ''), map: null } : undefined,
};

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [
    monacoStyles,
    monacoWorkersOnly,
    // Tauri has no Node.js server for server-side rendering, so the static adapter puts the site in SPA mode with a
    // fallback to index.html (https://svelte.dev/docs/kit/single-page-apps, https://v2.tauri.app/start/frontend/sveltekit/).
    sveltekit({
      preprocess: vitePreprocess(),
      adapter: adapter({ fallback: 'index.html' }),
    }),
  ],

  // Unit tests (npm test): the interface's pure modules, next to them as *.test.ts.
  test: {
    include: ['src/**/*.test.ts'],
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available. 5173 rather than Tauri's usual 1420: Windows
  //    (Hyper-V / WinNAT) reserves random port blocks at start-up, and 1342-1441 was one of them (2026-11-19);
  //    `netsh interface ipv4 show excludedportrange protocol=tcp` lists them. Keep devUrl in tauri.conf.json the same.
  server: {
    port: 5173,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 5174,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ['**/src-tauri/**', '**/tools/**'],
    },
  },
}));

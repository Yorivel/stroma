/// <reference types="vitest/config" />
import { defineConfig } from 'vite';
import { sveltekit } from '@sveltejs/kit/vite';

const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [sveltekit()],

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

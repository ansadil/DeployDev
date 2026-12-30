/**
 * @file Vite configuration for the DeployDev frontend.
 *
 * Uses the `app/` folder as Vite root so every frontend module lives under the
 * JSDoc rule's `app/**` scope. Tailwind CSS is compiled locally through the
 * official Vite plugin and all fonts/icons are bundled from local packages.
 *
 * @module vite.config
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T02:00:47Z
 *
 * @changelog
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created Vite config with local Tailwind v4 build and Tauri dev server settings
 */
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'
import { fileURLToPath, URL } from 'node:url'

export default defineConfig({
  root: 'app',
  plugins: [vue(), tailwindcss()],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./app', import.meta.url)),
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1',
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  build: {
    target: 'esnext',
    outDir: 'dist',
    emptyOutDir: true,
  },
})

/**
 * @file Ambient TypeScript declarations for Vue single-file components.
 *
 * Declares the `*.vue` module shape so TypeScript can import Vue components
 * without type errors and exposes Vite client types to the frontend.
 *
 * @module env
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-30T10:00:00Z
 *
 * @changelog
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added Vue SFC ambient declarations for the Vite app entry
 */
/// <reference types="vite/client" />

declare module '*.vue' {
  import type { DefineComponent } from 'vue'
  const component: DefineComponent<Record<string, unknown>, Record<string, unknown>, unknown>
  export default component
}

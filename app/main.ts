/**
 * @file Frontend bootstrap for the DeployDev desktop UI.
 *
 * Creates the Vue application, installs Pinia and the router, loads globally
 * bundled local fonts and Tailwind-compiled styles, and mounts the app shell.
 *
 * @module main
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T02:00:47Z
 *
 * @changelog
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created Vue bootstrap with Pinia, router and local font imports
 */
import { createApp } from 'vue'
import { createPinia } from 'pinia'
import '@fontsource-variable/inter'
import '@fontsource-variable/jetbrains-mono'
import './assets/css/main.css'
import App from './App.vue'
import { router } from './router'

/**
 * Creates and mounts the root Vue application.
 *
 * @returns {void}
 */
function bootstrap(): void {
  const app = createApp(App)
  app.use(createPinia())
  app.use(router)
  app.mount('#app')
}

bootstrap()

/**
 * @file Vue Router configuration for the DeployDev desktop workspace.
 *
 * Uses hash history for reliable routing inside the Tauri webview and maps
 * every top-level view (dashboard, hosts, projects, settings) plus detail
 * routes for hosts and projects. Static routes carry tab metadata (title,
 * Material Design icon, closability) consumed by the MDI workspace store.
 *
 * @module router
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Switched route tab metadata to translation keys so workspace tabs follow the active language
 *   - 2026-12-31T07:42:00Z | by AI Agent | Added global navigation guard that prompts to save or discard unsaved edits before leaving a route
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Added tab metadata (title, icon, closable) to static routes
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added hash router with dashboard, host, project and settings routes
 */
import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router'
import { mdiCogOutline, mdiLayersOutline, mdiServer, mdiViewDashboardOutline } from '@mdi/js'
import { useUnsavedGuardStore } from '@/stores/guards'

/** Application route table. */
const routes: RouteRecordRaw[] = [
  {
    path: '/',
    name: 'dashboard',
    component: () => import('@/views/DashboardView.vue'),
    meta: { titleKey: 'common.nav.dashboard', icon: mdiViewDashboardOutline, closable: false },
  },
  {
    path: '/hosts',
    name: 'hosts',
    component: () => import('@/views/HostsView.vue'),
    meta: { titleKey: 'common.nav.hosts', icon: mdiServer, closable: true },
  },
  {
    path: '/hosts/:id',
    name: 'host',
    component: () => import('@/views/HostDetailView.vue'),
    meta: { titleKey: 'common.nav.host', icon: mdiServer, closable: true },
  },
  {
    path: '/projects',
    name: 'projects',
    component: () => import('@/views/ProjectsView.vue'),
    meta: { titleKey: 'common.nav.projects', icon: mdiLayersOutline, closable: true },
  },
  {
    path: '/projects/:id',
    name: 'project',
    component: () => import('@/views/ProjectDetailView.vue'),
    meta: { titleKey: 'common.nav.project', icon: mdiLayersOutline, closable: true },
  },
  {
    path: '/settings',
    name: 'settings',
    component: () => import('@/views/SettingsView.vue'),
    meta: { titleKey: 'common.nav.settings', icon: mdiCogOutline, closable: true },
  },
  {
    path: '/:pathMatch(.*)*',
    redirect: '/',
  },
]

/** Configured application router. */
export const router = createRouter({
  history: createWebHashHistory(),
  routes,
})

/**
 * Blocks route changes while any mounted editor or form holds unsaved changes.
 *
 * Same-path navigations (query/hash updates) keep the current view mounted and
 * therefore never lose drafts, so they are allowed through. Navigating to a
 * different path asks the unsaved-guard store to prompt with "Stay" or
 * "Save & go"; navigation proceeds only when the prompt resolves true.
 */
router.beforeEach(async (to, from) => {
  if (to.path === from.path) return true
  const guards = useUnsavedGuardStore()
  if (guards.consumeNavigationBypass()) return true
  return guards.confirmLeave()
})

/**
 * Synchronizes the MDI workspace tab for a route using its static metadata.
 *
 * @param {string} path - Current route path.
 * @param {{ titleKey?: unknown; icon?: unknown; closable?: unknown }} meta - Route meta record.
 * @returns {void}
 */
export function syncRouteTab(
  path: string,
  meta: { titleKey?: unknown; icon?: unknown; closable?: unknown },
): void {
  if (typeof meta.titleKey !== 'string' || typeof meta.icon !== 'string') return
  // Lazy import avoids a circular dependency between the router and the store.
  void import('@/stores/workspace').then(({ useWorkspaceStore }) => {
    const workspace = useWorkspaceStore()
    workspace.open({
      path,
      title: '',
      titleKey: meta.titleKey as string,
      icon: meta.icon as string,
      closable: meta.closable !== false,
    })
  })
}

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
 * @lastModified 2026-12-31T02:00:47Z
 *
 * @changelog
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Added tab metadata (title, icon, closable) to static routes
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added hash router with dashboard, host, project and settings routes
 */
import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router'
import { mdiCogOutline, mdiLayersOutline, mdiServer, mdiViewDashboardOutline } from '@mdi/js'

/** Application route table. */
const routes: RouteRecordRaw[] = [
  {
    path: '/',
    name: 'dashboard',
    component: () => import('@/views/DashboardView.vue'),
    meta: { title: 'Dashboard', icon: mdiViewDashboardOutline, closable: false },
  },
  {
    path: '/hosts',
    name: 'hosts',
    component: () => import('@/views/HostsView.vue'),
    meta: { title: 'Hosts', icon: mdiServer, closable: true },
  },
  {
    path: '/hosts/:id',
    name: 'host',
    component: () => import('@/views/HostDetailView.vue'),
    meta: { title: 'Host', icon: mdiServer, closable: true },
  },
  {
    path: '/projects',
    name: 'projects',
    component: () => import('@/views/ProjectsView.vue'),
    meta: { title: 'Projects', icon: mdiLayersOutline, closable: true },
  },
  {
    path: '/projects/:id',
    name: 'project',
    component: () => import('@/views/ProjectDetailView.vue'),
    meta: { title: 'Project', icon: mdiLayersOutline, closable: true },
  },
  {
    path: '/settings',
    name: 'settings',
    component: () => import('@/views/SettingsView.vue'),
    meta: { title: 'Settings', icon: mdiCogOutline, closable: true },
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
 * Synchronizes the MDI workspace tab for a route using its static metadata.
 *
 * @param {string} path - Current route path.
 * @param {{ title?: unknown; icon?: unknown; closable?: unknown }} meta - Route meta record.
 * @returns {void}
 */
export function syncRouteTab(
  path: string,
  meta: { title?: unknown; icon?: unknown; closable?: unknown },
): void {
  if (typeof meta.title !== 'string' || typeof meta.icon !== 'string') return
  // Lazy import avoids a circular dependency between the router and the store.
  void import('@/stores/workspace').then(({ useWorkspaceStore }) => {
    const workspace = useWorkspaceStore()
    workspace.open({
      path,
      title: meta.title as string,
      icon: meta.icon as string,
      closable: meta.closable !== false,
    })
  })
}

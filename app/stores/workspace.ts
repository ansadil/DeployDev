/**
 * @file MDI workspace store managing open document tabs.
 *
 * Tracks open documents (dashboard, hosts, projects, settings) as closable
 * tabs with Material Design icons and keeps the active tab in sync with the
 * Vue router. Closing the active tab navigates to the nearest remaining tab.
 *
 * @module stores/workspace
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T01:03:26Z
 *
 * @changelog
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added reset action to clear open document tabs when the app locks
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added MDI document tab store with open, update, close and activate actions
 */
import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { Router } from 'vue-router'
import { mdiViewDashboardOutline } from '@mdi/js'

/** A single open document tab in the MDI workspace. */
export interface WorkspaceTab {
  /** Route path identifying the document. */
  path: string
  /** Tab label. */
  title: string
  /** Material Design icon path. */
  icon: string
  /** Whether the tab can be closed. */
  closable: boolean
}

/**
 * Workspace tab store.
 *
 * @returns {object} Tab state and navigation actions.
 */
export const useWorkspaceStore = defineStore('workspace', () => {
  /** Open tabs, dashboard pinned first. */
  const tabs = ref<WorkspaceTab[]>([
    { path: '/', title: 'Dashboard', icon: mdiViewDashboardOutline, closable: false },
  ])
  /** Path of the currently active tab. */
  const activePath = ref('/')

  /**
   * Marks a path as active without changing the tab list.
   *
   * @param {string} path - Current route path.
   * @returns {void}
   */
  function setActive(path: string): void {
    activePath.value = path
  }

  /**
   * Opens a document tab or updates its title/icon when already present.
   *
   * @param {WorkspaceTab} tab - Tab descriptor.
   * @returns {void}
   */
  function open(tab: WorkspaceTab): void {
    const existing = tabs.value.find((t) => t.path === tab.path)
    if (existing) {
      existing.title = tab.title
      existing.icon = tab.icon
    } else {
      tabs.value.push({ ...tab })
    }
    activePath.value = tab.path
  }

  /**
   * Updates the title and icon of an existing tab without activating it.
   *
   * @param {string} path - Tab path.
   * @param {string} title - New title.
   * @param {string} [icon] - New icon path.
   * @returns {void}
   */
  function updateTab(path: string, title: string, icon?: string): void {
    const existing = tabs.value.find((t) => t.path === path)
    if (existing) {
      existing.title = title
      if (icon) existing.icon = icon
    }
  }

  /**
   * Closes a tab and navigates to the nearest remaining tab when it was active.
   *
   * @param {string} path - Tab path to close.
   * @param {Router} router - Router used for navigation.
   * @returns {Promise<void>} Resolves after navigation settles.
   */
  async function close(path: string, router: Router): Promise<void> {
    const index = tabs.value.findIndex((t) => t.path === path)
    if (index === -1 || !tabs.value[index].closable) return
    const wasActive = activePath.value === path
    tabs.value.splice(index, 1)
    if (wasActive) {
      const nextTab = tabs.value[Math.min(index, tabs.value.length - 1)] ?? tabs.value[0]
      await router.push(nextTab.path)
    }
  }

  /**
   * Closes every closable tab except the given one.
   *
   * @param {string} path - Tab path to keep.
   * @returns {void}
   */
  function closeOthers(path: string): void {
    tabs.value = tabs.value.filter((t) => !t.closable || t.path === path)
  }

  /**
   * Clears every open document tab and returns to the pinned dashboard tab.
   *
   * @returns {void}
   */
  function reset(): void {
    tabs.value = [
      { path: '/', title: 'Dashboard', icon: mdiViewDashboardOutline, closable: false },
    ]
    activePath.value = '/'
  }

  return { tabs, activePath, setActive, open, updateTab, close, closeOthers, reset }
})

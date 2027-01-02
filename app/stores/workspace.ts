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
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Stored translation keys on workspace tabs so the pinned dashboard and static tab labels follow the active language
 *   - 2026-12-31T07:42:00Z | by AI Agent | Deferred removing an active tab until its navigation succeeds so unsaved-change prompts can cancel closing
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
  /** Tab label used when no translation key is set. */
  title: string
  /** Optional i18n key for a translatable tab label. */
  titleKey?: string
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
    {
      path: '/',
      title: '',
      titleKey: 'common.nav.dashboard',
      icon: mdiViewDashboardOutline,
      closable: false,
    },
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
      existing.titleKey = tab.titleKey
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
      existing.titleKey = undefined
      if (icon) existing.icon = icon
    }
  }

  /**
   * Closes a tab and navigates to the nearest remaining tab when it was active.
   *
   * When the closed tab is the active one, navigation runs first so the router's
   * unsaved-changes guard can cancel the close (keeping the tab in place) if the
   * user chooses to stay. The tab is removed only after navigation succeeds.
   *
   * @param {string} path - Tab path to close.
   * @param {Router} router - Router used for navigation.
   * @returns {Promise<void>} Resolves after navigation settles.
   */
  async function close(path: string, router: Router): Promise<void> {
    const index = tabs.value.findIndex((t) => t.path === path)
    if (index === -1 || !tabs.value[index].closable) return
    if (activePath.value !== path) {
      tabs.value.splice(index, 1)
      return
    }
    const remaining = tabs.value.filter((t) => t.path !== path)
    const nextTab = remaining[Math.min(index, remaining.length - 1)] ?? remaining[0]
    if (!nextTab) return
    const failure = await router.push(nextTab.path)
    if (failure) return
    const freshIndex = tabs.value.findIndex((t) => t.path === path)
    if (freshIndex !== -1) tabs.value.splice(freshIndex, 1)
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
      {
        path: '/',
        title: '',
        titleKey: 'common.nav.dashboard',
        icon: mdiViewDashboardOutline,
        closable: false,
      },
    ]
    activePath.value = '/'
  }

  return { tabs, activePath, setActive, open, updateTab, close, closeOthers, reset }
})

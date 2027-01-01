/**
 * @file Pinia store for global app data: settings, hosts, summaries and projects.
 *
 * Caches the settings, host list and project list shared across views and
 * exposes actions to refresh host availability and recent deployment activity.
 *
 * @module stores/app
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Added persisted language state applied on settings load and save, and localized the unknown host fallback label
 *   - 2027-01-01T10:21:19Z | by AI Agent | Added persisted theme state and applied the color theme alongside the accent on settings load and save
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added app lock state, unlock gating, sensitive data clearing on lock and password management actions
 *   - 2026-12-30T22:32:46Z | by Eng.Adel Agent | Deduplicated in-flight host summary probes per host so slow SSH hosts are not probed concurrently
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added global app store with settings, host summaries, projects and recent deployments
 */
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import * as api from '@/lib/api'
import { setLocale, t } from '@/i18n'
import type { AppLockState, AppSettings, DeploymentSummary, Host, HostSummary, Project } from '@/lib/types'

/** Default settings used before the backend responds. */
const defaultSettings: AppSettings = {
  baseDir: '~/deploydev',
  pollInterval: 5000,
  accent: 'cyan',
  theme: 'dark',
  language: 'en',
  logLines: 300,
  confirmDestructive: true,
}

/**
 * Global application store.
 *
 * @returns {object} Reactive state and actions.
 */
export const useAppStore = defineStore('app', () => {
  /** Persisted application settings. */
  const settings = ref<AppSettings>({ ...defaultSettings })
  /** Whether settings have been loaded at least once. */
  const settingsLoaded = ref(false)
  /** App lock status and whether the session is currently locked. */
  const lockState = ref<AppLockState>({ enabled: false, locked: false })
  /** Whether the initial lock state probe has completed. */
  const lockReady = ref(false)
  /** True when app lock is configured and the session is locked. */
  const locked = computed(() => lockState.value.enabled && lockState.value.locked)
  /** All configured hosts. */
  const hosts = ref<Host[]>([])
  /** Host availability summaries keyed by host id. */
  const summaries = ref<Record<string, HostSummary>>({})
  /** All projects. */
  const projects = ref<Project[]>([])
  /** Recent deployment activity across projects. */
  const recentDeployments = ref<DeploymentSummary[]>([])
  /** In-flight summary probes keyed by host id so overlapping callers share one request. */
  const summaryInflight = new Map<string, Promise<HostSummary | undefined>>()

  /** Lookup map of hosts by id. */
  const hostMap = computed<Record<string, Host>>(() => {
    const map: Record<string, Host> = {}
    for (const host of hosts.value) map[host.id] = host
    return map
  })

  /**
   * Applies the accent color setting to the document root.
   *
   * @returns {void}
   */
  function applyAccent(): void {
    document.documentElement.dataset.accent = settings.value.accent
  }

  /**
   * Applies the color theme setting (`dark` or `light`) to the document root.
   *
   * @returns {void}
   */
  function applyTheme(): void {
    document.documentElement.dataset.theme = settings.value.theme === 'light' ? 'light' : 'dark'
  }

  /**
   * Applies the interface language setting and document text direction.
   *
   * @returns {void}
   */
  function applyLanguage(): void {
    setLocale(settings.value.language === 'ar' ? 'ar' : 'en')
  }

  /**
   * Loads settings from the backend and applies the accent, theme and language.
   *
   * @returns {Promise<AppSettings>} Loaded settings.
   */
  async function loadSettings(): Promise<AppSettings> {
    settings.value = await api.getSettings()
    settingsLoaded.value = true
    applyAccent()
    applyTheme()
    applyLanguage()
    return settings.value
  }

  /**
   * Persists settings and updates local state.
   *
   * @param {AppSettings} next - New settings payload.
   * @returns {Promise<AppSettings>} Normalized saved settings.
   */
  async function saveSettings(next: AppSettings): Promise<AppSettings> {
    settings.value = await api.saveSettings(next)
    settingsLoaded.value = true
    applyAccent()
    applyTheme()
    applyLanguage()
    return settings.value
  }

  /**
   * Loads the app lock status so the shell can gate workspace data loading.
   *
   * @returns {Promise<AppLockState>} Current lock state.
   */
  async function loadLockState(): Promise<AppLockState> {
    lockState.value = await api.getAppLockState()
    lockReady.value = true
    return lockState.value
  }

  /**
   * Clears cached host, project and activity data from memory when locking.
   *
   * @returns {void}
   */
  function clearSensitiveData(): void {
    hosts.value = []
    summaries.value = {}
    projects.value = []
    recentDeployments.value = []
  }

  /**
   * Enables app lock with a new password and updates local state.
   *
   * @param {string} password - New app lock password.
   * @returns {Promise<AppLockState>} Updated lock state.
   */
  async function enableAppLock(password: string): Promise<AppLockState> {
    lockState.value = await api.enableAppLock(password)
    return lockState.value
  }

  /**
   * Replaces the app lock password after verifying the current one.
   *
   * @param {string} currentPassword - Existing app lock password.
   * @param {string} newPassword - Replacement password.
   * @returns {Promise<AppLockState>} Updated lock state.
   */
  async function changeAppLockPassword(
    currentPassword: string,
    newPassword: string,
  ): Promise<AppLockState> {
    lockState.value = await api.changeAppLockPassword(currentPassword, newPassword)
    return lockState.value
  }

  /**
   * Disables app lock after verifying the current password.
   *
   * @param {string} currentPassword - Existing app lock password.
   * @returns {Promise<AppLockState>} Updated lock state.
   */
  async function disableAppLock(currentPassword: string): Promise<AppLockState> {
    lockState.value = await api.disableAppLock(currentPassword)
    return lockState.value
  }

  /**
   * Locks the session and clears sensitive workspace data from memory.
   *
   * @returns {Promise<AppLockState>} Updated lock state.
   */
  async function lockNow(): Promise<AppLockState> {
    lockState.value = await api.lockApp()
    if (locked.value) clearSensitiveData()
    return lockState.value
  }

  /**
   * Unlocks the session with the app lock password.
   *
   * @param {string} password - App lock password.
   * @returns {Promise<AppLockState>} Updated lock state.
   */
  async function unlockApp(password: string): Promise<AppLockState> {
    lockState.value = await api.unlockApp(password)
    return lockState.value
  }

  /**
   * Loads the host list.
   *
   * @returns {Promise<Host[]>} Hosts.
   */
  async function loadHosts(): Promise<Host[]> {
    hosts.value = await api.listHosts()
    const valid = new Set(hosts.value.map((h) => h.id))
    for (const id of Object.keys(summaries.value)) {
      if (!valid.has(id)) delete summaries.value[id]
    }
    return hosts.value
  }

  /**
   * Refreshes the online summary of one host.
   *
   * When a probe for the same host is already in flight, the existing promise
   * is reused instead of opening another SSH connection, preventing unreachable
   * or slow hosts from piling up concurrent connection attempts.
   *
   * @param {string} hostId - Host identifier.
   * @returns {Promise<HostSummary|undefined>} Updated summary.
   */
  function refreshSummary(hostId: string): Promise<HostSummary | undefined> {
    const existing = summaryInflight.get(hostId)
    if (existing) return existing
    const probe = (async () => {
      try {
        const summary = await api.getHostSummary(hostId)
        if (!locked.value) summaries.value = { ...summaries.value, [hostId]: summary }
        return summary
      } catch (e) {
        const message = typeof e === 'string' ? e : String(e)
        if (locked.value) return undefined
        const offline: HostSummary = { online: false, version: null, error: message }
        summaries.value = { ...summaries.value, [hostId]: offline }
        return offline
      } finally {
        summaryInflight.delete(hostId)
      }
    })()
    summaryInflight.set(hostId, probe)
    return probe
  }

  /**
   * Refreshes summaries for every configured host in parallel.
   *
   * @returns {Promise<void>} Resolves when all probes finish.
   */
  async function refreshSummaries(): Promise<void> {
    await Promise.all(hosts.value.map((h) => refreshSummary(h.id)))
  }

  /**
   * Loads the project list.
   *
   * @returns {Promise<Project[]>} Projects.
   */
  async function loadProjects(): Promise<Project[]> {
    projects.value = await api.listProjects()
    return projects.value
  }

  /**
   * Loads recent deployment history for the dashboard.
   *
   * @param {number} limit - Maximum number of rows.
   * @returns {Promise<DeploymentSummary[]>} Recent deployments.
   */
  async function loadRecent(limit = 10): Promise<DeploymentSummary[]> {
    recentDeployments.value = await api.listRecentDeployments(limit)
    return recentDeployments.value
  }

  /**
   * Returns the display name of a host id.
   *
   * @param {string} hostId - Host identifier.
   * @returns {string} Host name or a fallback label.
   */
  function hostName(hostId: string): string {
    return hostMap.value[hostId]?.name ?? t('common.host.unknown')
  }

  return {
    settings,
    settingsLoaded,
    lockState,
    lockReady,
    locked,
    hosts,
    summaries,
    projects,
    recentDeployments,
    hostMap,
    applyAccent,
    applyTheme,
    applyLanguage,
    loadSettings,
    saveSettings,
    loadLockState,
    enableAppLock,
    changeAppLockPassword,
    disableAppLock,
    lockNow,
    unlockApp,
    loadHosts,
    refreshSummary,
    refreshSummaries,
    loadProjects,
    loadRecent,
    hostName,
  }
})

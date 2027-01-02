<script setup lang="ts">
/**
 * @file Application shell: sidebar navigation, MDI document tab bar, toasts and confirm dialog.
 *
 * Hosts the persistent glass sidebar with primary navigation, the MDI tab strip
 * driven by the workspace store and router, the animated view outlet, the toast
 * stack and the global confirmation dialog. Applies general settings before the
 * app lock gate, boots hosts and projects after unlock and polls host
 * availability at the configured interval.
 *
 * @module App
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-02T12:05:00+03:00
 *
 * @changelog
 *   - 2027-01-02T12:05:00+03:00 | by AI Agent | Raised the global confirm dialog above parent modals so disconnect confirmation returns to the networks dialog
 *   - 2027-01-01T11:25:00Z | by AI Agent | Added type-to-confirm text input to the global confirm dialog and disabled confirmation until the required element name matches
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized shell navigation, tabs, boot and lock states, toasts and confirm actions, translated live tab titles and added RTL-safe logical layout classes
 *   - 2026-12-31T07:42:00Z | by AI Agent | Mounted the unsaved-changes prompt, guarded tab activation/closing, app lock and window close, and kept the active tab in sync with successful navigation
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-31T01:28:52Z | by AI Agent | Replaced the Docker-branded shell mark with the custom DeployDev app icon on the boot splash and sidebar
 *   - 2026-12-31T01:17:04Z | by AI Agent | Loaded and applied general settings before the app lock gate so accent and polling preferences take effect on the lock screen and after restart
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added app lock gating so the lock screen precedes data loading on startup, manual Lock app button in the sidebar and workspace reset when locking
 *   - 2026-12-30T22:32:46Z | by Eng.Adel Agent | Guarded host availability polling against overlapping cycles when a probe outlasts the poll interval
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created app shell with sidebar, MDI tab bar, toasts, confirm dialog and host polling
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import {
  mdiAlertCircle,
  mdiCheckCircle,
  mdiClose,
  mdiCogOutline,
  mdiInformation,
  mdiLayersOutline,
  mdiLoading,
  mdiLockOutline,
  mdiPlus,
  mdiRefresh,
  mdiServer,
  mdiViewDashboardOutline,
} from '@mdi/js'
import { getCurrentWindow } from '@tauri-apps/api/window'
import AppLockScreen from '@/components/AppLockScreen.vue'
import brandIcon from '@/assets/brand-icon.svg'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import BaseModal from '@/components/ui/BaseModal.vue'
import UnsavedChangesModal from '@/components/ui/UnsavedChangesModal.vue'
import { useAppStore } from '@/stores/app'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'
import { useWorkspaceStore } from '@/stores/workspace'

const route = useRoute()
const router = useRouter()
const app = useAppStore()
const ui = useUiStore()
const workspace = useWorkspaceStore()
const guards = useUnsavedGuardStore()
const { t } = useI18n()

/** Primary sidebar navigation entries. */
const navItems = [
  { labelKey: 'common.nav.dashboard', to: '/', icon: mdiViewDashboardOutline, match: /^\/$/ },
  { labelKey: 'common.nav.hosts', to: '/hosts', icon: mdiServer, match: /^\/hosts/ },
  { labelKey: 'common.nav.projects', to: '/projects', icon: mdiLayersOutline, match: /^\/projects/ },
  { labelKey: 'common.nav.settings', to: '/settings', icon: mdiCogOutline, match: /^\/settings/ },
]

/** Summary of online hosts for the sidebar status footer. */
const onlineCount = computed(() =>
  app.hosts.filter((h) => app.summaries[h.id]?.online).length,
)

/** Text typed into the confirm dialog's type-to-confirm field. */
const confirmInput = ref('')
/** Reference to the type-to-confirm input for focusing when the dialog opens. */
const confirmInputEl = ref<HTMLInputElement | null>(null)
/** Whether the typed text satisfies the current confirmation requirement. */
const confirmMatches = computed(
  () => !ui.confirmState.requireText || confirmInput.value === ui.confirmState.requireText,
)

watch(
  () => ui.confirmState.open,
  (open) => {
    confirmInput.value = ''
    if (open && ui.confirmState.requireText) {
      void nextTick(() => confirmInputEl.value?.focus())
    }
  },
)

/** Error shown when the initial lock state probe fails. */
const bootError = ref('')
/** Whether a manual lock request is in flight. */
const locking = ref(false)
/** Timer handle for the background host availability poller. */
let pollTimer: number | undefined
/** True while a poll cycle is still probing hosts. */
let pollBusy = false
/** True while the native window close request is waiting on the unsaved prompt. */
let closePromptPending = false
/** True once the user confirmed discarding or saving before closing the window. */
let closeConfirmed = false
/** Unlisten handle for the Tauri close-requested event. */
let unlistenClose: (() => void) | undefined

/**
 * Returns true when running inside the Tauri webview rather than a plain browser.
 *
 * @returns {boolean} True when Tauri runtime internals are available.
 */
function hasTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

/**
 * Warns before a browser refresh or tab close discards unsaved drafts.
 *
 * @param {BeforeUnloadEvent} event - Browser beforeunload event.
 * @returns {void}
 */
function onBeforeUnload(event: BeforeUnloadEvent): void {
  if (closeConfirmed || !guards.hasUnsaved()) return
  event.preventDefault()
  event.returnValue = ''
}

/**
 * Intercepts native window close requests while any editor has unsaved changes.
 *
 * Prompts with "Stay" or "Save & go"; only destroys the window after the user
 * confirms, saving every dirty draft first when requested.
 *
 * @returns {Promise<void>} Resolves after the close listener is attached.
 */
async function setupWindowCloseGuard(): Promise<void> {
  if (!hasTauriRuntime()) return
  try {
    const win = getCurrentWindow()
    unlistenClose = await win.onCloseRequested(async (event) => {
      if (closeConfirmed || !guards.hasUnsaved()) return
      event.preventDefault()
      if (closePromptPending) return
      closePromptPending = true
      try {
        const ok = await guards.confirmLeave()
        if (!ok) return
        closeConfirmed = true
        await win.destroy()
      } finally {
        closePromptPending = false
      }
    })
  } catch {
    // Browser preview or missing window permission: beforeunload remains active.
  }
}

/**
 * Determines whether a sidebar nav entry is active for the current route.
 *
 * @param {RegExp} pattern - Route path matcher.
 * @returns {boolean} True when the nav entry should be highlighted.
 */
function isActive(pattern: RegExp): boolean {
  return pattern.test(route.path)
}

/**
 * Navigates to a top-level section and opens its document tab.
 *
 * @param {string} to - Target route path.
 * @returns {Promise<void>} Resolves after navigation.
 */
async function go(to: string): Promise<void> {
  if (route.path !== to) await router.push(to)
}

/**
 * Activates a tab from the MDI strip.
 *
 * Navigation runs through the router guard so unsaved edits prompt first; the
 * active highlight only changes once navigation succeeds, so choosing "Stay"
 * keeps the current tab visually active.
 *
 * @param {string} path - Tab path.
 * @returns {Promise<void>} Resolves after navigation.
 */
async function activateTab(path: string): Promise<void> {
  if (route.path === path) {
    workspace.setActive(path)
    return
  }
  await router.push(path)
}

/**
 * Closes an MDI tab and navigates away when it was active.
 *
 * @param {string} path - Tab path to close.
 * @returns {Promise<void>} Resolves after the tab closes.
 */
async function closeTab(path: string): Promise<void> {
  await workspace.close(path, router)
}

/**
 * Closes a tab and every other closable tab.
 *
 * @param {string} path - Tab path to keep.
 * @returns {Promise<void>} Resolves after navigation.
 */
async function isolateTab(path: string): Promise<void> {
  if (route.path !== path) {
    const ok = await guards.confirmLeave()
    if (!ok) return
    workspace.closeOthers(path)
    await router.push(path)
    return
  }
  workspace.closeOthers(path)
}

/**
 * Opens the "new project" flow from the sidebar quick action.
 *
 * @returns {void}
 */
function openQuickProject(): void {
  void router.push({ path: '/projects', query: { create: '1' } })
}

/**
 * Resolves a toast tone to its icon path.
 *
 * @param {string} tone - Toast tone.
 * @returns {string} Material Design icon path.
 */
function toastIcon(tone: string): string {
  if (tone === 'success') return mdiCheckCircle
  if (tone === 'error') return mdiAlertCircle
  return mdiInformation
}

/**
 * Resolves a toast tone to its accent text color class.
 *
 * @param {string} tone - Toast tone.
 * @returns {string} Tailwind color class.
 */
function toastColor(tone: string): string {
  if (tone === 'success') return 'text-emerald-400'
  if (tone === 'error') return 'text-rose-400'
  return 'text-sky-400'
}

/**
 * Resolves a workspace tab's visible label in the active language.
 *
 * @param {{ title: string; titleKey?: string }} tab - Open tab descriptor.
 * @returns {string} Translated key label or the stored dynamic title.
 */
function tabLabel(tab: { title: string; titleKey?: string }): string {
  return tab.titleKey ? t(tab.titleKey) : tab.title
}

/**
 * Synchronizes the workspace tab and title when the route changes.
 *
 * @param {string} path - New route path.
 * @returns {void}
 */
function syncRoute(path: string): void {
  workspace.setActive(path)
  const name = route.name
  if ((name === 'host' || name === 'project') && workspace.tabs.some((tab) => tab.path === path)) {
    return
  }
  const meta = route.meta
  if (typeof meta.titleKey === 'string' && typeof meta.icon === 'string') {
    workspace.open({
      path,
      title: '',
      titleKey: meta.titleKey,
      icon: meta.icon as string,
      closable: meta.closable !== false,
    })
  }
}

/**
 * Starts the background host availability poller.
 *
 * Skips a tick while the previous cycle is still running so a slow or
 * unreachable SSH host cannot stack up overlapping probe cycles.
 *
 * @returns {void}
 */
function startPolling(): void {
  stopPolling()
  const interval = Math.max(1000, app.settings.pollInterval || 5000)
  pollTimer = window.setInterval(() => {
    if (document.visibilityState !== 'visible' || app.hosts.length === 0 || pollBusy) return
    pollBusy = true
    void app.refreshSummaries().finally(() => {
      pollBusy = false
    })
  }, interval)
}

/**
 * Stops the background host availability poller.
 *
 * @returns {void}
 */
function stopPolling(): void {
  if (pollTimer !== undefined) {
    window.clearInterval(pollTimer)
    pollTimer = undefined
  }
}

watch(
  () => route.path,
  (path) => syncRoute(path),
  { immediate: true },
)

watch(
  () => app.settings.pollInterval,
  () => {
    if (app.settingsLoaded && !app.locked) startPolling()
  },
)

/**
 * Loads general settings once so appearance and polling preferences apply even
 * while the lock screen is showing.
 *
 * Settings contain no hosts, projects or credentials, so loading them before
 * unlock is safe and prevents the lock screen from falling back to the default
 * accent on startup. Failures can be reported only once the workspace is
 * visible because toasts are not mounted behind the lock screen.
 *
 * @param {boolean} notify - Whether to show an error toast on failure.
 * @returns {Promise<void>} Resolves when settings are loaded or the attempt fails.
 */
async function loadSettingsSafe(notify: boolean): Promise<void> {
  if (app.settingsLoaded) return
  try {
    await app.loadSettings()
  } catch (e: unknown) {
    if (notify) ui.toast(t('common.shell.couldNotLoadSettings', { error: String(e) }), 'error')
  }
}

/**
 * Loads settings and workspace data, syncs tabs and starts background polling.
 *
 * Only called once the session is known to be unlocked so sensitive workspace
 * data is not fetched while the lock screen is active.
 *
 * @returns {Promise<void>} Resolves when the initial data load settles.
 */
async function bootWorkspace(): Promise<void> {
  await loadSettingsSafe(true)
  try {
    await Promise.all([app.loadHosts(), app.loadProjects(), app.loadRecent()])
  } catch (e: unknown) {
    ui.toast(t('common.shell.startupRefreshFailed', { error: String(e) }), 'error')
  }
  syncRoute(route.path)
  void app.refreshSummaries()
  startPolling()
}

/**
 * Applies settings, reads the app lock state and boots the workspace only when
 * unlocked.
 *
 * Settings load first so the chosen accent is already applied before the lock
 * screen becomes visible, while hosts and project data stay gated until unlock.
 *
 * @returns {Promise<void>} Resolves after the lock probe and optional boot.
 */
async function initLock(): Promise<void> {
  bootError.value = ''
  await loadSettingsSafe(false)
  try {
    await app.loadLockState()
  } catch (e: unknown) {
    bootError.value = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    return
  }
  if (!app.locked) await bootWorkspace()
}

/**
 * Boots the workspace after the lock screen verified the password.
 *
 * @returns {Promise<void>} Resolves after the workspace data starts loading.
 */
async function onUnlocked(): Promise<void> {
  await bootWorkspace()
}

/**
 * Locks the app from the sidebar quick action.
 *
 * @returns {Promise<void>} Resolves after the lock request settles.
 */
async function lockNow(): Promise<void> {
  if (locking.value) return
  locking.value = true
  try {
    const ok = await guards.confirmLeave()
    if (!ok) return
    await app.lockNow()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    locking.value = false
  }
}

watch(
  () => app.locked,
  (lockedState) => {
    if (!lockedState) return
    guards.dismissPrompt()
    stopPolling()
    workspace.reset()
    if (route.path !== '/') void router.replace('/')
  },
)

onMounted(() => {
  window.addEventListener('beforeunload', onBeforeUnload)
  void setupWindowCloseGuard()
  void initLock()
})

onBeforeUnmount(() => {
  stopPolling()
  window.removeEventListener('beforeunload', onBeforeUnload)
  unlistenClose?.()
})
</script>

<template>
  <!-- Boot failure -->
  <div v-if="bootError" class="flex h-full w-full items-center justify-center p-5">
    <section class="glass fade-up w-full max-w-[430px] p-7">
      <div class="flex h-12 w-12 items-center justify-center rounded-2xl border border-rose-400/25 bg-rose-400/10 text-rose-300">
        <MdiIcon :path="mdiAlertCircle" :size="24" />
      </div>
      <h1 class="mt-4 text-xl font-extrabold tracking-tight text-white">{{ t('common.shell.couldNotStart') }}</h1>
      <p class="mt-2 break-words text-sm leading-relaxed text-slate-400">{{ bootError }}</p>
      <button class="btn btn-primary mt-5" type="button" @click="initLock">
        <MdiIcon :path="mdiRefresh" :size="16" />
        {{ t('common.actions.retry') }}
      </button>
    </section>
  </div>

  <!-- Lock state probe -->
  <div v-else-if="!app.lockReady" class="flex h-full w-full items-center justify-center p-5">
    <section class="glass fade-up flex w-full max-w-[360px] flex-col items-center p-7 text-center">
      <img
        :src="brandIcon"
        alt="DeployDev"
        class="h-14 w-14 flex-none rounded-2xl"
        style="box-shadow: 0 12px 30px -10px var(--accent)"
      />
      <p class="mt-4 text-base font-extrabold tracking-tight text-white">{{ t('common.shell.starting') }}</p>
      <p class="mt-1 text-xs text-slate-400">{{ t('common.shell.checkingLock') }}</p>
      <MdiIcon :path="mdiLoading" :size="20" class="spin accent-text mt-5" />
    </section>
  </div>

  <!-- Lock screen -->
  <AppLockScreen v-else-if="app.locked" @unlocked="onUnlocked" />

  <div v-else class="relative flex h-full w-full overflow-hidden">
    <!-- Ambient background orbs -->
    <div
      class="orb"
      style="width: 420px; height: 420px; top: -120px; left: 12%; background: #0ea5e9"
    />
    <div
      class="orb"
      style="width: 460px; height: 460px; bottom: -160px; right: 4%; background: #8b5cf6; animation-delay: -7s"
    />
    <div
      class="orb"
      style="width: 320px; height: 320px; top: 38%; left: 46%; background: #14b8a6; animation-delay: -12s; opacity: 0.18"
    />

    <!-- Sidebar -->
    <aside class="relative z-10 flex w-[236px] flex-none flex-col gap-4 p-4">
      <div class="glass flex min-h-0 flex-1 flex-col gap-5 p-4">
        <div class="flex items-center gap-3 px-1 pt-1">
          <img
            :src="brandIcon"
            alt="DeployDev"
            class="h-11 w-11 flex-none rounded-2xl"
            style="box-shadow: 0 12px 30px -10px var(--accent)"
          />
          <div class="min-w-0">
            <p class="truncate text-[15px] font-extrabold tracking-tight text-white">DeployDev</p>
            <p class="truncate text-[10.5px] font-semibold uppercase tracking-[0.16em] text-slate-500">
              {{ t('common.shell.tagline') }}
            </p>
          </div>
        </div>

        <nav class="flex flex-col gap-1.5">
          <button
            v-for="item in navItems"
            :key="item.to"
            class="nav-item w-full text-start"
            :class="{ 'nav-item-active': isActive(item.match) }"
            type="button"
            @click="go(item.to)"
          >
            <MdiIcon :path="item.icon" :size="20" class="nav-icon text-slate-400" />
            <span class="flex-1">{{ t(item.labelKey) }}</span>
            <span
              v-if="item.to === '/hosts' && app.hosts.length"
              class="rounded-full bg-white/8 px-2 py-0.5 text-[10.5px] font-bold text-slate-400"
            >
              {{ app.hosts.length }}
            </span>
            <span
              v-if="item.to === '/projects' && app.projects.length"
              class="rounded-full bg-white/8 px-2 py-0.5 text-[10.5px] font-bold text-slate-400"
            >
              {{ app.projects.length }}
            </span>
          </button>
        </nav>

        <div class="mx-1 h-px bg-white/[0.07]" />

        <button class="btn btn-primary w-full" type="button" @click="openQuickProject">
          <MdiIcon :path="mdiPlus" :size="18" />
          {{ t('common.shell.newProject') }}
        </button>

        <div class="mt-auto space-y-2">
          <button
            v-if="app.lockState.enabled"
            class="btn w-full"
            type="button"
            :disabled="locking"
            @click="lockNow"
          >
            <MdiIcon
              :path="locking ? mdiLoading : mdiLockOutline"
              :size="16"
              :class="{ spin: locking }"
            />
            {{ locking ? t('common.shell.locking') : t('common.shell.lockApp') }}
          </button>
          <div class="glass-inset px-3 py-2.5">
            <div class="flex items-center gap-2 text-xs font-semibold text-slate-300">
              <span
                class="h-2 w-2 rounded-full"
                :style="{
                  background: onlineCount > 0 ? '#34d399' : '#64748b',
                  boxShadow: onlineCount > 0 ? '0 0 10px #34d399' : 'none',
                }"
              />
              {{ t('common.shell.hostsOnline', { online: onlineCount, total: app.hosts.length }) }}
            </div>
            <p class="mt-1 text-[11px] leading-relaxed text-slate-500">
              {{ t('common.shell.engineNote') }}
            </p>
          </div>
          <p class="px-1 text-center text-[10px] font-medium tracking-wide text-slate-600">
            {{ t('common.shell.version') }}
          </p>
        </div>
      </div>
    </aside>

    <!-- Main workspace -->
    <div class="relative z-10 flex min-w-0 flex-1 flex-col gap-3 py-4 pe-4">
      <!-- MDI tab bar -->
      <header class="glass flex h-[52px] flex-none items-center gap-2 px-3">
        <div class="no-scrollbar flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto">
          <div
            v-for="tab in workspace.tabs"
            :key="tab.path"
            class="doc-tab group"
            :class="{ 'doc-tab-active': workspace.activePath === tab.path }"
            role="tab"
            :aria-selected="workspace.activePath === tab.path"
            @click="activateTab(tab.path)"
            @auxclick.middle="tab.closable && closeTab(tab.path)"
          >
            <MdiIcon :path="tab.icon" :size="16" class="doc-tab-icon flex-none text-slate-500" />
            <span class="truncate">{{ tabLabel(tab) }}</span>
            <button
              v-if="tab.closable"
              class="flex h-5 w-5 flex-none items-center justify-center rounded-md text-slate-500 transition hover:bg-white/10 hover:text-white"
              type="button"
              :title="t('common.shell.closeTab')"
              @click.stop="closeTab(tab.path)"
            >
              <MdiIcon :path="mdiClose" :size="13" />
            </button>
          </div>
        </div>
        <div class="flex flex-none items-center gap-1">
          <button
            v-if="workspace.tabs.length > 1 && route.name !== 'dashboard'"
            class="btn btn-ghost btn-sm"
            type="button"
            :title="t('common.shell.closeOthers')"
            @click="isolateTab(route.path)"
          >
            {{ t('common.shell.closeOthers') }}
          </button>
          <button
            class="btn btn-ghost btn-icon btn-sm"
            type="button"
            :title="t('common.shell.refreshData')"
            @click="app.refreshSummaries(); app.loadProjects(); app.loadHosts(); app.loadRecent()"
          >
            <MdiIcon :path="mdiRefresh" :size="15" />
          </button>
        </div>
      </header>

      <!-- View outlet -->
      <main class="scroll-area min-h-0 flex-1 pe-0.5">
        <router-view v-slot="{ Component, route: current }">
          <transition name="view" mode="out-in">
            <component :is="Component" :key="current.path" />
          </transition>
        </router-view>
      </main>
    </div>

    <!-- Toasts -->
    <Teleport to="body">
      <div class="pointer-events-none fixed end-5 top-5 z-[100] flex w-[360px] max-w-[calc(100vw-2rem)] flex-col gap-2">
        <TransitionGroup name="view">
          <div
            v-for="toast in ui.toasts"
            :key="toast.id"
            class="glass pointer-events-auto flex items-start gap-3 px-4 py-3"
            style="border-radius: 16px"
          >
            <MdiIcon
              :path="toastIcon(toast.tone)"
              :size="20"
              class="mt-0.5 flex-none"
              :class="toastColor(toast.tone)"
            />
            <p class="min-w-0 flex-1 break-words text-[13px] leading-snug text-slate-100">
              {{ toast.message }}
            </p>
            <button
              class="btn btn-ghost btn-icon btn-sm -me-1 -mt-1"
              type="button"
              @click="ui.dismissToast(toast.id)"
            >
              <MdiIcon :path="mdiClose" :size="15" />
            </button>
          </div>
        </TransitionGroup>
      </div>
    </Teleport>

    <!-- Global confirm dialog -->
    <BaseModal
      :open="ui.confirmState.open"
      :title="ui.confirmState.title"
      :icon="mdiAlertCircle"
      width="max-w-md"
      :layer="110"
      @close="ui.answerConfirm(false)"
    >
      <p class="whitespace-pre-line text-sm leading-relaxed text-slate-300">
        {{ ui.confirmState.message }}
      </p>
      <div v-if="ui.confirmState.requireText" class="mt-4 space-y-1.5">
        <label class="label" for="confirm-require-text">
          {{ t('common.confirm.typeToConfirm', { name: ui.confirmState.requireText }) }}
        </label>
        <input
          id="confirm-require-text"
          ref="confirmInputEl"
          v-model="confirmInput"
          class="input"
          type="text"
          autocomplete="off"
          spellcheck="false"
          :placeholder="t('common.confirm.typeToConfirmPlaceholder', { name: ui.confirmState.requireText })"
          :dir="'auto'"
          @keydown.enter.prevent="confirmMatches && ui.answerConfirm(true)"
        />
      </div>
      <template #footer>
        <button class="btn" type="button" @click="ui.answerConfirm(false)">{{ t('common.actions.cancel') }}</button>
        <button
          class="btn"
          :class="ui.confirmState.danger ? 'btn-danger' : 'btn-primary'"
          type="button"
          :disabled="!confirmMatches"
          @click="ui.answerConfirm(true)"
        >
          {{ ui.confirmState.confirmLabel }}
        </button>
      </template>
    </BaseModal>
  </div>

  <!-- Global unsaved-changes prompt -->
  <UnsavedChangesModal />
</template>

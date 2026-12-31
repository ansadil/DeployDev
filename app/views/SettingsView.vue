<script setup lang="ts">
/**
 * @file Application settings view: workspace defaults, polling, accent and safety.
 *
 * Edits the base directory used for managed compose files, live polling
 * interval, accent palette (previewed immediately), default log tail length and
 * confirmation preference for destructive actions. Also hosts the app lock
 * password card and summarizes how local data and SSH credentials are stored.
 *
 * @module views/SettingsView
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T07:42:00Z
 *
 * @changelog
 *   - 2026-12-31T07:42:00Z | by AI Agent | Registered settings draft with the unsaved-changes guard and returned save success for Save & go
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added the app lock settings card and noted the stored password hash in the local data summary
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created settings view with general, appearance and data safety cards
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import {
  mdiContentSave,
  mdiFolderOutline,
  mdiPaletteOutline,
  mdiRestore,
  mdiShieldLockOutline,
  mdiTune,
} from '@mdi/js'
import AppLockCard from '@/components/AppLockCard.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import type { AppSettings } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const app = useAppStore()
const ui = useUiStore()

/** Editable settings draft. */
const form = reactive<AppSettings>({
  baseDir: '~/deploydev',
  pollInterval: 5000,
  accent: 'cyan',
  logLines: 300,
  confirmDestructive: true,
})
/** Whether a save request is in flight. */
const saving = ref(false)
/** Whether the draft has been initialized from loaded settings. */
const ready = ref(false)

/** Accent palettes available for the glass UI. */
const accents = [
  { key: 'cyan', label: 'Cyan', color: '#22d3ee', second: '#8b5cf6' },
  { key: 'violet', label: 'Violet', color: '#a78bfa', second: '#6366f1' },
  { key: 'emerald', label: 'Emerald', color: '#34d399', second: '#0ea5e9' },
  { key: 'amber', label: 'Amber', color: '#fbbf24', second: '#f97316' },
  { key: 'rose', label: 'Rose', color: '#fb7185', second: '#a855f7' },
]

/** Polling interval options in milliseconds. */
const pollOptions = [
  { value: 2000, label: 'Every 2 seconds (snappy)' },
  { value: 3000, label: 'Every 3 seconds' },
  { value: 5000, label: 'Every 5 seconds (balanced)' },
  { value: 10000, label: 'Every 10 seconds' },
  { value: 15000, label: 'Every 15 seconds' },
  { value: 30000, label: 'Every 30 seconds (low traffic)' },
]

/** Copies the store settings into the editable draft. */
function reset(): void {
  form.baseDir = app.settings.baseDir
  form.pollInterval = app.settings.pollInterval
  form.accent = app.settings.accent
  form.logLines = app.settings.logLines
  form.confirmDestructive = app.settings.confirmDestructive
}

/** True when the draft differs from the saved settings. */
const dirty = computed(
  () =>
    form.baseDir !== app.settings.baseDir ||
    form.pollInterval !== app.settings.pollInterval ||
    form.accent !== app.settings.accent ||
    form.logLines !== app.settings.logLines ||
    form.confirmDestructive !== app.settings.confirmDestructive,
)

watch(
  () => app.settings,
  () => {
    if (!app.settingsLoaded) return
    reset()
    ready.value = true
  },
  { immediate: true, deep: true },
)

watch(
  () => form.accent,
  (accent) => {
    if (ready.value) document.documentElement.dataset.accent = accent
  },
)

/**
 * Validates and persists the settings draft.
 *
 * @returns {Promise<boolean>} True when saved, false when validation or the backend rejected it.
 */
async function save(): Promise<boolean> {
  if (saving.value) return false
  const baseDir = form.baseDir.trim()
  if (!baseDir) {
    ui.toast('Base directory is required', 'error')
    return false
  }
  saving.value = true
  try {
    await app.saveSettings({
      baseDir,
      pollInterval: Number(form.pollInterval) || 5000,
      accent: form.accent,
      logLines: Math.min(5000, Math.max(50, Math.round(Number(form.logLines) || 300))),
      confirmDestructive: form.confirmDestructive,
    })
    reset()
    ui.toast('Settings saved', 'success')
    return true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    return false
  } finally {
    saving.value = false
  }
}

useUnsavedGuard({
  id: 'app-settings',
  label: 'App settings',
  isDirty: () => dirty.value,
  save: () => save(),
})

/**
 * Discards unsaved settings changes and restores the active accent color.
 *
 * @returns {void}
 */
function discard(): void {
  reset()
  document.documentElement.dataset.accent = app.settings.accent
}

onMounted(async () => {
  if (!app.settingsLoaded) {
    try {
      await app.loadSettings()
    } catch (e: unknown) {
      ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    }
  }
  reset()
  ready.value = true
})

onBeforeUnmount(() => {
  document.documentElement.dataset.accent = app.settings.accent
})
</script>

<template>
  <div class="fade-up space-y-4 pb-2">
    <!-- Header -->
    <section class="glass flex flex-wrap items-center gap-4 p-5">
      <div class="accent-grad flex h-12 w-12 flex-none items-center justify-center rounded-2xl text-slate-950">
        <MdiIcon :path="mdiTune" :size="26" />
      </div>
      <div class="min-w-0 flex-1">
        <h1 class="text-xl font-extrabold tracking-tight text-white">Settings</h1>
        <p class="mt-0.5 text-sm text-slate-400">Workspace defaults, appearance, app lock and local data behavior.</p>
      </div>
      <button class="btn" type="button" :disabled="!dirty || saving" @click="discard">
        <MdiIcon :path="mdiRestore" :size="16" />
        Discard
      </button>
      <button class="btn btn-primary" type="button" :disabled="!dirty || saving" @click="save">
        <MdiIcon :path="mdiContentSave" :size="16" />
        {{ saving ? 'Saving…' : 'Save settings' }}
      </button>
    </section>

    <div class="grid grid-cols-1 gap-4 xl:grid-cols-2">
      <!-- General -->
      <section class="glass-soft space-y-4 p-5">
        <header class="flex items-center gap-2.5">
          <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-sky-400/10 text-sky-300">
            <MdiIcon :path="mdiFolderOutline" :size="20" />
          </div>
          <div>
            <h2 class="text-sm font-bold text-white">Workspace defaults</h2>
            <p class="text-[11.5px] text-slate-400">Where managed files land and how often live state refreshes.</p>
          </div>
        </header>

        <div>
          <label class="label">Base directory on hosts</label>
          <input v-model="form.baseDir" class="input mono" placeholder="~/deploydev" />
          <p class="field-hint">
            New projects use <span class="mono">{{ form.baseDir.trim() || '~/deploydev' }}/projects/&lt;slug&gt;</span> and new stacks use
            <span class="mono">{{ form.baseDir.trim() || '~/deploydev' }}/stacks/&lt;project&gt;</span> by default. Existing items keep their paths.
          </p>
        </div>

        <div>
          <label class="label">Live polling interval</label>
          <select v-model.number="form.pollInterval" class="select">
            <option v-for="opt in pollOptions" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
          </select>
          <p class="field-hint">Used for host availability, container stats and compose service status while visible.</p>
        </div>

        <div>
          <label class="label">Default log history lines</label>
          <input v-model.number="form.logLines" class="input mono" type="number" min="50" max="5000" step="50" />
          <p class="field-hint">Tail length requested when following container or service logs (50 – 5000).</p>
        </div>

        <label class="glass-inset flex cursor-pointer items-start gap-3 px-3.5 py-3">
          <input v-model="form.confirmDestructive" type="checkbox" class="checkbox mt-0.5" />
          <span>
            <span class="block text-[13px] font-semibold text-white">Confirm destructive actions</span>
            <span class="mt-0.5 block text-[11.5px] leading-relaxed text-slate-400">
              Ask before removing containers, images, volumes, networks, project services or deleting records.
            </span>
          </span>
        </label>
      </section>

      <!-- Appearance -->
      <section class="glass-soft space-y-4 p-5">
        <header class="flex items-center gap-2.5">
          <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-violet-400/10 text-violet-300">
            <MdiIcon :path="mdiPaletteOutline" :size="20" />
          </div>
          <div>
            <h2 class="text-sm font-bold text-white">Appearance</h2>
            <p class="text-[11.5px] text-slate-400">Glass surfaces stay constant; the accent recolors highlights, buttons and glows.</p>
          </div>
        </header>

        <div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
          <button
            v-for="accent in accents"
            :key="accent.key"
            class="glass-inset flex items-center gap-3 px-3 py-3 text-left transition"
            :class="form.accent === accent.key ? 'accent-ring' : 'hover:border-white/20'"
            type="button"
            @click="form.accent = accent.key"
          >
            <span
              class="h-8 w-8 flex-none rounded-xl"
              :style="{ background: `linear-gradient(135deg, ${accent.color}, ${accent.second})` }"
            />
            <span>
              <span class="block text-[13px] font-bold text-white">{{ accent.label }}</span>
              <span class="mono block text-[10.5px] text-slate-500">{{ accent.color }}</span>
            </span>
          </button>
        </div>

        <div class="glass-inset flex flex-wrap items-center gap-3 p-3.5">
          <button class="btn btn-primary btn-sm" type="button">Primary action</button>
          <button class="btn btn-sm">Secondary</button>
          <span class="pill pill-accent">accent pill</span>
          <span class="pill pill-success">running</span>
          <span class="pill pill-danger">failed</span>
          <span class="h-1.5 min-w-[60px] flex-1 overflow-hidden rounded-full bg-white/[0.06]">
            <span class="accent-grad block h-full w-2/3 rounded-full" />
          </span>
        </div>

        <p class="field-hint">
          Typography uses locally bundled Inter Variable and JetBrains Mono Variable; icons come from the locally bundled Material
          Design Icons path set. No frontend assets are loaded from a CDN.
        </p>
      </section>

      <!-- App lock -->
      <AppLockCard />

      <!-- Data & security -->
      <section class="glass-soft space-y-3 p-5 xl:col-span-2">
        <header class="flex items-center gap-2.5">
          <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-400/10 text-emerald-300">
            <MdiIcon :path="mdiShieldLockOutline" :size="20" />
          </div>
          <div>
            <h2 class="text-sm font-bold text-white">Local data &amp; credentials</h2>
            <p class="text-[11.5px] text-slate-400">Everything stays on this computer; secrets never reach the frontend.</p>
          </div>
        </header>
        <div class="grid grid-cols-1 gap-2.5 md:grid-cols-3">
          <div class="glass-inset px-3.5 py-3">
            <p class="text-[12.5px] font-bold text-white">SQLite database</p>
            <p class="mt-1 text-[11.5px] leading-relaxed text-slate-400">
              Hosts, projects, compose YAML, env files, managed stacks, deployments, logs and the hashed app lock password are
              stored in <span class="mono text-slate-300">deploydev.db</span> inside the app data directory.
            </p>
          </div>
          <div class="glass-inset px-3.5 py-3">
            <p class="text-[12.5px] font-bold text-white">Encrypted vault</p>
            <p class="mt-1 text-[11.5px] leading-relaxed text-slate-400">
              SSH passwords and private keys are sealed with AES-256-GCM in <span class="mono text-slate-300">secrets.json</span>. The list
              commands only report whether a credential is stored.
            </p>
          </div>
          <div class="glass-inset px-3.5 py-3">
            <p class="text-[12.5px] font-bold text-white">Master key &amp; host keys</p>
            <p class="mt-1 text-[11.5px] leading-relaxed text-slate-400">
              The vault key lives in the Windows Credential Manager with a locked-down file fallback. SSH host key fingerprints are
              pinned on first successful test and verified on every connection.
            </p>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

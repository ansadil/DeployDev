<script setup lang="ts">
/**
 * @file Application settings view: workspace defaults, polling, theme, accent, language and safety.
 *
 * Edits the base directory used for managed compose files, live polling
 * interval, dark or light theme, accent palette and interface language (all
 * previewed immediately), default log tail length and confirmation preference
 * for destructive actions. Also hosts the app lock password card and summarizes
 * how local data and SSH credentials are stored.
 *
 * @module views/SettingsView
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Made the settings unsaved-guard label follow the active language
 *   - 2027-01-01T15:15:00Z | by AI Agent | Typed theme picker keys as AppTheme so selecting dark or light assigns a valid settings value
 *   - 2027-01-01T11:15:00Z | by AI Agent | Added live-preview interface language picker with save persistence and rollback, and localized all settings labels, hints and toasts
 *   - 2027-01-01T10:28:22Z | by AI Agent | Preserved dirty settings drafts when persisted settings reload or change externally
 *   - 2027-01-01T10:21:19Z | by AI Agent | Added dark and light theme picker with live preview, save persistence and discard rollback
 *   - 2026-12-31T07:42:00Z | by AI Agent | Registered settings draft with the unsaved-changes guard and returned save success for Save & go
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added the app lock settings card and noted the stored password hash in the local data summary
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created settings view with general, appearance and data safety cards
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiContentSave,
  mdiFolderOutline,
  mdiPaletteOutline,
  mdiRestore,
  mdiShieldLockOutline,
  mdiTranslate,
  mdiTune,
  mdiWeatherNight,
  mdiWhiteBalanceSunny,
} from '@mdi/js'
import AppLockCard from '@/components/AppLockCard.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import { setLocale } from '@/i18n'
import type { AppSettings } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const app = useAppStore()
const ui = useUiStore()
const { t } = useI18n()

/** Editable settings draft. */
const form = reactive<AppSettings>({
  baseDir: '~/deploydev',
  pollInterval: 5000,
  accent: 'cyan',
  theme: 'dark',
  language: 'en',
  logLines: 300,
  confirmDestructive: true,
})
/** Whether a save request is in flight. */
const saving = ref(false)
/** Whether the draft has been initialized from loaded settings. */
const ready = ref(false)
/** True once the draft has been loaded from persisted settings at least once. */
const initialized = ref(false)

/** Color themes available for the app shell. */
const themes = computed(() => [
  {
    key: 'dark' as const,
    label: t('settings.appearance.themeDark'),
    hint: t('settings.appearance.themeDarkHint'),
    icon: mdiWeatherNight,
  },
  {
    key: 'light' as const,
    label: t('settings.appearance.themeLight'),
    hint: t('settings.appearance.themeLightHint'),
    icon: mdiWhiteBalanceSunny,
  },
])

/** Accent palettes available for the glass UI. */
const accents = computed(() => [
  { key: 'cyan', label: t('settings.appearance.accentCyan'), color: '#22d3ee', second: '#8b5cf6' },
  { key: 'violet', label: t('settings.appearance.accentViolet'), color: '#a78bfa', second: '#6366f1' },
  { key: 'emerald', label: t('settings.appearance.accentEmerald'), color: '#34d399', second: '#0ea5e9' },
  { key: 'amber', label: t('settings.appearance.accentAmber'), color: '#fbbf24', second: '#f97316' },
  { key: 'rose', label: t('settings.appearance.accentRose'), color: '#fb7185', second: '#a855f7' },
])

/** Interface languages available for the app shell. */
const languages = computed(() => [
  {
    key: 'en' as const,
    label: t('settings.appearance.languageEnglish'),
    hint: t('settings.appearance.languageEnglishHint'),
  },
  {
    key: 'ar' as const,
    label: t('settings.appearance.languageArabic'),
    hint: t('settings.appearance.languageArabicHint'),
  },
])

/** Polling interval options in milliseconds. */
const pollOptions = computed(() => [
  { value: 2000, label: t('settings.general.poll2') },
  { value: 3000, label: t('settings.general.poll3') },
  { value: 5000, label: t('settings.general.poll5') },
  { value: 10000, label: t('settings.general.poll10') },
  { value: 15000, label: t('settings.general.poll15') },
  { value: 30000, label: t('settings.general.poll30') },
])

/** Managed base directory with the default fallback applied. */
const baseDirValue = computed(() => form.baseDir.trim() || '~/deploydev')

/** Hint explaining where new projects and stacks are written. */
const baseDirHint = computed(() =>
  t('settings.general.baseDirHint', {
    projectsPath: `${baseDirValue.value}/projects/<slug>`,
    stacksPath: `${baseDirValue.value}/stacks/<project>`,
  }),
)

/** Copies the store settings into the editable draft. */
function reset(): void {
  form.baseDir = app.settings.baseDir
  form.pollInterval = app.settings.pollInterval
  form.accent = app.settings.accent
  form.theme = app.settings.theme
  form.language = app.settings.language
  form.logLines = app.settings.logLines
  form.confirmDestructive = app.settings.confirmDestructive
}

/** True when the draft differs from the saved settings. */
const dirty = computed(
  () =>
    form.baseDir !== app.settings.baseDir ||
    form.pollInterval !== app.settings.pollInterval ||
    form.accent !== app.settings.accent ||
    form.theme !== app.settings.theme ||
    form.language !== app.settings.language ||
    form.logLines !== app.settings.logLines ||
    form.confirmDestructive !== app.settings.confirmDestructive,
)

watch(
  () => app.settings,
  () => {
    if (!app.settingsLoaded) return
    if (initialized.value && dirty.value) {
      ready.value = true
      return
    }
    reset()
    ready.value = true
    initialized.value = true
  },
  { immediate: true, deep: true },
)

watch(
  () => form.accent,
  (accent) => {
    if (ready.value) document.documentElement.dataset.accent = accent
  },
)

watch(
  () => form.theme,
  (theme) => {
    if (ready.value) document.documentElement.dataset.theme = theme
  },
)

watch(
  () => form.language,
  (language) => {
    if (ready.value) setLocale(language)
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
    ui.toast(t('settings.toasts.baseDirRequired'), 'error')
    return false
  }
  saving.value = true
  try {
    await app.saveSettings({
      baseDir,
      pollInterval: Number(form.pollInterval) || 5000,
      accent: form.accent,
      theme: form.theme,
      language: form.language,
      logLines: Math.min(5000, Math.max(50, Math.round(Number(form.logLines) || 300))),
      confirmDestructive: form.confirmDestructive,
    })
    reset()
    ui.toast(t('settings.toasts.saved'), 'success')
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
  label: () => t('settings.header.title'),
  isDirty: () => dirty.value,
  save: () => save(),
})

/**
 * Discards unsaved settings changes and restores the saved accent, theme and language.
 *
 * @returns {void}
 */
function discard(): void {
  reset()
  document.documentElement.dataset.accent = app.settings.accent
  document.documentElement.dataset.theme = app.settings.theme
  setLocale(app.settings.language)
}

onMounted(async () => {
  if (!app.settingsLoaded) {
    try {
      await app.loadSettings()
    } catch (e: unknown) {
      ui.toast(t('settings.toasts.loadFailed', { error: typeof e === 'string' ? e : e instanceof Error ? e.message : String(e) }), 'error')
    }
  }
  reset()
  ready.value = true
})

onBeforeUnmount(() => {
  document.documentElement.dataset.accent = app.settings.accent
  document.documentElement.dataset.theme = app.settings.theme
  setLocale(app.settings.language)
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
        <h1 class="text-xl font-extrabold tracking-tight text-white">{{ t('settings.header.title') }}</h1>
        <p class="mt-0.5 text-sm text-slate-400">{{ t('settings.header.subtitle') }}</p>
      </div>
      <button class="btn" type="button" :disabled="!dirty || saving" @click="discard">
        <MdiIcon :path="mdiRestore" :size="16" />
        {{ t('settings.header.discard') }}
      </button>
      <button class="btn btn-primary" type="button" :disabled="!dirty || saving" @click="save">
        <MdiIcon :path="mdiContentSave" :size="16" />
        {{ saving ? t('settings.header.saving') : t('settings.header.save') }}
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
            <h2 class="text-sm font-bold text-white">{{ t('settings.general.title') }}</h2>
            <p class="text-[11.5px] text-slate-400">{{ t('settings.general.subtitle') }}</p>
          </div>
        </header>

        <div>
          <label class="label">{{ t('settings.general.baseDirLabel') }}</label>
          <input v-model="form.baseDir" class="input mono" placeholder="~/deploydev" />
          <i18n-t keypath="settings.general.baseDirHint" tag="p" class="field-hint">
            <template #projectsPath>
              <span class="mono">{{ baseDirValue }}/projects/&lt;slug&gt;</span>
            </template>
            <template #stacksPath>
              <span class="mono">{{ baseDirValue }}/stacks/&lt;project&gt;</span>
            </template>
          </i18n-t>
        </div>

        <div>
          <label class="label">{{ t('settings.general.pollLabel') }}</label>
          <select v-model.number="form.pollInterval" class="select">
            <option v-for="opt in pollOptions" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
          </select>
          <p class="field-hint">{{ t('settings.general.pollHint') }}</p>
        </div>

        <div>
          <label class="label">{{ t('settings.general.logLinesLabel') }}</label>
          <input v-model.number="form.logLines" class="input mono" type="number" min="50" max="5000" step="50" />
          <p class="field-hint">{{ t('settings.general.logLinesHint') }}</p>
        </div>

        <label class="glass-inset flex cursor-pointer items-start gap-3 px-3.5 py-3">
          <input v-model="form.confirmDestructive" type="checkbox" class="checkbox mt-0.5" />
          <span>
            <span class="block text-[13px] font-semibold text-white">{{ t('settings.general.confirmLabel') }}</span>
            <span class="mt-0.5 block text-[11.5px] leading-relaxed text-slate-400">
              {{ t('settings.general.confirmHint') }}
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
            <h2 class="text-sm font-bold text-white">{{ t('settings.appearance.title') }}</h2>
            <p class="text-[11.5px] text-slate-400">{{ t('settings.appearance.subtitle') }}</p>
          </div>
        </header>

        <div>
          <p class="label">{{ t('settings.appearance.themeLabel') }}</p>
          <div class="grid grid-cols-2 gap-2">
            <button
              v-for="theme in themes"
              :key="theme.key"
              class="glass-inset flex items-center gap-3 px-3 py-3 text-start transition"
              :class="form.theme === theme.key ? 'accent-ring' : 'hover:border-white/20'"
              type="button"
              @click="form.theme = theme.key"
            >
              <span
                class="flex h-9 w-9 flex-none items-center justify-center rounded-xl"
                :class="theme.key === 'dark' ? 'bg-[#0f172a] text-[#7dd3fc]' : 'bg-[#f8fafc] text-[#d97706]'"
              >
                <MdiIcon :path="theme.icon" :size="19" />
              </span>
              <span class="min-w-0">
                <span class="block text-[13px] font-bold text-white">{{ theme.label }}</span>
                <span class="mt-0.5 block text-[10.5px] leading-snug text-slate-500">{{ theme.hint }}</span>
              </span>
            </button>
          </div>
        </div>

        <div>
          <p class="label">{{ t('settings.appearance.accentLabel') }}</p>
          <div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
            <button
              v-for="accent in accents"
              :key="accent.key"
              class="glass-inset flex items-center gap-3 px-3 py-3 text-start transition"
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
        </div>

        <div>
          <div class="flex items-center gap-2">
            <MdiIcon :path="mdiTranslate" :size="16" class="text-violet-300" />
            <p class="label mb-0">{{ t('settings.appearance.languageLabel') }}</p>
          </div>
          <div class="mt-2 grid grid-cols-2 gap-2">
            <button
              v-for="language in languages"
              :key="language.key"
              class="glass-inset flex items-center gap-3 px-3 py-3 text-start transition"
              :class="form.language === language.key ? 'accent-ring' : 'hover:border-white/20'"
              type="button"
              @click="form.language = language.key"
            >
              <span
                class="flex h-9 w-9 flex-none items-center justify-center rounded-xl bg-violet-400/10 text-[11px] font-bold uppercase text-violet-200"
              >
                {{ language.key }}
              </span>
              <span class="min-w-0">
                <span class="block text-[13px] font-bold text-white">{{ language.label }}</span>
                <span class="mt-0.5 block text-[10.5px] leading-snug text-slate-500">{{ language.hint }}</span>
              </span>
            </button>
          </div>
        </div>

        <div class="glass-inset flex flex-wrap items-center gap-3 p-3.5">
          <button class="btn btn-primary btn-sm" type="button">{{ t('settings.preview.primary') }}</button>
          <button class="btn btn-sm">{{ t('settings.preview.secondary') }}</button>
          <span class="pill pill-accent">{{ t('settings.preview.accentPill') }}</span>
          <span class="pill pill-success">{{ t('settings.preview.running') }}</span>
          <span class="pill pill-danger">{{ t('settings.preview.failed') }}</span>
          <span class="h-1.5 min-w-[60px] flex-1 overflow-hidden rounded-full bg-white/[0.06]">
            <span class="accent-grad block h-full w-2/3 rounded-full" />
          </span>
        </div>

        <p class="field-hint">
          {{ t('settings.appearance.typographyNote') }}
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
            <h2 class="text-sm font-bold text-white">{{ t('settings.data.title') }}</h2>
            <p class="text-[11.5px] text-slate-400">{{ t('settings.data.subtitle') }}</p>
          </div>
        </header>
        <div class="grid grid-cols-1 gap-2.5 md:grid-cols-3">
          <div class="glass-inset px-3.5 py-3">
            <p class="text-[12.5px] font-bold text-white">{{ t('settings.data.sqliteTitle') }}</p>
            <i18n-t keypath="settings.data.sqliteText" tag="p" class="mt-1 text-[11.5px] leading-relaxed text-slate-400">
              <template #file>
                <span class="mono text-slate-300">deploydev.db</span>
              </template>
            </i18n-t>
          </div>
          <div class="glass-inset px-3.5 py-3">
            <p class="text-[12.5px] font-bold text-white">{{ t('settings.data.vaultTitle') }}</p>
            <i18n-t keypath="settings.data.vaultText" tag="p" class="mt-1 text-[11.5px] leading-relaxed text-slate-400">
              <template #file>
                <span class="mono text-slate-300">secrets.json</span>
              </template>
            </i18n-t>
          </div>
          <div class="glass-inset px-3.5 py-3">
            <p class="text-[12.5px] font-bold text-white">{{ t('settings.data.keyTitle') }}</p>
            <p class="mt-1 text-[11.5px] leading-relaxed text-slate-400">
              {{ t('settings.data.keyText') }}
            </p>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

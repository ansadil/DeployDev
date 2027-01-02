<script setup lang="ts">
/**
 * @file Full-screen app lock gate shown while DeployDev requires its password.
 *
 * Blocks access to the workspace until the correct app password is verified by
 * the backend. Displays a glass card with password visibility toggle, inline
 * error feedback and emits `unlocked` after a successful verification so the
 * shell can load the workspace data.
 *
 * @module components/AppLockScreen
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized lock screen labels, errors and password toggle, and switched password padding and eye button to logical positioning
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-31T01:28:52Z | by AI Agent | Replaced the Docker-branded lock screen mark with the custom DeployDev app icon
 *   - 2026-12-31T01:19:15Z | by AI Agent | Removed the local Argon2 verification footer note from the lock screen
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Created full-screen app lock unlock gate with password field, visibility toggle and error handling
 */
import { nextTick, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiEye,
  mdiEyeOff,
  mdiLockOpenOutline,
  mdiLockOutline,
  mdiShieldLockOutline,
} from '@mdi/js'
import brandIcon from '@/assets/brand-icon.svg'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import { useAppStore } from '@/stores/app'

const emit = defineEmits<{ (e: 'unlocked'): void }>()
const app = useAppStore()
const { t } = useI18n()

/** Password entered on the lock screen. */
const password = ref('')
/** Inline verification error message. */
const error = ref('')
/** Whether an unlock request is running. */
const busy = ref(false)
/** Whether the password is shown as plain text. */
const showPassword = ref(false)
/** Reference to the password input for focus management. */
const inputEl = ref<HTMLInputElement | null>(null)

/**
 * Builds a readable error message from an unknown thrown value.
 *
 * @param {unknown} value - Thrown value.
 * @returns {string} Displayable error text.
 */
function describeError(value: unknown): string {
  return typeof value === 'string' ? value : value instanceof Error ? value.message : String(value)
}

/**
 * Focuses the password field after the lock screen mounts.
 *
 * @returns {Promise<void>} Resolves after the focus call.
 */
async function focusInput(): Promise<void> {
  await nextTick()
  inputEl.value?.focus()
}

watch(password, () => {
  if (error.value) error.value = ''
})

onMounted(() => {
  void focusInput()
})

/**
 * Verifies the entered password and emits `unlocked` when accepted.
 *
 * @returns {Promise<void>} Resolves after success or failure feedback.
 */
async function unlock(): Promise<void> {
  if (busy.value) return
  if (!password.value) {
    error.value = t('ui.lockScreen.enterPassword')
    await focusInput()
    return
  }
  busy.value = true
  error.value = ''
  try {
    const state = await app.unlockApp(password.value)
    if (state.locked) {
      error.value = t('ui.lockScreen.stillLocked')
      return
    }
    password.value = ''
    emit('unlocked')
  } catch (e: unknown) {
    error.value = describeError(e)
    password.value = ''
    await focusInput()
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="fade-up relative flex h-full w-full items-center justify-center overflow-hidden p-5">
    <div
      class="orb"
      style="width: 420px; height: 420px; top: -120px; left: 10%; background: #0ea5e9"
    />
    <div
      class="orb"
      style="width: 460px; height: 460px; bottom: -180px; right: 4%; background: #8b5cf6; animation-delay: -7s"
    />
    <div
      class="orb"
      style="width: 300px; height: 300px; top: 45%; left: 55%; background: #14b8a6; animation-delay: -12s; opacity: 0.18"
    />

    <section class="glass relative z-10 w-full max-w-[430px] p-7">
      <header class="flex items-center gap-3">
        <img
          :src="brandIcon"
          alt="DeployDev"
          class="h-12 w-12 flex-none rounded-2xl"
          style="box-shadow: 0 12px 30px -10px var(--accent)"
        />
        <div class="min-w-0 flex-1">
          <p class="truncate text-[16px] font-extrabold tracking-tight text-white">DeployDev</p>
          <p class="truncate text-[10.5px] font-semibold uppercase tracking-[0.16em] text-slate-500">
            {{ t('common.shell.tagline') }}
          </p>
        </div>
        <span class="pill pill-warn">
          <MdiIcon :path="mdiLockOutline" :size="12" />
          {{ t('ui.lockScreen.locked') }}
        </span>
      </header>

      <div class="mt-7">
        <div class="flex h-12 w-12 items-center justify-center rounded-2xl border border-white/10 bg-white/[0.04] text-slate-300">
          <MdiIcon :path="mdiLockOpenOutline" :size="24" />
        </div>
        <h1 class="mt-4 text-2xl font-extrabold tracking-tight text-white">{{ t('ui.lockScreen.title') }}</h1>
        <p class="mt-1.5 text-sm leading-relaxed text-slate-400">
          {{ t('ui.lockScreen.subtitle') }}
        </p>
      </div>

      <form class="mt-6 space-y-4" @submit.prevent="unlock">
        <div>
          <label class="label" for="app-lock-password">{{ t('ui.lockScreen.passwordLabel') }}</label>
          <div class="relative">
            <input
              id="app-lock-password"
              ref="inputEl"
              v-model="password"
              class="input mono pe-12"
              :type="showPassword ? 'text' : 'password'"
              autocomplete="current-password"
              :placeholder="t('ui.lockScreen.passwordPlaceholder')"
              :disabled="busy"
            />
            <button
              class="btn btn-ghost btn-icon btn-sm absolute end-1.5 top-1/2 -translate-y-1/2"
              type="button"
              :title="showPassword ? t('ui.lockScreen.hidePassword') : t('ui.lockScreen.showPassword')"
              :disabled="busy"
              @click="showPassword = !showPassword"
            >
              <MdiIcon :path="showPassword ? mdiEyeOff : mdiEye" :size="17" />
            </button>
          </div>
        </div>

        <div
          v-if="error"
          class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-3.5 py-2.5 text-[12.5px] text-rose-200"
          role="alert"
        >
          <MdiIcon :path="mdiLockOutline" :size="15" class="mt-0.5 flex-none" />
          <p class="min-w-0 break-words">{{ error }}</p>
        </div>

        <button class="btn btn-primary w-full" type="submit" :disabled="busy || !password">
          <MdiIcon
            :path="busy ? mdiShieldLockOutline : mdiLockOpenOutline"
            :size="17"
            :class="{ spin: busy }"
          />
          {{ busy ? t('ui.lockScreen.verifying') : t('ui.lockScreen.unlock') }}
        </button>
      </form>
    </section>
  </div>
</template>

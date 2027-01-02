<script setup lang="ts">
/**
 * @file Settings card for enabling, changing, testing and disabling app lock.
 *
 * When app lock is off the card offers a new password and confirmation form.
 * When enabled it shows the protection status, a manual Lock now button,
 * expandable change-password and disable forms that both verify the current
 * password, and inline validation and backend error feedback.
 *
 * @module components/AppLockCard
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized app lock card labels, validation errors and toasts, and switched password controls to logical padding and positioning
 *   - 2026-12-31T07:42:00Z | by AI Agent | Prompted to save or stay before locking the app while edits are unsaved
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Created app lock settings card with enable, change password, lock now and disable flows
 */
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiAlertCircle,
  mdiEye,
  mdiEyeOff,
  mdiLockOutline,
  mdiLockOpenOutline,
  mdiLockReset,
  mdiShieldLockOutline,
} from '@mdi/js'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import { useAppStore } from '@/stores/app'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'

/** Active inline panel shown while app lock is enabled. */
type PanelMode = 'idle' | 'change' | 'disable'

const app = useAppStore()
const ui = useUiStore()
const guards = useUnsavedGuardStore()
const { t } = useI18n()

/** Which enabled-state form is visible. */
const mode = ref<PanelMode>('idle')
/** Current password typed for change or disable verification. */
const currentPassword = ref('')
/** New password typed when enabling or changing. */
const newPassword = ref('')
/** Confirmation matching the new password. */
const confirmPassword = ref('')
/** Whether the current password field is visible as plain text. */
const showCurrent = ref(false)
/** Whether the new password field is visible as plain text. */
const showNew = ref(false)
/** Whether the confirmation field is visible as plain text. */
const showConfirm = ref(false)
/** Whether a backend lock action is in flight. */
const busy = ref(false)
/** Inline validation or backend error message. */
const error = ref('')

/** Whether app lock is currently configured. */
const enabled = computed(() => app.lockState.enabled)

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
 * Clears password fields, visibility toggles and inline errors.
 *
 * @returns {void}
 */
function clearForm(): void {
  currentPassword.value = ''
  newPassword.value = ''
  confirmPassword.value = ''
  showCurrent.value = false
  showNew.value = false
  showConfirm.value = false
  error.value = ''
}

/**
 * Closes any open change or disable form and clears its state.
 *
 * @returns {void}
 */
function closePanel(): void {
  mode.value = 'idle'
  clearForm()
}

/**
 * Opens either the change-password or disable panel with a clean form.
 *
 * @param {'change'|'disable'} next - Panel to show.
 * @returns {void}
 */
function openPanel(next: 'change' | 'disable'): void {
  if (busy.value) return
  mode.value = next
  clearForm()
}

/**
 * Validates the new password pair against local strength and matching rules.
 *
 * @returns {string} Error message, or an empty string when valid.
 */
function validateNewPair(): string {
  const length = [...newPassword.value].length
  if (length < 8) return t('settings.lock.validationTooShort')
  if (length > 128) return t('settings.lock.validationTooLong')
  if (newPassword.value !== confirmPassword.value) return t('settings.lock.validationMismatch')
  return ''
}

/**
 * Handles validation and backend failures for lock actions.
 *
 * @param {unknown} e - Thrown error.
 * @returns {void}
 */
function reportFailure(e: unknown): void {
  const message = describeError(e)
  error.value = message
  ui.toast(message, 'error')
}

/**
 * Enables app lock with the entered new password.
 *
 * @returns {Promise<void>} Resolves after success or failure feedback.
 */
async function enable(): Promise<void> {
  if (busy.value) return
  const validation = validateNewPair()
  if (validation) {
    error.value = validation
    return
  }
  busy.value = true
  error.value = ''
  try {
    await app.enableAppLock(newPassword.value)
    clearForm()
    ui.toast(t('settings.lock.enabledToast'), 'success')
  } catch (e: unknown) {
    reportFailure(e)
  } finally {
    busy.value = false
  }
}

/**
 * Replaces the app lock password after current-password verification.
 *
 * @returns {Promise<void>} Resolves after success or failure feedback.
 */
async function changePassword(): Promise<void> {
  if (busy.value) return
  if (!currentPassword.value) {
    error.value = t('settings.lock.currentRequired')
    return
  }
  const validation = validateNewPair()
  if (validation) {
    error.value = validation
    return
  }
  if (currentPassword.value === newPassword.value) {
    error.value = t('settings.lock.sameAsCurrent')
    return
  }
  busy.value = true
  error.value = ''
  try {
    await app.changeAppLockPassword(currentPassword.value, newPassword.value)
    closePanel()
    ui.toast(t('settings.lock.passwordUpdatedToast'), 'success')
  } catch (e: unknown) {
    reportFailure(e)
  } finally {
    busy.value = false
  }
}

/**
 * Disables app lock and removes the stored password after verification.
 *
 * @returns {Promise<void>} Resolves after success or failure feedback.
 */
async function disable(): Promise<void> {
  if (busy.value) return
  if (!currentPassword.value) {
    error.value = t('settings.lock.currentRequired')
    return
  }
  busy.value = true
  error.value = ''
  try {
    await app.disableAppLock(currentPassword.value)
    closePanel()
    ui.toast(t('settings.lock.disabledToast'), 'success')
  } catch (e: unknown) {
    reportFailure(e)
  } finally {
    busy.value = false
  }
}

/**
 * Locks the app immediately so the lock screen is shown.
 *
 * @returns {Promise<void>} Resolves after the lock request settles.
 */
async function lockNow(): Promise<void> {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    const ok = await guards.confirmLeave()
    if (!ok) return
    await app.lockNow()
  } catch (e: unknown) {
    reportFailure(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section class="glass-soft space-y-4 p-5 xl:col-span-2">
    <header class="flex flex-wrap items-start gap-3">
      <div class="flex h-9 w-9 flex-none items-center justify-center rounded-xl bg-amber-400/10 text-amber-300">
        <MdiIcon :path="mdiLockOutline" :size="20" />
      </div>
      <div class="min-w-0 flex-1">
        <h2 class="text-sm font-bold text-white">{{ t('settings.lock.title') }}</h2>
        <p class="text-[11.5px] text-slate-400">
          {{ t('settings.lock.subtitle') }}
        </p>
      </div>
      <span class="pill" :class="enabled ? 'pill-success' : ''">
        <MdiIcon :path="enabled ? mdiShieldLockOutline : mdiLockOpenOutline" :size="12" />
        {{ enabled ? t('settings.lock.enabled') : t('settings.lock.off') }}
      </span>
    </header>

    <!-- Enable form -->
    <form v-if="!enabled" class="space-y-4" @submit.prevent="enable">
      <div class="grid grid-cols-1 gap-3 md:grid-cols-2">
        <div>
          <label class="label" for="app-lock-new">{{ t('settings.lock.newPasswordLabel') }}</label>
          <div class="relative">
            <input
              id="app-lock-new"
              v-model="newPassword"
              class="input pe-12"
              :type="showNew ? 'text' : 'password'"
              autocomplete="new-password"
              maxlength="128"
              :placeholder="t('settings.lock.newPasswordPlaceholder')"
              :disabled="busy"
            />
            <button
              class="btn btn-ghost btn-icon btn-sm absolute end-1.5 top-1/2 -translate-y-1/2"
              type="button"
              :title="showNew ? t('settings.lock.hidePassword') : t('settings.lock.showPassword')"
              :disabled="busy"
              @click="showNew = !showNew"
            >
              <MdiIcon :path="showNew ? mdiEyeOff : mdiEye" :size="17" />
            </button>
          </div>
        </div>
        <div>
          <label class="label" for="app-lock-confirm">{{ t('settings.lock.confirmPasswordLabel') }}</label>
          <div class="relative">
            <input
              id="app-lock-confirm"
              v-model="confirmPassword"
              class="input pe-12"
              :type="showConfirm ? 'text' : 'password'"
              autocomplete="new-password"
              maxlength="128"
              :placeholder="t('settings.lock.confirmPasswordPlaceholder')"
              :disabled="busy"
            />
            <button
              class="btn btn-ghost btn-icon btn-sm absolute end-1.5 top-1/2 -translate-y-1/2"
              type="button"
              :title="showConfirm ? t('settings.lock.hidePassword') : t('settings.lock.showPassword')"
              :disabled="busy"
              @click="showConfirm = !showConfirm"
            >
              <MdiIcon :path="showConfirm ? mdiEyeOff : mdiEye" :size="17" />
            </button>
          </div>
        </div>
      </div>

      <p class="field-hint">
        {{ t('settings.lock.hint') }}
      </p>

      <div
        v-if="error"
        class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-3.5 py-2.5 text-[12.5px] text-rose-200"
        role="alert"
      >
        <MdiIcon :path="mdiAlertCircle" :size="15" class="mt-0.5 flex-none" />
        <p class="min-w-0 break-words">{{ error }}</p>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <button class="btn btn-primary" type="submit" :disabled="busy">
          <MdiIcon :path="mdiShieldLockOutline" :size="16" />
          {{ busy ? t('settings.lock.enabling') : t('settings.lock.enable') }}
        </button>
        <span class="field-hint mt-0!">{{ t('settings.lock.sessionNote') }}</span>
      </div>
    </form>

    <!-- Enabled summary and management -->
    <template v-else>
      <div class="glass-inset flex flex-wrap items-center gap-3 px-4 py-3.5">
        <div class="flex h-9 w-9 flex-none items-center justify-center rounded-xl border border-emerald-400/20 bg-emerald-400/10 text-emerald-300">
          <MdiIcon :path="mdiLockOutline" :size="18" />
        </div>
        <div class="min-w-0 flex-1">
          <p class="text-[13px] font-bold text-white">{{ t('settings.lock.activeTitle') }}</p>
          <p class="mt-0.5 text-[11.5px] leading-relaxed text-slate-400">
            {{ t('settings.lock.activeText') }}
          </p>
        </div>
        <button class="btn btn-primary btn-sm" type="button" :disabled="busy" @click="lockNow">
          <MdiIcon :path="mdiLockOutline" :size="15" />
          {{ t('settings.lock.lockNow') }}
        </button>
      </div>

      <div v-if="mode === 'idle'" class="flex flex-wrap gap-2">
        <button class="btn btn-sm" type="button" :disabled="busy" @click="openPanel('change')">
          <MdiIcon :path="mdiLockReset" :size="15" />
          {{ t('settings.lock.changePassword') }}
        </button>
        <button class="btn btn-sm btn-danger-ghost" type="button" :disabled="busy" @click="openPanel('disable')">
          <MdiIcon :path="mdiLockOpenOutline" :size="15" />
          {{ t('settings.lock.disable') }}
        </button>
      </div>

      <!-- Change password -->
      <form
        v-else-if="mode === 'change'"
        class="glass-inset space-y-3 p-4"
        @submit.prevent="changePassword"
      >
        <div class="flex items-center gap-2">
          <MdiIcon :path="mdiLockReset" :size="16" class="accent-text" />
          <h3 class="text-[13px] font-bold text-white">{{ t('settings.lock.changeTitle') }}</h3>
        </div>

        <div>
          <label class="label" for="app-lock-current-change">{{ t('settings.lock.currentPasswordLabel') }}</label>
          <div class="relative">
            <input
              id="app-lock-current-change"
              v-model="currentPassword"
              class="input pe-12"
              :type="showCurrent ? 'text' : 'password'"
              autocomplete="current-password"
              maxlength="128"
              :placeholder="t('settings.lock.currentPasswordPlaceholder')"
              :disabled="busy"
            />
            <button
              class="btn btn-ghost btn-icon btn-sm absolute end-1.5 top-1/2 -translate-y-1/2"
              type="button"
              :title="showCurrent ? t('settings.lock.hidePassword') : t('settings.lock.showPassword')"
              :disabled="busy"
              @click="showCurrent = !showCurrent"
            >
              <MdiIcon :path="showCurrent ? mdiEyeOff : mdiEye" :size="17" />
            </button>
          </div>
        </div>

        <div class="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <label class="label" for="app-lock-new-change">{{ t('settings.lock.newPasswordTitle') }}</label>
            <div class="relative">
              <input
                id="app-lock-new-change"
                v-model="newPassword"
                class="input pe-12"
                :type="showNew ? 'text' : 'password'"
                autocomplete="new-password"
                maxlength="128"
                :placeholder="t('settings.lock.newPasswordPlaceholder')"
                :disabled="busy"
              />
              <button
                class="btn btn-ghost btn-icon btn-sm absolute end-1.5 top-1/2 -translate-y-1/2"
                type="button"
                :title="showNew ? t('settings.lock.hidePassword') : t('settings.lock.showPassword')"
                :disabled="busy"
                @click="showNew = !showNew"
              >
                <MdiIcon :path="showNew ? mdiEyeOff : mdiEye" :size="17" />
              </button>
            </div>
          </div>
          <div>
            <label class="label" for="app-lock-confirm-change">{{ t('settings.lock.confirmNewPasswordLabel') }}</label>
            <div class="relative">
              <input
                id="app-lock-confirm-change"
                v-model="confirmPassword"
                class="input pe-12"
                :type="showConfirm ? 'text' : 'password'"
                autocomplete="new-password"
                maxlength="128"
                :placeholder="t('settings.lock.repeatNewPasswordPlaceholder')"
                :disabled="busy"
              />
              <button
                class="btn btn-ghost btn-icon btn-sm absolute end-1.5 top-1/2 -translate-y-1/2"
                type="button"
                :title="showConfirm ? t('settings.lock.hidePassword') : t('settings.lock.showPassword')"
                :disabled="busy"
                @click="showConfirm = !showConfirm"
              >
                <MdiIcon :path="showConfirm ? mdiEyeOff : mdiEye" :size="17" />
              </button>
            </div>
          </div>
        </div>

        <div
          v-if="error"
          class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-3.5 py-2.5 text-[12.5px] text-rose-200"
          role="alert"
        >
          <MdiIcon :path="mdiAlertCircle" :size="15" class="mt-0.5 flex-none" />
          <p class="min-w-0 break-words">{{ error }}</p>
        </div>

        <div class="flex flex-wrap justify-end gap-2">
          <button class="btn btn-sm" type="button" :disabled="busy" @click="closePanel">{{ t('common.actions.cancel') }}</button>
          <button class="btn btn-primary btn-sm" type="submit" :disabled="busy">
            {{ busy ? t('settings.lock.updating') : t('settings.lock.updatePassword') }}
          </button>
        </div>
      </form>

      <!-- Disable app lock -->
      <form v-else class="glass-inset space-y-3 p-4" @submit.prevent="disable">
        <div class="flex items-center gap-2">
          <MdiIcon :path="mdiLockOpenOutline" :size="16" class="text-rose-300" />
          <h3 class="text-[13px] font-bold text-white">{{ t('settings.lock.disableTitle') }}</h3>
        </div>
        <p class="text-[12px] leading-relaxed text-slate-400">
          {{ t('settings.lock.disableText') }}
        </p>

        <div>
          <label class="label" for="app-lock-current-disable">{{ t('settings.lock.currentPasswordLabel') }}</label>
          <div class="relative">
            <input
              id="app-lock-current-disable"
              v-model="currentPassword"
              class="input pe-12"
              :type="showCurrent ? 'text' : 'password'"
              autocomplete="current-password"
              maxlength="128"
              :placeholder="t('settings.lock.currentPasswordPlaceholder')"
              :disabled="busy"
            />
            <button
              class="btn btn-ghost btn-icon btn-sm absolute end-1.5 top-1/2 -translate-y-1/2"
              type="button"
              :title="showCurrent ? t('settings.lock.hidePassword') : t('settings.lock.showPassword')"
              :disabled="busy"
              @click="showCurrent = !showCurrent"
            >
              <MdiIcon :path="showCurrent ? mdiEyeOff : mdiEye" :size="17" />
            </button>
          </div>
        </div>

        <div
          v-if="error"
          class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-3.5 py-2.5 text-[12.5px] text-rose-200"
          role="alert"
        >
          <MdiIcon :path="mdiAlertCircle" :size="15" class="mt-0.5 flex-none" />
          <p class="min-w-0 break-words">{{ error }}</p>
        </div>

        <div class="flex flex-wrap justify-end gap-2">
          <button class="btn btn-sm" type="button" :disabled="busy" @click="closePanel">{{ t('common.actions.cancel') }}</button>
          <button class="btn btn-danger btn-sm" type="submit" :disabled="busy">
            {{ busy ? t('settings.lock.disabling') : t('settings.lock.disable') }}
          </button>
        </div>
      </form>
    </template>
  </section>
</template>

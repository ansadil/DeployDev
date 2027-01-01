/**
 * @file Pinia store for toast notifications and the global confirm dialog.
 *
 * Provides a lightweight notification queue and a promise-based confirmation
 * helper used before destructive Docker and project operations.
 *
 * @module stores/ui
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:25:00Z
 *
 * @changelog
 *   - 2027-01-01T11:25:00Z | by AI Agent | Added optional type-to-confirm text requirement for critical destructive actions and prevented auto-confirm bypass when set
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized the default confirm action label through the i18n catalog
 *   - 2026-12-30T20:52:00Z | by Eng.Adel Agent | Honored the confirmDestructive setting by auto-confirming when disabled
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added toast queue and promise-based confirm dialog state
 */
import { defineStore } from 'pinia'
import { ref } from 'vue'
import { t } from '@/i18n'
import { useAppStore } from '@/stores/app'

/** Visual tone of a toast notification. */
export type ToastTone = 'success' | 'error' | 'info'

/** A single toast notification. */
export interface ToastItem {
  /** Unique toast id. */
  id: number
  /** Visual tone. */
  tone: ToastTone
  /** Message text. */
  message: string
}

/** State backing the global confirmation modal. */
export interface ConfirmState {
  /** Whether the modal is visible. */
  open: boolean
  /** Dialog title. */
  title: string
  /** Dialog body text. */
  message: string
  /** Primary action label. */
  confirmLabel: string
  /** Whether the primary action is destructive. */
  danger: boolean
  /** Exact text the user must retype before confirming; empty when not required. */
  requireText: string
  /** Pending promise resolver. */
  resolve: ((value: boolean) => void) | null
}

/**
 * UI feedback store.
 *
 * @returns {object} Toast and confirm helpers.
 */
export const useUiStore = defineStore('ui', () => {
  /** Active toasts. */
  const toasts = ref<ToastItem[]>([])
  /** Confirmation modal state. */
  const confirmState = ref<ConfirmState>({
    open: false,
    title: '',
    message: '',
    confirmLabel: t('common.actions.confirm'),
    danger: true,
    requireText: '',
    resolve: null,
  })
  let sequence = 0

  /**
   * Shows a transient toast notification.
   *
   * @param {string} message - Message text.
   * @param {ToastTone} tone - Visual tone.
   * @param {number} timeout - Auto-dismiss delay in milliseconds.
   * @returns {void}
   */
  function toast(message: string, tone: ToastTone = 'info', timeout = 4200): void {
    const id = ++sequence
    toasts.value.push({ id, tone, message })
    window.setTimeout(() => {
      toasts.value = toasts.value.filter((t) => t.id !== id)
    }, timeout)
  }

  /**
   * Removes a toast immediately.
   *
   * @param {number} id - Toast id.
   * @returns {void}
   */
  function dismissToast(id: number): void {
    toasts.value = toasts.value.filter((t) => t.id !== id)
  }

  /**
   * Opens a confirmation dialog and resolves with the user's choice.
   *
   * @param {object} options - Dialog options.
   * @param {string} options.title - Dialog title.
   * @param {string} options.message - Dialog message.
   * @param {string} [options.confirmLabel] - Confirm button label.
   * @param {boolean} [options.danger] - Style as destructive.
   * @param {string} [options.requireText] - Exact element name the user must retype to enable confirmation.
   * @returns {Promise<boolean>} True when confirmed.
   */
  function confirm(options: {
    title: string
    message: string
    confirmLabel?: string
    danger?: boolean
    requireText?: string
  }): Promise<boolean> {
    const requireText = options.requireText?.trim() ?? ''
    // Respect the "Confirm destructive actions" setting unless the action is a
    // critical delete that requires typing the element name; those always prompt.
    const app = useAppStore()
    if (!requireText && app.settingsLoaded && !app.settings.confirmDestructive) {
      return Promise.resolve(true)
    }
    confirmState.value.resolve?.(false)
    return new Promise<boolean>((resolve) => {
      confirmState.value = {
        open: true,
        title: options.title,
        message: options.message,
        confirmLabel: options.confirmLabel ?? t('common.actions.confirm'),
        danger: options.danger ?? true,
        requireText,
        resolve,
      }
    })
  }

  /**
   * Resolves the open confirmation dialog.
   *
   * @param {boolean} value - User decision.
   * @returns {void}
   */
  function answerConfirm(value: boolean): void {
    const resolve = confirmState.value.resolve
    confirmState.value = { ...confirmState.value, open: false, resolve: null }
    resolve?.(value)
  }

  return { toasts, confirmState, toast, dismissToast, confirm, answerConfirm }
})

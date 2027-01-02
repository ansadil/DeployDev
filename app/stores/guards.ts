/**
 * @file Global registry for unsaved editors and the leave-confirmation prompt.
 *
 * Components with editable drafts register an unsaved guard carrying a dirty
 * check, a save handler and a display label. Navigation guards, project sub-tab
 * switches, modal close requests and window close requests ask this store to
 * confirm leaving; when any guard is dirty a global prompt offers "Stay" or
 * "Save & go", saving every dirty draft before the action continues.
 *
 * @module stores/guards
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Resolved guard labels at prompt time so language switches update unsaved editor names
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized the dirty guard save failure message through the i18n catalog
 *   - 2027-01-01T10:43:04Z | by AI Agent | Added ignoreAndLeave action to discard unsaved drafts and continue the pending action
 *   - 2026-12-31T07:42:00Z | by AI Agent | Allowed save-triggered navigation through concurrent confirmLeave checks while a save is in progress
 *   - 2026-12-31T07:35:00Z | by AI Agent | Created unsaved-changes guard registry with leave confirmation, save-and-go flow and navigation bypass support
 */
import { defineStore } from 'pinia'
import { ref } from 'vue'
import { t } from '@/i18n'

/** One registered editor or form that may hold unsaved changes. */
export interface UnsavedGuard {
  /** Unique guard identifier. */
  id: string
  /** Human readable label naming the editor or form, or a getter so the label follows the active language. */
  label: string | (() => string)
  /** Returns true while the guard has unsaved changes. */
  isDirty: () => boolean
  /** Persists the draft; resolves true on success and false when saving was rejected. */
  save: () => Promise<boolean>
}

/** State backing the global unsaved-changes prompt. */
export interface UnsavedPromptState {
  /** Whether the prompt is visible. */
  open: boolean
  /** Labels of the dirty editors shown in the prompt. */
  labels: string[]
  /** Guard ids included in this prompt, or null when every dirty guard applies. */
  ids: string[] | null
  /** True while dirty guards are being saved. */
  busy: boolean
  /** Save failure message shown in the prompt. */
  error: string
  /** Pending promise resolver. */
  resolve: ((value: boolean) => void) | null
}

/**
 * Creates an empty hidden prompt state.
 *
 * @returns {UnsavedPromptState} Closed prompt state.
 */
function closedPrompt(): UnsavedPromptState {
  return { open: false, labels: [], ids: null, busy: false, error: '', resolve: null }
}

/**
 * Resolves a guard label for the unsaved-changes prompt.
 *
 * @private
 * @param {UnsavedGuard} guard - Registered editor or form guard.
 * @returns {string} Localized label for the current language.
 */
function resolveGuardLabel(guard: UnsavedGuard): string {
  return typeof guard.label === 'function' ? guard.label() : guard.label
}

/**
 * Unsaved-changes guard store.
 *
 * @returns {object} Guard registration and leave-confirmation helpers.
 */
export const useUnsavedGuardStore = defineStore('unsavedGuards', () => {
  /** Registered guards keyed by id; functions are read on demand, not rendered. */
  const registry = new Map<string, UnsavedGuard>()
  /** Visible leave-confirmation prompt state. */
  const prompt = ref<UnsavedPromptState>(closedPrompt())
  /** When true, the next router navigation skips the unsaved check once. */
  let bypassNextNavigation = false

  /**
   * Registers or replaces an unsaved guard.
   *
   * @param {UnsavedGuard} guard - Guard descriptor.
   * @returns {void}
   */
  function register(guard: UnsavedGuard): void {
    registry.set(guard.id, guard)
  }

  /**
   * Removes a guard when its component unmounts.
   *
   * @param {string} id - Guard identifier.
   * @returns {void}
   */
  function unregister(id: string): void {
    registry.delete(id)
  }

  /**
   * Collects currently dirty guards, optionally restricted to specific ids.
   *
   * @private
   * @param {string[] | null} [ids] - Guard ids to inspect, or null for all guards.
   * @returns {UnsavedGuard[]} Dirty guards in registration order.
   */
  function dirtyGuards(ids: string[] | null = null): UnsavedGuard[] {
    const dirty: UnsavedGuard[] = []
    for (const guard of registry.values()) {
      if (ids && !ids.includes(guard.id)) continue
      if (guard.isDirty()) dirty.push(guard)
    }
    return dirty
  }

  /**
   * Returns true when any registered guard currently has unsaved changes.
   *
   * @returns {boolean} True when at least one guard is dirty.
   */
  function hasUnsaved(): boolean {
    for (const guard of registry.values()) {
      if (guard.isDirty()) return true
    }
    return false
  }

  /**
   * Allows the next router navigation to skip the unsaved-changes check once.
   *
   * Used after explicit destructive actions (such as deleting the current
   * project) where the draft no longer has anywhere to be saved.
   *
   * @returns {void}
   */
  function allowNextNavigation(): void {
    bypassNextNavigation = true
  }

  /**
   * Consumes a pending one-shot navigation bypass.
   *
   * @returns {boolean} True when the next navigation should be allowed through.
   */
  function consumeNavigationBypass(): boolean {
    if (!bypassNextNavigation) return false
    bypassNextNavigation = false
    return true
  }

  /**
   * Confirms leaving the current edits, prompting when any guard is dirty.
   *
   * Resolves true immediately when nothing would be lost. When a prompt is
   * already open and idle, returns false so concurrent navigations stay put;
   * while a save is running (`busy`), navigation triggered by a guard's save
   * handler (for example opening a newly created project) is allowed through.
   *
   * @param {string[]} [ids] - Optional guard ids to check; omit to check every guard.
   * @returns {Promise<boolean>} True when leaving can proceed.
   */
  function confirmLeave(ids?: string[]): Promise<boolean> {
    const scope = ids && ids.length > 0 ? ids : null
    const dirty = dirtyGuards(scope)
    if (dirty.length === 0) return Promise.resolve(true)
    if (prompt.value.open) return Promise.resolve(prompt.value.busy)
    return new Promise<boolean>((resolve) => {
      prompt.value = {
        open: true,
        labels: dirty.map((guard) => resolveGuardLabel(guard)),
        ids: scope,
        busy: false,
        error: '',
        resolve,
      }
    })
  }

  /**
   * Dismisses the prompt and keeps the user on the current view ("Stay").
   *
   * @returns {void}
   */
  function stay(): void {
    const current = prompt.value
    if (!current.open || current.busy) return
    prompt.value = closedPrompt()
    current.resolve?.(false)
  }

  /**
   * Saves every dirty guard in the active prompt, then resolves the leave check.
   *
   * Stays on the current view and shows the failure message when any save
   * handler rejects or returns false, so typed text is never silently dropped.
   *
   * @returns {Promise<void>} Resolves when saving finishes or fails.
   */
  async function saveAndLeave(): Promise<void> {
    const current = prompt.value
    if (!current.open || current.busy) return
    const dirty = dirtyGuards(current.ids)
    if (dirty.length === 0) {
      prompt.value = closedPrompt()
      current.resolve?.(true)
      return
    }
    current.busy = true
    current.error = ''
    try {
      for (const guard of dirty) {
        const saved = await guard.save()
        if (!saved) {
          throw new Error(t('common.unsaved.saveFailed', { label: resolveGuardLabel(guard) }))
        }
      }
      prompt.value = closedPrompt()
      current.resolve?.(true)
    } catch (e: unknown) {
      current.busy = false
      current.error = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    }
  }

  /**
   * Dismisses the prompt and allows the pending action to continue without saving.
   *
   * Resolves the leave check as true ("Ignore & go") so navigation, tab switches,
   * modal closes, window close and actions proceed while dirty drafts are dropped.
   * Ignored while a save is already running.
   *
   * @returns {void}
   */
  function ignoreAndLeave(): void {
    const current = prompt.value
    if (!current.open || current.busy) return
    prompt.value = closedPrompt()
    current.resolve?.(true)
  }

  /**
   * Cancels a pending prompt without navigation, resolving it as "Stay".
   *
   * Used when the app locks or unmounts so no promise stays pending.
   *
   * @returns {void}
   */
  function dismissPrompt(): void {
    const current = prompt.value
    prompt.value = closedPrompt()
    current.resolve?.(false)
  }

  return {
    prompt,
    register,
    unregister,
    hasUnsaved,
    allowNextNavigation,
    consumeNavigationBypass,
    confirmLeave,
    stay,
    ignoreAndLeave,
    saveAndLeave,
    dismissPrompt,
  }
})

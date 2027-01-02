/**
 * @file Composable registering a component's unsaved-changes guard.
 *
 * Registers the dirty check and save handler with the global guard store during
 * setup so route changes, workspace tab actions, sub-tab switches, modal close
 * requests and window close requests can prompt before losing edits. The guard
 * is removed automatically when the component unmounts.
 *
 * @module composables/useUnsavedGuard
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Documented that guard labels may be getters so unsaved prompts follow the active language
 *   - 2026-12-31T07:35:00Z | by AI Agent | Created useUnsavedGuard composable for registering editor and form drafts with automatic cleanup
 */
import { onBeforeUnmount } from 'vue'
import { useUnsavedGuardStore, type UnsavedGuard } from '@/stores/guards'

/** Monotonic counter keeping auto-generated guard ids unique. */
let guardSequence = 0

/**
 * Registers an unsaved-changes guard for the current component.
 *
 * @param {Omit<UnsavedGuard, 'id'> & { id?: string }} options - Guard label or label getter, dirty check and save handler.
 * @returns {string} Guard identifier for targeted prompts via `confirmLeave([id])`.
 */
export function useUnsavedGuard(options: Omit<UnsavedGuard, 'id'> & { id?: string }): string {
  const guards = useUnsavedGuardStore()
  guardSequence += 1
  const id = options.id ?? `unsaved-guard-${guardSequence}`
  guards.register({ id, label: options.label, isDirty: options.isDirty, save: options.save })
  onBeforeUnmount(() => {
    guards.unregister(id)
  })
  return id
}

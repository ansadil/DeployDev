<script setup lang="ts">
/**
 * @file Global unsaved-changes confirmation prompt.
 *
 * Renders above every other dialog when leaving, switching tabs, closing a
 * modal or closing the window would discard dirty drafts. Lists the affected
 * editors and offers "Stay" to keep editing or "Save & go" to save every dirty
 * draft and then continue the pending action.
 *
 * @module components/ui/UnsavedChangesModal
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2026-12-31T07:42:00Z
 *
 * @changelog
 *   - 2026-12-31T07:42:00Z | by AI Agent | Used the loading spinner icon while saving dirty drafts
 *   - 2026-12-31T07:35:00Z | by AI Agent | Created unsaved-changes prompt with dirty editor list, Stay action and Save & go progress/error states
 */
import { onBeforeUnmount, onMounted, watch } from 'vue'
import { mdiAlertCircle, mdiContentSaveAlertOutline, mdiContentSaveOutline, mdiLoading, mdiPencilOutline } from '@mdi/js'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import { useUnsavedGuardStore } from '@/stores/guards'

const guards = useUnsavedGuardStore()

/**
 * Handles Escape while the prompt is open, keeping the user on the current view.
 *
 * @param {KeyboardEvent} event - Global keyboard event.
 * @returns {void}
 */
function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && guards.prompt.open) {
    event.preventDefault()
    event.stopPropagation()
    guards.stay()
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown, true))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown, true))

watch(
  () => guards.prompt.open,
  (open) => {
    if (!open) return
    const active = document.activeElement
    if (active instanceof HTMLElement) active.blur()
  },
)
</script>

<template>
  <Teleport to="body">
    <Transition name="view">
      <div
        v-if="guards.prompt.open"
        class="fixed inset-0 z-[120] flex items-center justify-center p-4"
        style="background: rgba(2, 5, 12, 0.72); backdrop-filter: blur(8px)"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="unsaved-changes-title"
        @mousedown.self="guards.stay"
      >
        <div class="glass fade-up flex w-full max-w-lg flex-col">
          <header class="flex items-start gap-3 border-b border-white/[0.07] px-5 py-4">
            <div
              class="flex h-10 w-10 flex-none items-center justify-center rounded-2xl border border-amber-400/25 bg-amber-400/10 text-amber-300"
            >
              <MdiIcon :path="mdiContentSaveAlertOutline" :size="22" />
            </div>
            <div class="min-w-0 flex-1">
              <h2 id="unsaved-changes-title" class="text-base font-bold tracking-tight text-white">Unsaved changes</h2>
              <p class="mt-0.5 text-xs text-slate-400">Your edits have not been saved yet.</p>
            </div>
          </header>

          <div class="scroll-area max-h-[60vh] space-y-3 overflow-y-auto px-5 py-4">
            <p class="text-sm leading-relaxed text-slate-300">
              If you continue now, the following unsaved text will be lost. Save your changes first, or stay on this
              screen to keep editing.
            </p>
            <ul class="space-y-1.5">
              <li
                v-for="label in guards.prompt.labels"
                :key="label"
                class="glass-inset flex items-center gap-2.5 px-3 py-2 text-[12.5px] font-semibold text-slate-100"
              >
                <MdiIcon :path="mdiPencilOutline" :size="14" class="accent-text flex-none" />
                <span class="min-w-0 truncate">{{ label }}</span>
              </li>
            </ul>
            <div
              v-if="guards.prompt.error"
              class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-3.5 py-2.5 text-[12px] text-rose-200"
            >
              <MdiIcon :path="mdiAlertCircle" :size="15" class="mt-0.5 flex-none" />
              <p class="min-w-0 break-words">{{ guards.prompt.error }}</p>
            </div>
          </div>

          <footer class="flex flex-wrap items-center justify-end gap-2 border-t border-white/[0.07] px-5 py-3.5">
            <button class="btn" type="button" :disabled="guards.prompt.busy" @click="guards.stay">
              Stay
            </button>
            <button class="btn btn-primary" type="button" :disabled="guards.prompt.busy" @click="guards.saveAndLeave">
              <MdiIcon
                :path="guards.prompt.busy ? mdiLoading : mdiContentSaveOutline"
                :size="16"
                :class="{ spin: guards.prompt.busy }"
              />
              {{ guards.prompt.busy ? 'Saving…' : 'Save & go' }}
            </button>
          </footer>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

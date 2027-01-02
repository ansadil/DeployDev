<script setup lang="ts">
/**
 * @file Global unsaved-changes confirmation prompt.
 *
 * Renders above every other dialog when leaving, switching tabs, closing a
 * modal or closing the window would discard dirty drafts. Lists the affected
 * editors and offers "Stay" to keep editing, "Ignore & go" to discard drafts and
 * continue, or "Save & go" to save every dirty draft and then continue.
 *
 * @module components/ui/UnsavedChangesModal
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized unsaved-changes prompt title, body, editor label description and actions
 *   - 2027-01-01T10:43:04Z | by AI Agent | Added Ignore & go action that discards unsaved drafts and continues the pending action
 *   - 2027-01-01T10:21:19Z | by AI Agent | Used the theme-aware modal backdrop variable so light mode dims softly
 *   - 2026-12-31T07:42:00Z | by AI Agent | Used the loading spinner icon while saving dirty drafts
 *   - 2026-12-31T07:35:00Z | by AI Agent | Created unsaved-changes prompt with dirty editor list, Stay action and Save & go progress/error states
 */
import { onBeforeUnmount, onMounted, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiAlertCircle, mdiContentSaveAlertOutline, mdiContentSaveOutline, mdiLoading, mdiPencilOutline } from '@mdi/js'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import { useUnsavedGuardStore } from '@/stores/guards'

const guards = useUnsavedGuardStore()
const { t } = useI18n()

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
        style="background: var(--modal-backdrop); backdrop-filter: blur(8px)"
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
              <h2 id="unsaved-changes-title" class="text-base font-bold tracking-tight text-white">{{ t('common.unsaved.title') }}</h2>
              <p class="mt-0.5 text-xs text-slate-400">{{ t('common.unsaved.subtitle') }}</p>
            </div>
          </header>

          <div class="scroll-area max-h-[60vh] space-y-3 overflow-y-auto px-5 py-4">
            <p class="text-sm leading-relaxed text-slate-300">
              {{ t('common.unsaved.message') }}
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
              {{ t('common.unsaved.stay') }}
            </button>
            <button
              class="btn btn-ghost btn-danger-ghost"
              type="button"
              :disabled="guards.prompt.busy"
              @click="guards.ignoreAndLeave"
            >
              {{ t('common.unsaved.ignoreAndGo') }}
            </button>
            <button class="btn btn-primary" type="button" :disabled="guards.prompt.busy" @click="guards.saveAndLeave">
              <MdiIcon
                :path="guards.prompt.busy ? mdiLoading : mdiContentSaveOutline"
                :size="16"
                :class="{ spin: guards.prompt.busy }"
              />
              {{ guards.prompt.busy ? t('common.unsaved.saving') : t('common.unsaved.saveAndGo') }}
            </button>
          </footer>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

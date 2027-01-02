<script setup lang="ts">
/**
 * @file Glassmorphism modal dialog shell.
 *
 * Teleports a centered frosted dialog to the body, supports optional icon and
 * subtitle, header/footer slots, escape-to-close and backdrop dismissal.
 * Open dialogs are tracked on a stack so a confirmation overlay stays above
 * its parent modal and closing the confirmation returns to that parent.
 *
 * @module components/ui/BaseModal
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-02T12:05:00+03:00
 *
 * @changelog
 *   - 2027-01-02T12:05:00+03:00 | by AI Agent | Stacked nested dialogs, raised each new overlay, and closed only the topmost modal so disconnect confirm returns to the networks dialog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized the close button label through the i18n catalog
 *   - 2027-01-01T10:21:19Z | by AI Agent | Used the theme-aware modal backdrop variable so light mode dims softly
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created reusable glass modal dialog component
 */
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiClose } from '@mdi/js'
import { isTopModal, modalIndex, popModal, pushModal } from '@/lib/modalStack'
import MdiIcon from './MdiIcon.vue'

const { t } = useI18n()

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    subtitle?: string
    icon?: string
    width?: string
    dismissible?: boolean
    layer?: number
  }>(),
  { subtitle: '', icon: '', width: 'max-w-lg', dismissible: true, layer: 0 },
)
const emit = defineEmits<{ (e: 'close'): void }>()

/** Stack token assigned while this dialog is open. */
const stackId = ref(0)

/** Overlay z-index: explicit layer, otherwise stacked above earlier dialogs. */
const overlayStyle = computed(() => {
  const stacked = stackId.value ? 50 + Math.max(0, modalIndex(stackId.value)) * 20 : 50
  return {
    background: 'var(--modal-backdrop)',
    backdropFilter: 'blur(8px)',
    zIndex: props.layer > 0 ? props.layer : stacked,
  }
})

/**
 * Registers or unregisters this dialog on the open-modal stack.
 *
 * @param {boolean} open - Whether the dialog is visible.
 * @returns {void}
 */
function syncStack(open: boolean): void {
  if (open && !stackId.value) {
    stackId.value = pushModal()
    return
  }
  if (!open && stackId.value) {
    popModal(stackId.value)
    stackId.value = 0
  }
}

/**
 * Returns whether this dialog is the topmost open modal.
 *
 * @returns {boolean} True when dismiss gestures should apply to this dialog.
 */
function isActiveLayer(): boolean {
  return Boolean(stackId.value) && isTopModal(stackId.value)
}

/**
 * Closes the dialog from the backdrop or close button.
 *
 * @returns {void}
 */
function requestClose(): void {
  if (props.dismissible && isActiveLayer()) emit('close')
}

/**
 * Handles the global Escape key while this dialog is the topmost modal.
 *
 * @param {KeyboardEvent} event - Keyboard event.
 * @returns {void}
 */
function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && props.open && isActiveLayer()) {
    event.stopPropagation()
    requestClose()
  }
}

watch(
  () => props.open,
  (open) => {
    syncStack(open)
    if (open) window.addEventListener('keydown', onKeydown)
    else window.removeEventListener('keydown', onKeydown)
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  if (stackId.value) popModal(stackId.value)
})
</script>

<template>
  <Teleport to="body">
    <Transition name="view">
      <div
        v-if="open"
        class="fixed inset-0 flex items-center justify-center p-4"
        :style="overlayStyle"
        @click.self="requestClose"
      >
        <div class="glass fade-up flex max-h-[90vh] w-full flex-col" :class="width">
          <header class="flex items-start gap-3 border-b border-white/[0.07] px-5 py-4">
            <div
              v-if="icon"
              class="accent-grad flex h-10 w-10 flex-none items-center justify-center rounded-2xl text-slate-950 shadow-lg"
            >
              <MdiIcon :path="icon" :size="22" />
            </div>
            <div class="min-w-0 flex-1">
              <h2 class="truncate text-base font-bold tracking-tight text-white">{{ title }}</h2>
              <p v-if="subtitle" class="mt-0.5 truncate text-xs text-slate-400">{{ subtitle }}</p>
            </div>
            <button class="btn btn-ghost btn-icon" type="button" :title="t('common.base.close')" @click="requestClose">
              <MdiIcon :path="mdiClose" :size="20" />
            </button>
          </header>
          <div class="scroll-area flex-1 overflow-y-auto px-5 py-4">
            <slot />
          </div>
          <footer v-if="$slots.footer" class="flex items-center justify-end gap-2 border-t border-white/[0.07] px-5 py-3.5">
            <slot name="footer" />
          </footer>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

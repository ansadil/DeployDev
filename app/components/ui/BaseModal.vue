<script setup lang="ts">
/**
 * @file Glassmorphism modal dialog shell.
 *
 * Teleports a centered frosted dialog to the body, supports optional icon and
 * subtitle, header/footer slots, escape-to-close and backdrop dismissal.
 *
 * @module components/ui/BaseModal
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized the close button label through the i18n catalog
 *   - 2027-01-01T10:21:19Z | by AI Agent | Used the theme-aware modal backdrop variable so light mode dims softly
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created reusable glass modal dialog component
 */
import { onBeforeUnmount, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiClose } from '@mdi/js'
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
  }>(),
  { subtitle: '', icon: '', width: 'max-w-lg', dismissible: true },
)
const emit = defineEmits<{ (e: 'close'): void }>()

/**
 * Closes the dialog from the backdrop or close button.
 *
 * @returns {void}
 */
function requestClose(): void {
  if (props.dismissible) emit('close')
}

/**
 * Handles the global Escape key while the dialog is open.
 *
 * @param {KeyboardEvent} event - Keyboard event.
 * @returns {void}
 */
function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && props.open) requestClose()
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <Transition name="view">
      <div
        v-if="open"
        class="fixed inset-0 z-50 flex items-center justify-center p-4"
        style="background: var(--modal-backdrop); backdrop-filter: blur(8px)"
        @mousedown.self="requestClose"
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

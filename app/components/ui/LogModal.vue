<script setup lang="ts">
/**
 * @file Terminal-style log modal for streamed and historical operation logs.
 *
 * Renders colored stdout/stderr/system chunks with auto-scroll, a running
 * indicator, cancel and close controls, and falls back to static text for
 * saved deployment logs.
 *
 * @module components/ui/LogModal
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-30T10:00:00Z
 *
 * @changelog
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created streamed log modal with auto-scroll, cancel and static text support
 */
import { nextTick, ref, watch } from 'vue'
import { mdiCheckCircle, mdiCloseCircle, mdiConsole, mdiStopCircleOutline } from '@mdi/js'
import type { LogChunk } from '@/lib/types'
import BaseModal from './BaseModal.vue'
import MdiIcon from './MdiIcon.vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    subtitle?: string
    chunks?: LogChunk[]
    text?: string | null
    running?: boolean
    error?: string
  }>(),
  { subtitle: '', chunks: () => [], text: '', running: false, error: '' },
)
const emit = defineEmits<{ (e: 'close'): void; (e: 'cancel'): void }>()

/** Scrollable console element used for auto-scrolling. */
const consoleEl = ref<HTMLElement | null>(null)

/**
 * Scrolls the console to the bottom after new output arrives.
 *
 * @returns {Promise<void>} Resolves after the DOM update.
 */
async function scrollToBottom(): Promise<void> {
  await nextTick()
  const el = consoleEl.value
  if (el) el.scrollTop = el.scrollHeight
}

watch(
  () => [props.open, props.chunks.length, props.text],
  () => {
    if (props.open) void scrollToBottom()
  },
)
</script>

<template>
  <BaseModal
    :open="open"
    :title="title"
    :subtitle="subtitle"
    :icon="mdiConsole"
    width="max-w-4xl"
    @close="emit('close')"
  >
    <div ref="consoleEl" class="code-surface scroll-area h-[52vh] min-h-[280px] overflow-auto p-4">
      <template v-if="chunks && chunks.length">
        <span
          v-for="(chunk, index) in chunks"
          :key="index"
          class="log-line"
          :class="{
            'log-system': chunk.stream === 'system',
            'log-stderr': chunk.stream === 'stderr' || chunk.stream === 'error',
            'log-stdout': chunk.stream === 'stdout' || chunk.stream === 'done',
          }"
          >{{ chunk.data }}</span
        >
      </template>
      <pre v-else-if="text" class="mono log-line log-stdout m-0 whitespace-pre-wrap">{{ text }}</pre>
      <p v-else class="m-0 text-xs text-slate-500">Waiting for output…</p>
    </div>
    <template #footer>
      <div class="mr-auto flex items-center gap-2 text-xs">
        <template v-if="running">
          <span class="accent-text flex items-center gap-2 font-semibold">
            <span class="h-2 w-2 animate-pulse rounded-full" style="background: var(--accent)" />
            Running
          </span>
        </template>
        <template v-else-if="error">
          <MdiIcon :path="mdiCloseCircle" :size="16" class="text-rose-400" />
          <span class="text-rose-300">Finished with errors</span>
        </template>
        <template v-else>
          <MdiIcon :path="mdiCheckCircle" :size="16" class="text-emerald-400" />
          <span class="text-slate-400">Finished</span>
        </template>
      </div>
      <button v-if="running" class="btn btn-danger btn-sm" type="button" @click="emit('cancel')">
        <MdiIcon :path="mdiStopCircleOutline" :size="16" />
        Cancel operation
      </button>
      <button class="btn btn-sm" type="button" @click="emit('close')">Close</button>
    </template>
  </BaseModal>
</template>

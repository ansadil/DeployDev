<script setup lang="ts">
/**
 * @file Small status pill with a colored dot for states and deployment statuses.
 *
 * Maps Docker container/service states and deployment statuses to semantic pill
 * tones with an optional pulse dot while running.
 *
 * @module components/ui/StatusPill
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-30T10:00:00Z
 *
 * @changelog
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created status pill component for container, service and deployment states
 */
import { computed } from 'vue'
import { stateTone } from '@/lib/format'

const props = withDefaults(
  defineProps<{
    state: string
    label?: string
    tone?: 'success' | 'warn' | 'danger' | 'muted' | 'info' | 'accent'
  }>(),
  { label: '', tone: undefined },
)

/**
 * Resolves the semantic tone class for the pill.
 *
 * @returns {string} CSS class names.
 */
const pillClass = computed<string>(() => {
  const raw = (props.state || '').toLowerCase()
  if (props.tone) return `pill-${props.tone === 'muted' ? '' : props.tone}`.trim()
  if (raw === 'success' || raw === 'online') return 'pill-success'
  if (raw === 'failed' || raw === 'offline' || raw === 'error') return 'pill-danger'
  if (raw === 'running' || raw === 'info') return 'pill-info'
  if (raw === 'cancelled' || raw === 'paused') return 'pill-warn'
  const tone = stateTone(raw)
  return tone === 'muted' ? '' : `pill-${tone === 'warn' ? 'warn' : tone}`
})

/**
 * Returns the visible label, falling back to the raw state.
 *
 * @returns {string} Display text.
 */
const text = computed<string>(() => props.label || props.state || 'unknown')
</script>

<template>
  <span class="pill" :class="pillClass">
    <span class="h-1.5 w-1.5 rounded-full bg-current" />
    {{ text }}
  </span>
</template>

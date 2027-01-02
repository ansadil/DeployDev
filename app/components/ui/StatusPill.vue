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
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized known state labels through the i18n catalog while keeping custom labels verbatim
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created status pill component for container, service and deployment states
 */
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { stateTone } from '@/lib/format'

const { t, te } = useI18n()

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
 * Returns the visible label, translating known states and falling back to the raw state.
 *
 * @returns {string} Display text.
 */
const text = computed<string>(() => {
  if (props.label) return props.label
  if (!props.state) return t('common.statusPill.unknown')
  const key = `common.status.${props.state.toLowerCase()}`
  return te(key) ? t(key) : props.state
})
</script>

<template>
  <span class="pill" :class="pillClass">
    <span class="h-1.5 w-1.5 rounded-full bg-current" />
    {{ text }}
  </span>
</template>

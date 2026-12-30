<script setup lang="ts">
/**
 * @file Reusable Material Design Icon renderer.
 *
 * Renders an `@mdi/js` path as an inline SVG with customizable size, bundled
 * locally so the interface works fully offline.
 *
 * @module components/ui/MdiIcon
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-30T10:00:00Z
 *
 * @changelog
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created Material Design icon component
 */
import { computed } from 'vue'

const props = withDefaults(defineProps<{ path: string; size?: number | string }>(), { size: 20 })

/**
 * Converts the size prop into a CSS length value.
 *
 * @returns {string} CSS width/height value.
 */
const dimension = computed<string>(() => (typeof props.size === 'number' ? `${props.size}px` : props.size))
</script>

<template>
  <svg :width="dimension" :height="dimension" viewBox="0 0 24 24" class="inline-block shrink-0" aria-hidden="true">
    <path :d="path" fill="currentColor" />
  </svg>
</template>

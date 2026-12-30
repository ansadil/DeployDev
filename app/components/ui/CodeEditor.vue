<script setup lang="ts">
/**
 * @file CodeMirror 6 editor wrapper for compose YAML and env files.
 *
 * Bundles CodeMirror locally with line numbers, history, active line highlight
 * and YAML syntax highlighting, keeping the editor value synced via v-model
 * without triggering update loops.
 *
 * @module components/ui/CodeEditor
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-30T10:00:00Z
 *
 * @changelog
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created CodeMirror wrapper component for compose and env editing
 */
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { EditorState } from '@codemirror/state'
import {
  EditorView,
  drawSelection,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
} from '@codemirror/view'
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands'
import { yaml } from '@codemirror/lang-yaml'
import { oneDark } from '@codemirror/theme-one-dark'

const props = withDefaults(
  defineProps<{
    modelValue: string
    language?: 'yaml' | 'env' | 'text'
    readonly?: boolean
    height?: string
  }>(),
  { language: 'yaml', readonly: false, height: '420px' },
)
const emit = defineEmits<{ (e: 'update:modelValue', value: string): void }>()

/** Host container for the CodeMirror view. */
const host = ref<HTMLElement | null>(null)
/** Active CodeMirror view instance. */
let view: EditorView | null = null

/**
 * Builds the extension list for the current editor mode.
 *
 * @private
 * @returns {unknown[]} CodeMirror extensions.
 */
function extensions(): unknown[] {
  const list: unknown[] = [
    lineNumbers(),
    highlightActiveLineGutter(),
    highlightActiveLine(),
    highlightSpecialChars(),
    drawSelection(),
    history(),
    keymap.of([...defaultKeymap, ...historyKeymap, indentWithTab]),
    EditorView.lineWrapping,
    oneDark,
    EditorView.theme({
      '&': { backgroundColor: 'transparent', height: '100%' },
      '.cm-content': { caretColor: '#22d3ee' },
      '.cm-activeLine': { backgroundColor: 'rgba(255,255,255,0.035)' },
      '.cm-activeLineGutter': { backgroundColor: 'rgba(255,255,255,0.04)' },
    }),
    EditorView.updateListener.of((update) => {
      if (update.docChanged) {
        emit('update:modelValue', update.state.doc.toString())
      }
    }),
  ]
  if (props.language === 'yaml') list.push(yaml())
  if (props.readonly) list.push(EditorView.editable.of(false))
  return list
}

onMounted(() => {
  if (!host.value) return
  view = new EditorView({
    state: EditorState.create({ doc: props.modelValue, extensions: extensions() as never[] }),
    parent: host.value,
  })
})

watch(
  () => props.modelValue,
  (value) => {
    if (view && value !== view.state.doc.toString()) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } })
    }
  },
)

onBeforeUnmount(() => {
  view?.destroy()
  view = null
})
</script>

<template>
  <div ref="host" class="cm-shell" :style="{ height }" />
</template>

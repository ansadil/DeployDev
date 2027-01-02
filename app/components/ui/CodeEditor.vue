<script setup lang="ts">
/**
 * @file CodeMirror 6 editor wrapper for compose YAML and env files.
 *
 * Bundles CodeMirror locally with line numbers, history, active line highlight
 * and YAML syntax highlighting, keeping the editor value synced via v-model
 * without triggering update loops. Swaps between the dark and light syntax
 * themes when the document theme attribute changes.
 *
 * @module components/ui/CodeEditor
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T10:21:19Z
 *
 * @changelog
 *   - 2027-01-01T10:21:19Z | by AI Agent | Switched the CodeMirror theme with app dark and light modes using a compartment and observer
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Created CodeMirror wrapper component for compose and env editing
 */
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Compartment, EditorState } from '@codemirror/state'
import { defaultHighlightStyle, syntaxHighlighting } from '@codemirror/language'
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
/** Compartment wrapping the active theme extensions for live theme switches. */
const themeCompartment = new Compartment()
/** Observes document theme attribute changes while the editor is mounted. */
let themeObserver: MutationObserver | null = null

/**
 * Reads the active application theme from the document root.
 *
 * @private
 * @returns {'dark' | 'light'} Current theme key.
 */
function currentTheme(): 'dark' | 'light' {
  return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark'
}

/**
 * Builds theme and syntax highlighting extensions for the active app theme.
 *
 * @private
 * @returns {unknown[]} CodeMirror theme extensions.
 */
function themeExtensions(): unknown[] {
  const light = currentTheme() === 'light'
  const base = EditorView.theme(
    {
      '&': { backgroundColor: 'transparent', height: '100%' },
      '.cm-content': { caretColor: 'var(--accent-ink)' },
      '.cm-activeLine': { backgroundColor: light ? 'rgba(15, 23, 42, 0.04)' : 'rgba(255, 255, 255, 0.035)' },
      '.cm-activeLineGutter': { backgroundColor: light ? 'rgba(15, 23, 42, 0.05)' : 'rgba(255, 255, 255, 0.04)' },
    },
    { dark: !light },
  )
  return light ? [base, syntaxHighlighting(defaultHighlightStyle, { fallback: true })] : [oneDark, base]
}

/**
 * Reconfigures the CodeMirror theme compartment after a theme change.
 *
 * @private
 * @returns {void}
 */
function refreshTheme(): void {
  if (!view) return
  view.dispatch({ effects: themeCompartment.reconfigure(themeExtensions() as never[]) })
}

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
    themeCompartment.of(themeExtensions() as never[]),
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
  themeObserver = new MutationObserver(() => refreshTheme())
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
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
  themeObserver?.disconnect()
  themeObserver = null
  view?.destroy()
  view = null
})
</script>

<template>
  <div ref="host" class="cm-shell" :style="{ height }" />
</template>

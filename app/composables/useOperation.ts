/**
 * @file Composable managing a cancelable streamed operation and its log modal.
 *
 * Wraps deploy, compose, image pull and follow-log commands so views can start
 * an operation, receive live log chunks, show a shared log modal, cancel the
 * backend stream, and run a completion callback to refresh state.
 *
 * @module composables/useOperation
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized the empty log output fallback text through the i18n catalog
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Changed showStaticLog to write operation refs so historical logs open in the shared modal
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added operation runner composable with streamed chunks, cancellation and toast errors
 */
import { ref } from 'vue'
import { t } from '@/i18n'
import * as api from '@/lib/api'
import { newOpId } from '@/lib/format'
import type { LogChunk } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

/** Maximum chunks retained in memory for the live log view. */
const MAX_CHUNKS = 4000

/**
 * Creates a reactive operation runner bound to a log modal.
 *
 * @returns {object} Reactive modal state and runner helpers.
 */
export function useOperation() {
  const ui = useUiStore()
  /** Whether the log modal is visible. */
  const open = ref(false)
  /** Modal title. */
  const title = ref('')
  /** Modal subtitle. */
  const subtitle = ref('')
  /** Whether an operation is currently running. */
  const running = ref(false)
  /** Live chunks received from the backend. */
  const chunks = ref<LogChunk[]>([])
  /** Last error message. */
  const error = ref('')
  /** Current operation id. */
  const opId = ref('')

  /**
   * Appends a chunk while keeping the buffer bounded.
   *
   * @private
   * @param {LogChunk} chunk - Incoming chunk.
   * @returns {void}
   */
  function pushChunk(chunk: LogChunk): void {
    if (chunk.stream === 'done') return
    chunks.value.push(chunk)
    if (chunks.value.length > MAX_CHUNKS) {
      chunks.value.splice(0, chunks.value.length - MAX_CHUNKS)
    }
  }

  /**
   * Runs an executor with a fresh operation id and live chunk callback.
   *
   * @param {string} titleText - Modal title.
   * @param {string} subtitleText - Modal subtitle.
   * @param {(opId: string, onChunk: (chunk: LogChunk) => void) => Promise<T>} executor - Function invoking the backend stream.
   * @param {(result: T) => void | Promise<void>} [onDone] - Optional completion callback.
   * @returns {Promise<T | undefined>} Result on success, or undefined on error.
   */
  async function run<T>(
    titleText: string,
    subtitleText: string,
    executor: (id: string, onChunk: (chunk: LogChunk) => void) => Promise<T>,
    onDone?: (result: T) => void | Promise<void>,
  ): Promise<T | undefined> {
    const id = newOpId()
    opId.value = id
    title.value = titleText
    subtitle.value = subtitleText
    chunks.value = []
    error.value = ''
    open.value = true
    running.value = true
    try {
      const result = await executor(id, pushChunk)
      if (onDone) await onDone(result)
      return result
    } catch (e: unknown) {
      const message = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
      error.value = message
      chunks.value.push({ stream: 'stderr', data: `\n✗ ${message}\n` })
      ui.toast(message, 'error')
      return undefined
    } finally {
      if (opId.value === id) running.value = false
    }
  }

  /**
   * Asks the backend to cancel the active operation.
   *
   * @returns {Promise<void>} Resolves when the signal was sent.
   */
  async function cancel(): Promise<void> {
    if (!running.value || !opId.value) return
    try {
      await api.cancelOperation(opId.value)
    } catch (e: unknown) {
      ui.toast(typeof e === 'string' ? e : String(e), 'error')
    }
  }

  /**
   * Closes the modal when no operation is running.
   *
   * @returns {void}
   */
  function close(): void {
    if (running.value) return
    open.value = false
  }

  return { open, title, subtitle, running, chunks, error, opId, run, cancel, close }
}

/**
 * Opens a static (already finished) log in a fresh operation modal state.
 *
 * @param {object} op - Operation state returned by `useOperation` (refs are written directly).
 * @param {string} titleText - Modal title.
 * @param {string} subtitleText - Modal subtitle.
 * @param {string} text - Full log text.
 * @returns {void}
 */
export function showStaticLog(
  op: Pick<ReturnType<typeof useOperation>, 'open' | 'title' | 'subtitle' | 'running' | 'chunks' | 'error'>,
  titleText: string,
  subtitleText: string,
  text: string,
): void {
  op.title.value = titleText
  op.subtitle.value = subtitleText
  op.chunks.value = [{ stream: 'stdout', data: text || t('common.log.noOutput') }]
  op.error.value = ''
  op.running.value = false
  op.open.value = true
}

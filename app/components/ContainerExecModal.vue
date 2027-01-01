<script setup lang="ts">
/**
 * @file Interactive CLI console for executing shell commands inside a container.
 *
 * Opens as a terminal-style modal bound to one container. Commands are sent to
 * the backend `exec_container` command which runs `docker exec … <shell> -c`
 * and streams stdout/stderr chunks into the transcript. Supports persisted
 * command history (↑/↓), quick command chips, shell selection, cancellation,
 * Ctrl+L clear and built-in `help`, `clear` and `exit` shortcuts.
 *
 * @module components/ContainerExecModal
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T08:00:00Z
 *
 * @changelog
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized container exec console strings to Arabic and added RTL-safe layout classes
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T21:23:56Z | by Eng.Adel Agent | Created container exec CLI modal with streamed output, history, quick commands, shell selection and cancellation
 */
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiAlertCircleOutline, mdiConsoleLine, mdiPlay, mdiStopCircleOutline } from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import { newOpId, shortId } from '@/lib/format'
import type { LogChunk } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

const props = withDefaults(
  defineProps<{
    open: boolean
    hostId: string
    containerId: string
    containerName?: string
    image?: string
    running?: boolean
  }>(),
  { containerName: '', image: '', running: false },
)
const emit = defineEmits<{ (e: 'close'): void }>()

const { t } = useI18n()

/** Stream chunk stored inside one transcript entry. */
interface ExecChunk {
  /** Stream label: `stdout`, `stderr` or `system`. */
  stream: string
  /** Plain text payload with ANSI escapes already stripped. */
  data: string
}

/** One command line and its streamed output in the console transcript. */
interface ExecEntry {
  /** Monotonic entry id used as Vue key. */
  id: number
  /** Command line entered by the user. */
  command: string
  /** Shell executable used for this command. */
  shell: string
  /** Streamed output chunks. */
  chunks: ExecChunk[]
  /** Exit code once finished, or null while running. */
  exitCode: number | null
  /** True while the command is still executing. */
  running: boolean
  /** True when the user cancelled the command. */
  cancelled: boolean
  /** True when the backend call failed before the process started. */
  failed: boolean
}

/** localStorage key for persisted command history. */
const HISTORY_KEY = 'deploydev.exec.history.v1'

/** Shell executables accepted by the backend exec command. */
const SHELLS = ['sh', 'bash', 'ash', 'dash', 'zsh']

/** Quick commands offered as one-click chips under the terminal. */
const QUICK_COMMANDS = ['ls -la', 'pwd', 'whoami', 'env', 'ps aux', 'cat /etc/os-release', 'df -h']

/** Built-in help text shown by the `help` command, translated for the active locale. */
const helpText = computed(() =>
  [
    t('hosts.exec.help.title'),
    t('hosts.exec.help.help'),
    t('hosts.exec.help.clear'),
    t('hosts.exec.help.exit'),
    '',
    t('hosts.exec.help.runAs', {
      container: '<container>',
      shell: '<shell>',
      command: '<command>',
    }),
    t('hosts.exec.help.keys'),
    '',
  ].join('\n'),
)

const ui = useUiStore()

/** Committed transcript entries. */
const entries = ref<ExecEntry[]>([])
/** Current command line in the prompt input. */
const input = ref('')
/** Selected shell executable for new commands. */
const shell = ref('sh')
/** True while a command is executing. */
const isRunning = ref(false)
/** True after the user requested cancellation for the active command. */
const cancelling = ref(false)
/** Operation id of the command currently streaming. */
const activeOpId = ref('')
/** Command history, newest last. */
const history = ref<string[]>(loadHistory())
/** Cursor into command history; `-1` means editing a fresh line. */
const historyIndex = ref(-1)
/** Stashed input restored when navigating past the newest history entry. */
const historyDraft = ref('')
/** Monotonic entry id counter. */
let entrySeq = 0

/** Prompt input element. */
const inputEl = ref<HTMLInputElement | null>(null)
/** Scrollable transcript element. */
const outputEl = ref<HTMLElement | null>(null)

/** Display name for the container, falling back to a short id. */
const displayName = computed(() => props.containerName || shortId(props.containerId, 12))

/** Shell-style prompt label rendered before commands and input. */
const prompt = computed(() => `${displayName.value} $`)

/** Modal subtitle describing the docker exec invocation. */
const subtitle = computed(() => {
  const target = props.image || shortId(props.containerId, 12)
  return `${target} · docker exec ${shell.value} -c`
})

/**
 * Loads persisted command history from local storage.
 *
 * @private
 * @returns {string[]} Stored commands, newest last.
 */
function loadHistory(): string[] {
  try {
    const raw = window.localStorage.getItem(HISTORY_KEY)
    if (!raw) return []
    const parsed: unknown = JSON.parse(raw)
    return Array.isArray(parsed)
      ? parsed.filter((item): item is string => typeof item === 'string').slice(-100)
      : []
  } catch {
    return []
  }
}

/**
 * Persists the current command history to local storage.
 *
 * @private
 * @returns {void}
 */
function persistHistory(): void {
  try {
    window.localStorage.setItem(HISTORY_KEY, JSON.stringify(history.value))
  } catch {
    // Storage may be unavailable; history stays in memory for this session.
  }
}

/**
 * Removes ANSI escape sequences from streamed terminal output.
 *
 * @private
 * @param {string} text - Raw output chunk.
 * @returns {string} Plain text safe to render in the transcript.
 */
function stripAnsi(text: string): string {
  return text.replace(/\u001B(?:[@-Z\\-_]|\[[0-?]*[ -/]*[@-~])/g, '')
}

/**
 * Scrolls the transcript to the bottom after new output arrives.
 *
 * @returns {Promise<void>} Resolves after the DOM update.
 */
async function scrollToBottom(): Promise<void> {
  await nextTick()
  const el = outputEl.value
  if (el) el.scrollTop = el.scrollHeight
}

/**
 * Moves keyboard focus to the prompt input unless text is being selected.
 *
 * @returns {void}
 */
function focusInput(): void {
  if (!props.open || isRunning.value || !props.running) return
  if (window.getSelection()?.toString()) return
  const el = inputEl.value
  if (el) {
    el.focus()
    const len = el.value.length
    el.setSelectionRange(len, len)
  }
}

/**
 * Puts the caret at the end of the prompt input.
 *
 * @private
 * @returns {void}
 */
function moveCursorToEnd(): void {
  void nextTick(() => {
    const el = inputEl.value
    if (!el) return
    const len = el.value.length
    el.setSelectionRange(len, len)
  })
}

/**
 * Records a command in history, skipping immediate duplicates.
 *
 * @private
 * @param {string} command - Executed command line.
 * @returns {void}
 */
function recordHistory(command: string): void {
  if (history.value[history.value.length - 1] !== command) {
    history.value = [...history.value, command].slice(-100)
    persistHistory()
  }
  historyIndex.value = -1
}

/**
 * Replaces the prompt input with the previous command history entry.
 *
 * @returns {void}
 */
function historyPrev(): void {
  if (history.value.length === 0) return
  if (historyIndex.value === -1) {
    historyDraft.value = input.value
    historyIndex.value = history.value.length - 1
  } else if (historyIndex.value > 0) {
    historyIndex.value -= 1
  }
  input.value = history.value[historyIndex.value] ?? ''
  moveCursorToEnd()
}

/**
 * Moves forward through command history, restoring the unsent draft at the end.
 *
 * @returns {void}
 */
function historyNext(): void {
  if (historyIndex.value === -1) return
  if (historyIndex.value < history.value.length - 1) {
    historyIndex.value += 1
    input.value = history.value[historyIndex.value] ?? ''
  } else {
    historyIndex.value = -1
    input.value = historyDraft.value
  }
  moveCursorToEnd()
}

/**
 * Clears the transcript when no command is currently running.
 *
 * @returns {void}
 */
function clearConsole(): void {
  if (isRunning.value) return
  entries.value = []
}

/**
 * Maps a stream label to a text color class for output chunks.
 *
 * @private
 * @param {string} stream - Stream label.
 * @returns {string} Tailwind text color class, or empty for stdout.
 */
function chunkClass(stream: string): string {
  if (stream === 'stderr' || stream === 'error') return 'text-rose-300'
  if (stream === 'system') return 'text-slate-400'
  return ''
}

/**
 * Handles prompt keyboard shortcuts: Enter, history navigation and Ctrl+L.
 *
 * @param {KeyboardEvent} event - Keydown event from the prompt input.
 * @returns {void}
 */
function onKeydown(event: KeyboardEvent): void {
  if (event.isComposing) return
  if (event.key === 'Enter') {
    event.preventDefault()
    void execute(input.value)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    historyPrev()
  } else if (event.key === 'ArrowDown') {
    event.preventDefault()
    historyNext()
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'l') {
    event.preventDefault()
    clearConsole()
  }
}

/**
 * Executes one command line inside the container and streams its output.
 *
 * Built-ins (`help`, `clear`/`cls`, `exit`/`logout`) are handled locally; all
 * other commands call the backend `exec_container` and append one transcript
 * entry that fills with stdout/stderr chunks until it finishes or fails.
 *
 * @param {string} raw - Command line typed or picked from quick commands.
 * @returns {Promise<void>} Resolves when the command completes or is cancelled.
 */
async function execute(raw: string): Promise<void> {
  const command = raw.trim()
  if (!command || isRunning.value) return

  if (command === 'clear' || command === 'cls') {
    input.value = ''
    historyIndex.value = -1
    clearConsole()
    return
  }
  if (command === 'exit' || command === 'exit 0' || command === 'logout') {
    input.value = ''
    handleClose()
    return
  }
  if (command === 'help') {
    const helpEntry = reactive<ExecEntry>({
      id: ++entrySeq,
      command,
      shell: shell.value,
      chunks: [{ stream: 'system', data: helpText.value }],
      exitCode: 0,
      running: false,
      cancelled: false,
      failed: false,
    })
    entries.value.push(helpEntry)
    input.value = ''
    historyDraft.value = ''
    recordHistory(command)
    void scrollToBottom()
    return
  }
  if (!props.running) return

  const entry = reactive<ExecEntry>({
    id: ++entrySeq,
    command,
    shell: shell.value,
    chunks: [],
    exitCode: null,
    running: true,
    cancelled: false,
    failed: false,
  })
  entries.value.push(entry)
  input.value = ''
  historyDraft.value = ''
  recordHistory(command)
  isRunning.value = true
  cancelling.value = false
  const opId = newOpId()
  activeOpId.value = opId
  void scrollToBottom()

  try {
    const result = await api.execContainer(
      props.hostId,
      props.containerId,
      command,
      entry.shell,
      opId,
      (chunk: LogChunk) => {
        if (chunk.stream === 'done') return
        const data = stripAnsi(chunk.data)
        if (!data) return
        entry.chunks.push({ stream: chunk.stream, data })
        void scrollToBottom()
      },
    )
    entry.exitCode = result.exitCode
    entry.cancelled = result.cancelled
    if (result.cancelled && entry.chunks.length === 0) {
      entry.chunks.push({ stream: 'system', data: `${t('hosts.exec.commandCancelled')}\n` })
    }
  } catch (e: unknown) {
    const message = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    entry.failed = true
    entry.exitCode = -1
    entry.chunks.push({ stream: 'stderr', data: `${message}\n` })
    ui.toast(message, 'error')
  } finally {
    entry.running = false
    if (activeOpId.value === opId) {
      activeOpId.value = ''
      isRunning.value = false
      cancelling.value = false
    }
    void scrollToBottom()
    void nextTick(() => focusInput())
  }
}

/**
 * Submits the current prompt input.
 *
 * @returns {void}
 */
function submit(): void {
  void execute(input.value)
}

/**
 * Requests cancellation of the command currently streaming.
 *
 * @returns {Promise<void>} Resolves when the cancellation signal was sent.
 */
async function cancelActive(): Promise<void> {
  if (!isRunning.value || !activeOpId.value) return
  cancelling.value = true
  try {
    await api.cancelOperation(activeOpId.value)
  } catch (e: unknown) {
    cancelling.value = false
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
}

/**
 * Closes the console, cancelling any command still running first.
 *
 * @returns {void}
 */
function handleClose(): void {
  if (isRunning.value && activeOpId.value) {
    void api.cancelOperation(activeOpId.value).catch(() => undefined)
  }
  emit('close')
}

watch(
  () => [props.open, props.hostId, props.containerId] as const,
  ([open]) => {
    if (!open) return
    entries.value = []
    input.value = ''
    historyIndex.value = -1
    historyDraft.value = ''
    isRunning.value = false
    cancelling.value = false
    activeOpId.value = ''
    void nextTick(() => {
      void scrollToBottom()
      focusInput()
    })
  },
  { immediate: true },
)
</script>

<template>
  <BaseModal
    :open="open"
    :title="t('hosts.exec.title', { name: displayName })"
    :subtitle="subtitle"
    :icon="mdiConsoleLine"
    width="max-w-4xl"
    @close="handleClose"
  >
    <div class="space-y-3">
      <div
        v-if="!running"
        class="flex items-center gap-2 rounded-xl border border-amber-400/25 bg-amber-400/10 px-3.5 py-2.5 text-[12px] text-amber-200"
      >
        <MdiIcon :path="mdiAlertCircleOutline" :size="16" class="flex-none" />
        {{ t('hosts.exec.notRunning') }}
      </div>

      <!-- Terminal -->
      <div class="exec-shell" dir="ltr" @click="focusInput">
        <div ref="outputEl" class="exec-scroll mono scroll-area">
          <div class="exec-banner">
            <p class="m-0 font-bold text-slate-100">{{ t('hosts.exec.bannerTitle') }}</p>
            <p class="m-0 mt-0.5 text-slate-400">
              {{ t('hosts.exec.bannerInside') }}
              <span class="font-semibold text-slate-200">{{ displayName }}</span>
              {{ t('hosts.exec.bannerVia') }}
              <span class="accent-text">docker exec &lt;container&gt; {{ shell }} -c</span>.
              {{ t('hosts.exec.bannerType') }}
              <button class="exec-link" type="button" @click="execute('help')">help</button>
              {{ t('hosts.exec.bannerShortcuts') }}
            </p>
          </div>

          <div v-for="entry in entries" :key="entry.id" class="exec-entry">
            <div class="exec-cmd-line">
              <span class="exec-prompt">{{ displayName }} $</span>
              <span class="exec-cmd-text">{{ entry.command }}</span>
            </div>
            <pre v-if="entry.chunks.length > 0" class="exec-output mono"><span
                v-for="(chunk, index) in entry.chunks"
                :key="index"
                :class="chunkClass(chunk.stream)"
              >{{ chunk.data }}</span></pre>
            <div v-if="entry.running" class="exec-status">
              <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-sky-400" />
              {{ t('hosts.exec.running') }}
            </div>
            <div v-else-if="entry.cancelled" class="exec-note text-amber-300">
              {{ t('common.status.cancelled') }}
            </div>
            <div v-else-if="entry.failed" class="exec-note text-rose-300">
              {{ t('hosts.exec.failedToStart') }}
            </div>
            <div v-else-if="entry.exitCode !== null && entry.exitCode !== 0" class="exec-note text-rose-300">
              {{ t('hosts.exec.exitCode', { code: entry.exitCode }) }}
            </div>
          </div>
        </div>

        <!-- Prompt input row -->
        <div class="exec-input-row">
          <span class="exec-prompt mono flex-none text-[12.5px]">{{ prompt }}</span>
          <input
            ref="inputEl"
            v-model="input"
            class="exec-input mono"
            type="text"
            spellcheck="false"
            autocomplete="off"
            autocapitalize="off"
            :disabled="isRunning || !running"
            :placeholder="
              isRunning
                ? t('hosts.exec.placeholders.running')
                : running
                  ? t('hosts.exec.placeholders.idle')
                  : t('hosts.exec.placeholders.stopped')
            "
            @keydown="onKeydown"
          />
          <button
            v-if="isRunning"
            class="btn btn-danger btn-sm flex-none"
            type="button"
            :disabled="cancelling"
            @click.stop="cancelActive"
          >
            <MdiIcon :path="mdiStopCircleOutline" :size="15" />
            {{ cancelling ? t('hosts.exec.stopping') : t('hosts.exec.stop') }}
          </button>
          <button
            v-else
            class="btn btn-primary btn-sm flex-none"
            type="button"
            :disabled="!input.trim() || !running"
            @click.stop="submit"
          >
            <MdiIcon :path="mdiPlay" :size="14" />
            {{ t('hosts.exec.run') }}
          </button>
        </div>
      </div>

      <!-- Quick commands and shell selector -->
      <div class="flex flex-wrap items-center gap-1.5">
        <span class="me-0.5 text-[10px] font-bold uppercase tracking-wider text-slate-500">{{ t('hosts.exec.quick') }}</span>
        <button
          v-for="quick in QUICK_COMMANDS"
          :key="quick"
          class="chip chip-tag mono"
          type="button"
          :disabled="isRunning || !running"
          :title="t('hosts.exec.runQuick', { command: quick })"
          @click="execute(quick)"
        >
          {{ quick }}
        </button>
        <label class="ms-auto flex items-center gap-2 text-[11px] text-slate-400">
          {{ t('hosts.exec.shell') }}
          <select v-model="shell" class="exec-select mono" :disabled="isRunning">
            <option v-for="option in SHELLS" :key="option" :value="option">{{ option }}</option>
          </select>
        </label>
      </div>
    </div>

    <template #footer>
      <span class="ms-auto hidden text-[11px] text-slate-500 sm:inline">
        {{ t('hosts.exec.footerHint') }}
      </span>
      <button class="btn btn-sm" type="button" @click="handleClose">{{ t('common.actions.close') }}</button>
    </template>
  </BaseModal>
</template>

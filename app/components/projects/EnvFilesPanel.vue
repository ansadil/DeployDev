<script setup lang="ts">
/**
 * @file Project environment file manager.
 *
 * Lists a project's env files, allows selecting one for editing, creating new
 * files, marking a default, deleting and saving content with CodeMirror.
 * Every successful mutation reloads the project and emits it to the parent.
 *
 * @module components/projects/EnvFilesPanel
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T07:42:00Z
 *
 * @changelog
 *   - 2026-12-31T07:42:00Z | by AI Agent | Guarded env draft switches, deletion, new-file creation and modal close with save-or-stay prompts and returned save success
 *   - 2026-12-31T07:24:21Z | by AI Agent | Added Get from compose action that appends compose-referenced variables missing from the current env file draft
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created env files manager with editor, create/delete and default handling
 */
import { computed, ref, watch } from 'vue'
import {
  mdiCheck,
  mdiContentSave,
  mdiDeleteOutline,
  mdiFileDocumentEditOutline,
  mdiFileImportOutline,
  mdiPlus,
  mdiTagOutline,
} from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import CodeEditor from '@/components/ui/CodeEditor.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import { extractComposeEnvVariables } from '@/lib/compose'
import type { Project } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ (e: 'updated', project: Project): void }>()

const ui = useUiStore()
const guards = useUnsavedGuardStore()

/** Id of the env file currently open in the editor, or null for a new draft. */
const selectedId = ref<string | null>(null)
/** Draft file name. */
const name = ref('')
/** Draft file contents. */
const content = ref('')
/** Draft default flag. */
const isDefault = ref(false)
/** Whether a save request is in flight. */
const saving = ref(false)
/** Whether the new-file modal is open. */
const createOpen = ref(false)
/** Name for the new env file. */
const newName = ref('')
/** Whether the new file should be the default. */
const newDefault = ref(false)

/** Env file currently open in the editor, if any. */
const selected = computed(() => props.project.envFiles.find((f) => f.id === selectedId.value) ?? null)

/** True when the draft differs from the saved file or is a new draft. */
const dirty = computed(() => {
  if (!selected.value) return name.value.trim().length > 0 || content.value.length > 0
  return (
    name.value !== selected.value.name ||
    content.value !== selected.value.content ||
    isDefault.value !== selected.value.isDefault
  )
})

/** Default-flag baseline captured when the new-file modal opens. */
const createDefaultBaseline = ref(false)

/** True when the new-file modal carries unsaved input. */
const createDirty = computed(
  () =>
    createOpen.value &&
    (newName.value.trim().length > 0 || newDefault.value !== createDefaultBaseline.value),
)

/** Count of KEY=VALUE lines in the draft. */
const variableCount = computed(
  () => content.value.split(/\r?\n/).filter((l) => l.trim() && !l.trim().startsWith('#')).length,
)

/**
 * Loads an env file into the editor draft without prompting.
 *
 * Used for programmatic reloads after saving, creating or deleting files.
 *
 * @private
 * @param {string} id - Env file id to edit.
 * @returns {void}
 */
function loadFile(id: string): void {
  const file = props.project.envFiles.find((f) => f.id === id)
  if (!file) return
  selectedId.value = file.id
  name.value = file.name
  content.value = file.content
  isDefault.value = file.isDefault
}

/**
 * Switches the editor to another env file, prompting first when the current draft is dirty.
 *
 * Clicking the already selected file is a no-op so unsaved text is never reset by accident.
 *
 * @param {string} id - Env file id to select.
 * @returns {Promise<void>} Resolves after the switch or cancelled prompt.
 */
async function selectFile(id: string): Promise<void> {
  if (id === selectedId.value) return
  if (dirty.value) {
    const ok = await guards.confirmLeave([envGuardId])
    if (!ok) return
  }
  loadFile(id)
}

/**
 * Collects variable names already assigned in an env file draft.
 *
 * @param {string} text - Env file contents.
 * @returns {Set<string>} Assigned variable names, ignoring comments and blanks.
 */
function assignedEnvKeys(text: string): Set<string> {
  const keys = new Set<string>()
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim()
    if (!line || line.startsWith('#')) continue
    const match = /^(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=/.exec(line)
    if (match) keys.add(match[1])
  }
  return keys
}

/**
 * Appends variables referenced by the compose YAML that are missing from the draft.
 *
 * Uses defaults from `${VAR:-default}` expressions when available and appends
 * empty `KEY=` lines otherwise. Existing keys, comments and formatting in the
 * draft are preserved; the draft is marked dirty so the user can review and save.
 *
 * @returns {void}
 */
function importFromCompose(): void {
  const vars = extractComposeEnvVariables(props.project.composeYaml)
  if (vars.length === 0) {
    ui.toast('No environment variables were found in the compose YAML', 'info')
    return
  }
  const existing = assignedEnvKeys(content.value)
  const missing = vars.filter((item) => !existing.has(item.name))
  if (missing.length === 0) {
    ui.toast(
      `All ${vars.length} compose variable${vars.length === 1 ? '' : 's'} are already in this env file`,
      'info',
    )
    return
  }
  const lines = missing.map((item) => (item.defaultValue ? `${item.name}=${item.defaultValue}` : `${item.name}=`))
  let next = content.value
  if (next.length > 0 && !next.endsWith('\n')) next += '\n'
  content.value = `${next}${lines.join('\n')}\n`
  const preview = missing.slice(0, 4).map((item) => item.name).join(', ')
  const more = missing.length > 4 ? `, +${missing.length - 4} more` : ''
  ui.toast(
    `Added ${missing.length} variable${missing.length === 1 ? '' : 's'} from compose: ${preview}${more}. Save the file to apply.`,
    'success',
  )
}

/**
 * Reloads the project from the backend and emits the fresh record.
 *
 * @returns {Promise<Project>} Fresh project.
 */
async function reload(): Promise<Project> {
  const fresh = await api.getProject(props.project.id)
  emit('updated', fresh)
  return fresh
}

/**
 * Saves the current draft (creating a file if none is selected).
 *
 * @returns {Promise<boolean>} True when saved, false when validation or the backend rejected it.
 */
async function save(): Promise<boolean> {
  if (saving.value) return false
  if (!name.value.trim()) {
    ui.toast('Env file name is required', 'error')
    return false
  }
  saving.value = true
  try {
    const saved = await api.saveEnvFile(props.project.id, {
      id: selectedId.value ?? undefined,
      name: name.value.trim(),
      content: content.value,
      isDefault: isDefault.value,
    })
    ui.toast(`Env file “${saved.name}” saved`, 'success')
    selectedId.value = saved.id
    const fresh = await reload()
    loadFile(saved.id)
    if (!fresh.envFiles.some((f) => f.id === saved.id)) selectedId.value = null
    return true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    return false
  } finally {
    saving.value = false
  }
}

/**
 * Opens the new-file modal with cleared fields.
 *
 * @returns {void}
 */
function openCreate(): void {
  newName.value = ''
  newDefault.value = props.project.envFiles.length === 0
  createDefaultBaseline.value = newDefault.value
  createOpen.value = true
}

/**
 * Creates a new env file from the modal fields and opens it in the editor.
 *
 * When the editor draft is dirty it is saved first so switching to the newly
 * created file never discards unsaved text.
 *
 * @returns {Promise<boolean>} True when created, false when validation or the backend rejected it.
 */
async function createFile(): Promise<boolean> {
  const trimmed = newName.value.trim()
  if (!trimmed) {
    ui.toast('Env file name is required', 'error')
    return false
  }
  if (dirty.value) {
    const savedDraft = await save()
    if (!savedDraft) return false
  }
  try {
    const saved = await api.saveEnvFile(props.project.id, {
      name: trimmed,
      content: `# ${trimmed} for ${props.project.name}\n`,
      isDefault: newDefault.value,
    })
    ui.toast(`Env file “${saved.name}” created`, 'success')
    createOpen.value = false
    await reload()
    loadFile(saved.id)
    return true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    return false
  }
}

/**
 * Closes the new-file modal, prompting first when it holds unsaved input.
 *
 * @returns {Promise<void>} Resolves after the modal closes or the prompt is cancelled.
 */
async function requestCreateClose(): Promise<void> {
  if (!createDirty.value) {
    createOpen.value = false
    return
  }
  const ok = await guards.confirmLeave([createGuardId])
  if (ok) createOpen.value = false
}

/**
 * Confirms and deletes an env file.
 *
 * @param {id: string, name: string} file - Env file summary.
 * @returns {Promise<void>} Resolves when deleted.
 */
async function remove(file: { id: string; name: string }): Promise<void> {
  const ok = await ui.confirm({
    title: `Delete env file “${file.name}”?`,
    message: 'The file is removed from the project and no longer written to the host on deploy.',
    confirmLabel: 'Delete env file',
  })
  if (!ok) return
  if (dirty.value) {
    const proceed = await guards.confirmLeave([envGuardId])
    if (!proceed) return
  }
  try {
    await api.deleteEnvFile(file.id)
    ui.toast(`Env file “${file.name}” deleted`, 'success')
    if (selectedId.value === file.id) selectedId.value = null
    const fresh = await reload()
    const next = fresh.envFiles.find((f) => f.isDefault) ?? fresh.envFiles[0]
    if (next) loadFile(next.id)
    else {
      selectedId.value = null
      name.value = ''
      content.value = ''
      isDefault.value = false
    }
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
}

/** Guard for the env editor draft; Save & go persists the selected or new env file. */
const envGuardId = useUnsavedGuard({
  id: `project-env-${props.project.id}`,
  label: `Env files · ${props.project.name}`,
  isDirty: () => dirty.value,
  save: () => save(),
})

/** Guard for the new-file modal; Save & go creates the env file and opens it. */
const createGuardId = useUnsavedGuard({
  label: 'New env file form',
  isDirty: () => createDirty.value,
  save: () => createFile(),
})

watch(
  () => props.project.id,
  () => {
    selectedId.value = null
    const first = props.project.envFiles.find((f) => f.isDefault) ?? props.project.envFiles[0]
    if (first) loadFile(first.id)
  },
  { immediate: true },
)

watch(
  () => props.project.envFiles.length,
  () => {
    if (selectedId.value && !props.project.envFiles.some((f) => f.id === selectedId.value)) {
      const first = props.project.envFiles.find((f) => f.isDefault) ?? props.project.envFiles[0]
      selectedId.value = null
      if (first) loadFile(first.id)
    }
  },
)
</script>

<template>
  <div class="grid grid-cols-1 gap-3 xl:grid-cols-[280px_1fr]">
    <!-- File list -->
    <aside class="glass-soft flex flex-col gap-2.5 p-3.5">
      <div class="flex items-center justify-between gap-2">
        <h2 class="text-sm font-bold text-white">Env files</h2>
        <button class="btn btn-primary btn-sm" type="button" @click="openCreate">
          <MdiIcon :path="mdiPlus" :size="15" />
          New
        </button>
      </div>
      <p class="text-[11.5px] leading-relaxed text-slate-400">
        Files written next to the compose file on the host and passed with <span class="mono">--env-file</span>.
      </p>
      <div class="space-y-1.5">
        <div
          v-for="file in project.envFiles"
          :key="file.id"
          class="flex w-full cursor-pointer items-center gap-2 rounded-xl border px-3 py-2.5 text-left transition"
          :class="
            selectedId === file.id
              ? 'border-[color:color-mix(in_srgb,var(--accent)_45%,transparent)] bg-[var(--accent-soft)]'
              : 'border-white/[0.06] bg-white/[0.025] hover:border-white/15 hover:bg-white/[0.05]'
          "
          role="button"
          tabindex="0"
          @click="selectFile(file.id)"
          @keydown.enter="selectFile(file.id)"
        >
          <MdiIcon
            :path="mdiFileDocumentEditOutline"
            :size="17"
            :class="selectedId === file.id ? 'accent-text' : 'text-slate-400'"
          />
          <span class="mono min-w-0 flex-1 truncate text-[12.5px] font-semibold text-white">{{ file.name }}</span>
          <span v-if="file.isDefault" class="pill pill-accent pill-sm">
            <MdiIcon :path="mdiTagOutline" :size="10" />
            default
          </span>
          <button
            class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
            type="button"
            title="Delete env file"
            @click.stop="remove(file)"
          >
            <MdiIcon :path="mdiDeleteOutline" :size="14" />
          </button>
        </div>
        <p v-if="project.envFiles.length === 0" class="glass-inset px-3 py-4 text-center text-xs text-slate-400">
          No env files yet. Create one to inject variables at deploy time.
        </p>
      </div>
    </aside>

    <!-- Editor -->
    <section class="glass-soft flex min-w-0 flex-col gap-3 p-3.5">
      <div class="flex flex-wrap items-center gap-2">
        <input v-model="name" class="input mono w-[220px]" placeholder=".env.production" />
        <label class="chip" :class="{ 'chip-active': isDefault }">
          <input v-model="isDefault" type="checkbox" class="checkbox" />
          <MdiIcon :path="mdiCheck" :size="14" />
          Default file
        </label>
        <span class="text-[11.5px] text-slate-400">{{ variableCount }} variable{{ variableCount === 1 ? '' : 's' }}</span>
        <span class="ml-auto flex flex-wrap items-center gap-2">
          <span v-if="dirty" class="accent-text text-[11.5px] font-semibold">Unsaved changes</span>
          <button
            class="btn btn-sm"
            type="button"
            title="Append ${VAR} references and pass-through environment keys from the compose YAML that are not already in this file"
            @click="importFromCompose"
          >
            <MdiIcon :path="mdiFileImportOutline" :size="15" />
            Get from compose
          </button>
          <button class="btn btn-primary btn-sm" type="button" :disabled="saving || !dirty" @click="save">
            <MdiIcon :path="mdiContentSave" :size="15" />
            {{ saving ? 'Saving…' : selectedId ? 'Save file' : 'Create file' }}
          </button>
        </span>
      </div>
      <p v-if="selected && selected.name !== name" class="text-[11.5px] text-amber-300">
        Renaming writes a new file name on the next deploy; the old name is no longer sent.
      </p>
      <CodeEditor v-model="content" language="env" height="min(52vh, 560px)" />
      <p class="text-[11px] text-slate-500">
        Tip: reference these values in compose as <span class="mono accent-text">${VARIABLE}</span>.
      </p>
    </section>

    <BaseModal
      :open="createOpen"
      title="New env file"
      subtitle="Common names: .env, .env.production, .env.staging"
      :icon="mdiFileDocumentEditOutline"
      width="max-w-md"
      @close="requestCreateClose"
    >
      <div class="space-y-3">
        <div>
          <label class="label">File name</label>
          <input v-model="newName" class="input mono" placeholder=".env.production" autofocus @keydown.enter="createFile" />
        </div>
        <label class="flex items-center gap-2 text-sm text-slate-300">
          <input v-model="newDefault" type="checkbox" class="checkbox" />
          Mark as the project default env file
        </label>
      </div>
      <template #footer>
        <button class="btn" type="button" @click="requestCreateClose">Cancel</button>
        <button class="btn btn-primary" type="button" @click="createFile">Create file</button>
      </template>
    </BaseModal>
  </div>
</template>

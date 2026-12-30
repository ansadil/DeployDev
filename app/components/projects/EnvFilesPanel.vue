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
 * @lastModified 2026-12-30T10:20:00Z
 *
 * @changelog
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created env files manager with editor, create/delete and default handling
 */
import { computed, ref, watch } from 'vue'
import { mdiCheck, mdiContentSave, mdiDeleteOutline, mdiFileDocumentEditOutline, mdiPlus, mdiTagOutline } from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import CodeEditor from '@/components/ui/CodeEditor.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import type { Project } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ (e: 'updated', project: Project): void }>()

const ui = useUiStore()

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

/** Count of KEY=VALUE lines in the draft. */
const variableCount = computed(
  () => content.value.split(/\r?\n/).filter((l) => l.trim() && !l.trim().startsWith('#')).length,
)

/**
 * Loads an env file into the editor draft.
 *
 * @param {string} id - Env file id to edit.
 * @returns {void}
 */
function edit(id: string): void {
  const file = props.project.envFiles.find((f) => f.id === id)
  if (!file) return
  selectedId.value = file.id
  name.value = file.name
  content.value = file.content
  isDefault.value = file.isDefault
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
 * @returns {Promise<void>} Resolves when saved.
 */
async function save(): Promise<void> {
  if (saving.value || !name.value.trim()) {
    if (!name.value.trim()) ui.toast('Env file name is required', 'error')
    return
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
    edit(saved.id)
    if (!fresh.envFiles.some((f) => f.id === saved.id)) selectedId.value = null
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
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
  createOpen.value = true
}

/**
 * Creates a new env file from the modal fields and opens it in the editor.
 *
 * @returns {Promise<void>} Resolves when created.
 */
async function createFile(): Promise<void> {
  const trimmed = newName.value.trim()
  if (!trimmed) {
    ui.toast('Env file name is required', 'error')
    return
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
    edit(saved.id)
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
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
  try {
    await api.deleteEnvFile(file.id)
    ui.toast(`Env file “${file.name}” deleted`, 'success')
    if (selectedId.value === file.id) selectedId.value = null
    const fresh = await reload()
    const next = fresh.envFiles.find((f) => f.isDefault) ?? fresh.envFiles[0]
    if (next) edit(next.id)
    else {
      name.value = ''
      content.value = ''
      isDefault.value = false
    }
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
}

watch(
  () => props.project.id,
  () => {
    selectedId.value = null
    const first = props.project.envFiles.find((f) => f.isDefault) ?? props.project.envFiles[0]
    if (first) edit(first.id)
  },
  { immediate: true },
)

watch(
  () => props.project.envFiles.length,
  () => {
    if (selectedId.value && !props.project.envFiles.some((f) => f.id === selectedId.value)) {
      const first = props.project.envFiles.find((f) => f.isDefault) ?? props.project.envFiles[0]
      selectedId.value = null
      if (first) edit(first.id)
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
          @click="edit(file.id)"
          @keydown.enter="edit(file.id)"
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
        <span class="ml-auto flex items-center gap-2">
          <span v-if="dirty" class="accent-text text-[11.5px] font-semibold">Unsaved changes</span>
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
      @close="createOpen = false"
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
        <button class="btn" type="button" @click="createOpen = false">Cancel</button>
        <button class="btn btn-primary" type="button" @click="createFile">Create file</button>
      </template>
    </BaseModal>
  </div>
</template>

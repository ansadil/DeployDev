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
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Made env file unsaved-guard labels follow the active language
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized EnvFilesPanel strings to Arabic and added RTL-safe layout classes
 *   - 2027-01-01T11:25:00Z | by AI Agent | Required typing the env file name before deleting an env file
 *   - 2027-01-01T10:35:10Z | by AI Agent | Routed the New env file action through the Save & go prompt and loaded files from the freshly reloaded project list so saves and creations open the right draft
 *   - 2026-12-31T07:42:00Z | by AI Agent | Guarded env draft switches, deletion, new-file creation and modal close with save-or-stay prompts and returned save success
 *   - 2026-12-31T07:24:21Z | by AI Agent | Added Get from compose action that appends compose-referenced variables missing from the current env file draft
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created env files manager with editor, create/delete and default handling
 */
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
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

const { t } = useI18n()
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
 * @param {Project['envFiles']} [files] - File list to read from; defaults to current props.
 * @returns {void}
 */
function loadFile(id: string, files: Project['envFiles'] = props.project.envFiles): void {
  const file = files.find((f) => f.id === id)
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
    ui.toast(t('projects.env.noVarsToast'), 'info')
    return
  }
  const existing = assignedEnvKeys(content.value)
  const missing = vars.filter((item) => !existing.has(item.name))
  if (missing.length === 0) {
    ui.toast(
      vars.length === 1
        ? t('projects.env.allPresentOne', { count: vars.length })
        : t('projects.env.allPresentMany', { count: vars.length }),
      'info',
    )
    return
  }
  const lines = missing.map((item) => (item.defaultValue ? `${item.name}=${item.defaultValue}` : `${item.name}=`))
  let next = content.value
  if (next.length > 0 && !next.endsWith('\n')) next += '\n'
  content.value = `${next}${lines.join('\n')}\n`
  const preview = missing.slice(0, 4).map((item) => item.name).join(', ')
  const more = missing.length > 4 ? t('projects.env.more', { count: missing.length - 4 }) : ''
  ui.toast(
    missing.length === 1
      ? t('projects.env.addedToastOne', { preview, more })
      : t('projects.env.addedToastMany', { count: missing.length, preview, more }),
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
    ui.toast(t('projects.env.nameRequired'), 'error')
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
    ui.toast(t('projects.env.savedToast', { name: saved.name }), 'success')
    selectedId.value = saved.id
    const fresh = await reload()
    loadFile(saved.id, fresh.envFiles)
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
 * Opens the new-file modal with cleared fields, saving any dirty draft first.
 *
 * @async
 * @returns {Promise<void>} Resolves when the modal opens or the prompt is cancelled.
 */
async function openCreate(): Promise<void> {
  if (dirty.value) {
    const ok = await guards.confirmLeave([envGuardId])
    if (!ok) return
  }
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
    ui.toast(t('projects.env.nameRequired'), 'error')
    return false
  }
  if (dirty.value) {
    const savedDraft = await save()
    if (!savedDraft) return false
  }
  try {
    const saved = await api.saveEnvFile(props.project.id, {
      name: trimmed,
      content: `${t('projects.env.newFileComment', { name: trimmed, project: props.project.name })}\n`,
      isDefault: newDefault.value,
    })
    ui.toast(t('projects.env.createdToast', { name: saved.name }), 'success')
    createOpen.value = false
    const fresh = await reload()
    loadFile(saved.id, fresh.envFiles)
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
    title: t('projects.env.deleteConfirmTitle', { name: file.name }),
    message: t('projects.env.deleteConfirmMessage'),
    confirmLabel: t('projects.env.deleteLabel'),
    requireText: file.name,
  })
  if (!ok) return
  if (dirty.value) {
    const proceed = await guards.confirmLeave([envGuardId])
    if (!proceed) return
  }
  try {
    await api.deleteEnvFile(file.id)
    ui.toast(t('projects.env.deletedToast', { name: file.name }), 'success')
    if (selectedId.value === file.id) selectedId.value = null
    const fresh = await reload()
    const next = fresh.envFiles.find((f) => f.isDefault) ?? fresh.envFiles[0]
    if (next) loadFile(next.id, fresh.envFiles)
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
  label: () => t('projects.env.guardLabel', { name: props.project.name }),
  isDirty: () => dirty.value,
  save: () => save(),
})

/** Guard for the new-file modal; Save & go creates the env file and opens it. */
const createGuardId = useUnsavedGuard({
  label: () => t('projects.env.createGuardLabel'),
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
        <h2 class="text-sm font-bold text-white">{{ t('projects.env.title') }}</h2>
        <button class="btn btn-primary btn-sm" type="button" @click="openCreate">
          <MdiIcon :path="mdiPlus" :size="15" />
          {{ t('projects.env.newFile') }}
        </button>
      </div>
      <p class="text-[11.5px] leading-relaxed text-slate-400">
        {{ t('projects.env.listPrefix') }} <span class="mono" dir="ltr">--env-file</span>.
      </p>
      <div class="space-y-1.5">
        <div
          v-for="file in project.envFiles"
          :key="file.id"
          class="flex w-full cursor-pointer items-center gap-2 rounded-xl border px-3 py-2.5 text-start transition"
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
            {{ t('projects.env.defaultBadge') }}
          </span>
          <button
            class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
            type="button"
            :title="t('projects.env.deleteLabel')"
            @click.stop="remove(file)"
          >
            <MdiIcon :path="mdiDeleteOutline" :size="14" />
          </button>
        </div>
        <p v-if="project.envFiles.length === 0" class="glass-inset px-3 py-4 text-center text-xs text-slate-400">
          {{ t('projects.env.empty') }}
        </p>
      </div>
    </aside>

    <!-- Editor -->
    <section class="glass-soft flex min-w-0 flex-col gap-3 p-3.5">
      <div class="flex flex-wrap items-center gap-2">
        <input v-model="name" class="input mono w-[220px]" dir="ltr" placeholder=".env.production" />
        <label class="chip" :class="{ 'chip-active': isDefault }">
          <input v-model="isDefault" type="checkbox" class="checkbox" />
          <MdiIcon :path="mdiCheck" :size="14" />
          {{ t('projects.env.defaultFile') }}
        </label>
        <span class="text-[11.5px] text-slate-400">{{
          variableCount === 1
            ? t('projects.env.variableOne', { n: variableCount })
            : t('projects.env.variableMany', { n: variableCount })
        }}</span>
        <span class="ms-auto flex flex-wrap items-center gap-2">
          <span v-if="dirty" class="accent-text text-[11.5px] font-semibold">{{ t('projects.env.unsaved') }}</span>
          <button
            class="btn btn-sm"
            type="button"
            :title="t('projects.env.getFromComposeTitle')"
            @click="importFromCompose"
          >
            <MdiIcon :path="mdiFileImportOutline" :size="15" />
            {{ t('projects.env.getFromCompose') }}
          </button>
          <button class="btn btn-primary btn-sm" type="button" :disabled="saving || !dirty" @click="save">
            <MdiIcon :path="mdiContentSave" :size="15" />
            {{ saving ? t('common.unsaved.saving') : selectedId ? t('projects.env.saveFile') : t('projects.env.createFile') }}
          </button>
        </span>
      </div>
      <p v-if="selected && selected.name !== name" class="text-[11.5px] text-amber-300">
        {{ t('projects.env.renameWarning') }}
      </p>
      <CodeEditor v-model="content" language="env" height="min(52vh, 560px)" dir="ltr" />
      <p class="text-[11px] text-slate-500">
        {{ t('projects.env.tipPrefix') }} <span class="mono accent-text" dir="ltr">${VARIABLE}</span>.
      </p>
    </section>

    <BaseModal
      :open="createOpen"
      :title="t('projects.env.newFileTitle')"
      :subtitle="t('projects.env.newFileSubtitle')"
      :icon="mdiFileDocumentEditOutline"
      width="max-w-md"
      @close="requestCreateClose"
    >
      <div class="space-y-3">
        <div>
          <label class="label">{{ t('projects.env.fileName') }}</label>
          <input v-model="newName" class="input mono" dir="ltr" placeholder=".env.production" autofocus @keydown.enter="createFile" />
        </div>
        <label class="flex items-center gap-2 text-sm text-slate-300">
          <input v-model="newDefault" type="checkbox" class="checkbox" />
          {{ t('projects.env.markDefault') }}
        </label>
      </div>
      <template #footer>
        <button class="btn" type="button" @click="requestCreateClose">{{ t('common.actions.cancel') }}</button>
        <button class="btn btn-primary" type="button" @click="createFile">{{ t('projects.env.createFile') }}</button>
      </template>
    </BaseModal>
  </div>
</template>

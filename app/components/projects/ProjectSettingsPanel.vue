<script setup lang="ts">
/**
 * @file Project settings panel for editing project metadata and deleting projects.
 *
 * Edits name, description, target host, working directory and compose filename
 * while preserving the saved compose YAML and env selection. Also hosts the
 * destructive delete-project action with confirmation.
 *
 * @module components/projects/ProjectSettingsPanel
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T07:42:00Z
 *
 * @changelog
 *   - 2026-12-31T07:42:00Z | by AI Agent | Registered project settings draft with the unsaved-changes guard, returned save success and suppressed the guard after deletion
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created project settings panel with metadata form and delete action
 */
import { computed, reactive, ref, watch } from 'vue'
import { mdiContentSave, mdiDeleteOutline, mdiTune } from '@mdi/js'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import type { Project } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ (e: 'saved', project: Project): void; (e: 'deleted'): void }>()

const app = useAppStore()
const ui = useUiStore()

/** Editable settings form. */
const form = reactive({
  name: '',
  description: '',
  hostId: '',
  workDir: '',
  composeFilename: '',
})
/** Whether a save request is in flight. */
const saving = ref(false)
/** Whether a delete request is in flight. */
const deleting = ref(false)
/** True once the project has been deleted so the draft guard stops prompting. */
const deleted = ref(false)

/**
 * Copies project fields into the editable form.
 *
 * @returns {void}
 */
function reset(): void {
  deleted.value = false
  form.name = props.project.name
  form.description = props.project.description
  form.hostId = props.project.hostId
  form.workDir = props.project.workDir
  form.composeFilename = props.project.composeFilename
}

/** True when the form differs from the saved project. */
const dirty = computed(
  () =>
    form.name !== props.project.name ||
    form.description !== props.project.description ||
    form.hostId !== props.project.hostId ||
    form.workDir !== props.project.workDir ||
    form.composeFilename !== props.project.composeFilename,
)

watch(
  () => [props.project.id, props.project.updatedAt] as const,
  () => reset(),
  { immediate: true },
)

/**
 * Validates and saves project settings, preserving compose YAML and env selection.
 *
 * @returns {Promise<boolean>} True when saved, false when validation or the backend rejected it.
 */
async function save(): Promise<boolean> {
  if (saving.value) return false
  if (!form.name.trim()) {
    ui.toast('Project name is required', 'error')
    return false
  }
  if (!form.hostId) {
    ui.toast('A target host is required', 'error')
    return false
  }
  saving.value = true
  try {
    const saved = await api.updateProject(props.project.id, {
      name: form.name.trim(),
      description: form.description.trim(),
      hostId: form.hostId,
      workDir: form.workDir.trim(),
      composeFilename: form.composeFilename.trim(),
      composeYaml: props.project.composeYaml,
      selectedEnvIds: props.project.selectedEnvIds,
    })
    ui.toast('Project settings saved', 'success')
    emit('saved', saved)
    return true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    return false
  } finally {
    saving.value = false
  }
}

useUnsavedGuard({
  id: `project-settings-${props.project.id}`,
  label: `Project settings · ${props.project.name}`,
  isDirty: () => !deleted.value && dirty.value,
  save: () => save(),
})

/**
 * Confirms and deletes the project with its env files and history.
 *
 * @returns {Promise<void>} Resolves when deleted.
 */
async function remove(): Promise<void> {
  if (deleting.value) return
  const ok = await ui.confirm({
    title: `Delete project “${props.project.name}”?`,
    message:
      'The project, its env files and deployment history are removed from DeployDev. Containers on the host are not stopped — run Compose down first if needed.',
    confirmLabel: 'Delete project',
  })
  if (!ok) return
  deleting.value = true
  try {
    await api.deleteProject(props.project.id)
    deleted.value = true
    ui.toast(`Project “${props.project.name}” deleted`, 'success')
    emit('deleted')
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    deleting.value = false
  }
}
</script>

<template>
  <div class="grid grid-cols-1 gap-3 xl:grid-cols-[1fr_320px]">
    <section class="glass-soft p-4">
      <header class="mb-4 flex items-center gap-2.5">
        <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-sky-400/10 text-sky-300">
          <MdiIcon :path="mdiTune" :size="20" />
        </div>
        <div>
          <h2 class="text-sm font-bold text-white">Project settings</h2>
          <p class="text-[11.5px] text-slate-400">Target host, location and identity of this deployment.</p>
        </div>
      </header>

      <div class="space-y-4">
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label class="label">Project name</label>
            <input v-model="form.name" class="input" />
          </div>
          <div>
            <label class="label">Compose project name</label>
            <input :value="project.slug" class="input mono" disabled />
            <p class="field-hint">The slug is fixed at creation so compose tracks the same project.</p>
          </div>
        </div>
        <div>
          <label class="label">Description</label>
          <input v-model="form.description" class="input" placeholder="What does this project deploy?" />
        </div>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label class="label">Target host</label>
            <select v-model="form.hostId" class="select">
              <option v-for="host in app.hosts" :key="host.id" :value="host.id">
                {{ host.name }} · {{ host.kind === 'local' ? 'local' : 'SSH' }}
              </option>
            </select>
          </div>
          <div>
            <label class="label">Compose file name</label>
            <input v-model="form.composeFilename" class="input mono" />
          </div>
        </div>
        <div>
          <label class="label">Working directory on host</label>
          <input v-model="form.workDir" class="input mono" />
          <p class="field-hint">Compose file and selected env files are written here before every operation.</p>
        </div>

        <div class="flex items-center justify-end gap-2 border-t border-white/[0.07] pt-4">
          <button class="btn" type="button" :disabled="!dirty || saving" @click="reset">Discard</button>
          <button class="btn btn-primary" type="button" :disabled="!dirty || saving" @click="save">
            <MdiIcon :path="mdiContentSave" :size="16" />
            {{ saving ? 'Saving…' : 'Save settings' }}
          </button>
        </div>
      </div>
    </section>

    <aside class="space-y-3">
      <section class="glass-soft p-4">
        <h2 class="text-sm font-bold text-white">Project facts</h2>
        <dl class="mt-3 space-y-2 text-[12.5px]">
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">Compose name</dt>
            <dd class="mono font-semibold text-slate-200">{{ project.slug }}</dd>
          </div>
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">Services</dt>
            <dd class="font-semibold text-slate-200">{{ project.services.length }}</dd>
          </div>
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">Env files</dt>
            <dd class="font-semibold text-slate-200">{{ project.envFiles.length }}</dd>
          </div>
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">Created</dt>
            <dd class="font-semibold text-slate-200">{{ new Date(project.createdAt).toLocaleDateString() }}</dd>
          </div>
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">Updated</dt>
            <dd class="font-semibold text-slate-200">{{ new Date(project.updatedAt).toLocaleDateString() }}</dd>
          </div>
        </dl>
      </section>

      <section class="rounded-3xl border border-rose-400/25 bg-rose-400/[0.07] p-4">
        <h2 class="text-sm font-bold text-rose-200">Danger zone</h2>
        <p class="mt-1 text-[11.5px] leading-relaxed text-rose-200/70">
          Deleting removes the project definition, env files and deployment history from this computer.
        </p>
        <button class="btn btn-danger mt-3 w-full" type="button" :disabled="deleting" @click="remove">
          <MdiIcon :path="mdiDeleteOutline" :size="16" />
          {{ deleting ? 'Deleting…' : 'Delete project' }}
        </button>
      </section>
    </aside>
  </div>
</template>

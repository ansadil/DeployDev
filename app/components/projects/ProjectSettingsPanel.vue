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
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Made the project settings unsaved-guard label follow the active language
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized ProjectSettingsPanel strings to Arabic and added RTL-safe layout classes
 *   - 2027-01-01T11:25:00Z | by AI Agent | Required typing the project name in the delete confirmation dialog
 *   - 2027-01-01T10:28:22Z | by AI Agent | Preserved dirty settings drafts when project refreshes or edits update updatedAt, syncing normalized values only after own save
 *   - 2026-12-31T07:42:00Z | by AI Agent | Registered project settings draft with the unsaved-changes guard, returned save success and suppressed the guard after deletion
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created project settings panel with metadata form and delete action
 */
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiContentSave, mdiDeleteOutline, mdiTune } from '@mdi/js'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import type { Project } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ (e: 'saved', project: Project): void; (e: 'deleted'): void }>()

const { t } = useI18n()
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
 * Copies fields from a saved project record into the editable form.
 *
 * @private
 * @param {Project} project - Saved project values.
 * @returns {void}
 */
function applyProject(project: Project): void {
  form.name = project.name
  form.description = project.description
  form.hostId = project.hostId
  form.workDir = project.workDir
  form.composeFilename = project.composeFilename
}

/**
 * Copies project fields into the editable form.
 *
 * @returns {void}
 */
function reset(): void {
  deleted.value = false
  applyProject(props.project)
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

/** Project id the draft is currently based on. */
let loadedProjectId = ''

watch(
  () => [props.project.id, props.project.updatedAt] as const,
  ([id]) => {
    if (loadedProjectId !== id) {
      loadedProjectId = id
      reset()
      return
    }
    if (!dirty.value) reset()
  },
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
    ui.toast(t('projects.settings.nameRequired'), 'error')
    return false
  }
  if (!form.hostId) {
    ui.toast(t('projects.settings.hostRequired'), 'error')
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
    ui.toast(t('projects.settings.savedToast'), 'success')
    applyProject(saved)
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
  label: () => t('projects.settings.guardLabel', { name: props.project.name }),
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
    title: t('projects.settings.deleteConfirmTitle', { name: props.project.name }),
    message: t('projects.settings.deleteConfirmMessage'),
    confirmLabel: t('projects.settings.deleteLabel'),
    requireText: props.project.name,
  })
  if (!ok) return
  deleting.value = true
  try {
    await api.deleteProject(props.project.id)
    deleted.value = true
    ui.toast(t('projects.settings.deletedToast', { name: props.project.name }), 'success')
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
          <h2 class="text-sm font-bold text-white">{{ t('projects.settings.title') }}</h2>
          <p class="text-[11.5px] text-slate-400">{{ t('projects.settings.subtitle') }}</p>
        </div>
      </header>

      <div class="space-y-4">
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label class="label">{{ t('projects.settings.fields.name') }}</label>
            <input v-model="form.name" class="input" />
          </div>
          <div>
            <label class="label">{{ t('projects.settings.fields.composeName') }}</label>
            <input :value="project.slug" class="input mono" dir="ltr" disabled />
            <p class="field-hint">{{ t('projects.settings.fields.composeNameHint') }}</p>
          </div>
        </div>
        <div>
          <label class="label">{{ t('projects.settings.fields.description') }}</label>
          <input v-model="form.description" class="input" :placeholder="t('projects.settings.fields.descriptionPlaceholder')" />
        </div>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label class="label">{{ t('projects.settings.fields.host') }}</label>
            <select v-model="form.hostId" class="select">
              <option v-for="host in app.hosts" :key="host.id" :value="host.id">
                {{ host.name }} · {{ host.kind === 'local' ? t('projects.settings.fields.localHost') : 'SSH' }}
              </option>
            </select>
          </div>
          <div>
            <label class="label">{{ t('projects.settings.fields.composeFilename') }}</label>
            <input v-model="form.composeFilename" class="input mono" dir="ltr" />
          </div>
        </div>
        <div>
          <label class="label">{{ t('projects.settings.fields.workDir') }}</label>
          <input v-model="form.workDir" class="input mono" dir="ltr" />
          <p class="field-hint">{{ t('projects.settings.fields.workDirHint') }}</p>
        </div>

        <div class="flex items-center justify-end gap-2 border-t border-white/[0.07] pt-4">
          <button class="btn" type="button" :disabled="!dirty || saving" @click="reset">{{ t('common.actions.discard') }}</button>
          <button class="btn btn-primary" type="button" :disabled="!dirty || saving" @click="save">
            <MdiIcon :path="mdiContentSave" :size="16" />
            {{ saving ? t('common.unsaved.saving') : t('projects.settings.saveSettings') }}
          </button>
        </div>
      </div>
    </section>

    <aside class="space-y-3">
      <section class="glass-soft p-4">
        <h2 class="text-sm font-bold text-white">{{ t('projects.settings.facts.title') }}</h2>
        <dl class="mt-3 space-y-2 text-[12.5px]">
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">{{ t('projects.settings.facts.composeName') }}</dt>
            <dd class="mono font-semibold text-slate-200" dir="ltr">{{ project.slug }}</dd>
          </div>
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">{{ t('projects.settings.facts.services') }}</dt>
            <dd class="font-semibold text-slate-200">{{ project.services.length }}</dd>
          </div>
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">{{ t('projects.settings.facts.envFiles') }}</dt>
            <dd class="font-semibold text-slate-200">{{ project.envFiles.length }}</dd>
          </div>
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">{{ t('projects.settings.facts.created') }}</dt>
            <dd class="font-semibold text-slate-200">{{ new Date(project.createdAt).toLocaleDateString() }}</dd>
          </div>
          <div class="flex items-center justify-between gap-2">
            <dt class="text-slate-500">{{ t('projects.settings.facts.updated') }}</dt>
            <dd class="font-semibold text-slate-200">{{ new Date(project.updatedAt).toLocaleDateString() }}</dd>
          </div>
        </dl>
      </section>

      <section class="rounded-3xl border border-rose-400/25 bg-rose-400/[0.07] p-4">
        <h2 class="text-sm font-bold text-rose-200">{{ t('projects.settings.danger.title') }}</h2>
        <p class="mt-1 text-[11.5px] leading-relaxed text-rose-200/70">
          {{ t('projects.settings.danger.body') }}
        </p>
        <button class="btn btn-danger mt-3 w-full" type="button" :disabled="deleting" @click="remove">
          <MdiIcon :path="mdiDeleteOutline" :size="16" />
          {{ deleting ? t('projects.settings.deleting') : t('projects.settings.deleteLabel') }}
        </button>
      </section>
    </aside>
  </div>
</template>

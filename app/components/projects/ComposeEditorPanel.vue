<script setup lang="ts">
/**
 * @file Compose YAML editor and services manager panel for a project.
 *
 * Edits the project's compose file with CodeMirror, tracks unsaved changes,
 * validates through the backend on save and refreshes the parsed service list.
 * Also provides a structured services manager to add, edit (all attributes),
 * rename and delete compose services by writing through the YAML helpers.
 *
 * @module components/projects/ComposeEditorPanel
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Made the compose unsaved-guard label follow the active language
 *   - 2027-01-01T15:20:00Z | by AI Agent | Localized compose editor labels, confirmations and toasts with the existing projects catalog
 *   - 2027-01-01T11:25:00Z | by AI Agent | Required typing the service name before removing a service from the compose file
 *   - 2027-01-01T10:35:10Z | by AI Agent | Routed New service and Edit service through the unsaved-changes Save & go prompt so dirty YAML is saved before opening the form
 *   - 2026-12-31T07:45:00Z | by AI Agent | Removed the duplicate Add service button from the editor toolbar and made Save compose the primary action
 *   - 2026-12-31T07:42:00Z | by AI Agent | Registered the compose editor draft with the unsaved-changes guard and returned save success for Save & go
 *   - 2026-12-31T00:26:39Z | by Eng.Adel Agent | Added UI services manager with add, edit-all-attributes, rename and delete actions backed by the compose service form modal
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created compose editor panel with dirty tracking, save and service summary
 */
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiContentSave,
  mdiCubeOutline,
  mdiDeleteOutline,
  mdiFileCodeOutline,
  mdiPencil,
  mdiPlus,
  mdiRestore,
} from '@mdi/js'
import CodeEditor from '@/components/ui/CodeEditor.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import ServiceFormModal from '@/components/projects/ServiceFormModal.vue'
import * as api from '@/lib/api'
import { listComposeServices, removeComposeService } from '@/lib/compose'
import type { Project } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ (e: 'saved', project: Project): void }>()

const ui = useUiStore()
const guards = useUnsavedGuardStore()
const { t } = useI18n()

/** Working copy of the compose YAML. */
const yaml = ref(props.project.composeYaml)
/** Whether a save request is in flight. */
const saving = ref(false)
/** Whether the service add/edit modal is open. */
const serviceModalOpen = ref(false)
/** Service being edited, or null when adding a new service. */
const editingService = ref<string | null>(null)

watch(
  () => props.project.id,
  () => {
    yaml.value = props.project.composeYaml
  },
)

watch(
  () => props.project.composeYaml,
  (value) => {
    if (dirty.value) return
    yaml.value = value
  },
)

/** True when the editor differs from the saved compose YAML. */
const dirty = computed(() => yaml.value !== props.project.composeYaml)
/** Full path where the compose file is written on the host. */
const remotePath = computed(
  () => `${props.project.workDir.replace(/\/+$/, '')}/${props.project.composeFilename}`,
)
/** Line count of the current YAML. */
const lineCount = computed(() => yaml.value.split(/\r?\n/).length)
/** Live service summaries parsed from the working YAML. */
const services = computed(() => listComposeServices(yaml.value))

/**
 * Persists a compose YAML string and notifies the parent with the saved project.
 *
 * @param {string} nextYaml - Compose YAML to save.
 * @param {string} message - Success toast message.
 * @returns {Promise<boolean>} True when the project was saved, false on failure.
 */
async function persist(nextYaml: string, message: string): Promise<boolean> {
  saving.value = true
  try {
    const saved = await api.updateProject(props.project.id, {
      name: props.project.name,
      description: props.project.description,
      hostId: props.project.hostId,
      workDir: props.project.workDir,
      composeFilename: props.project.composeFilename,
      composeYaml: nextYaml,
      selectedEnvIds: props.project.selectedEnvIds,
    })
    yaml.value = saved.composeYaml
    ui.toast(message, 'success')
    emit('saved', saved)
    return true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    return false
  } finally {
    saving.value = false
  }
}

/**
 * Persists the edited compose YAML.
 *
 * @returns {Promise<boolean>} True when nothing is dirty or the save succeeded, false when saving failed.
 */
async function save(): Promise<boolean> {
  if (saving.value) return false
  if (!dirty.value) return true
  return persist(yaml.value, t('projects.composeEditor.savedToast'))
}

/** Guard id for the compose YAML draft. */
const composeGuardId = useUnsavedGuard({
  id: `project-compose-${props.project.id}`,
  label: () => t('projects.composeEditor.guardLabel', { name: props.project.name }),
  isDirty: () => dirty.value,
  save: () => save(),
})

/**
 * Reverts unsaved editor changes.
 *
 * @returns {void}
 */
function reset(): void {
  yaml.value = props.project.composeYaml
}

/**
 * Opens the service modal in add mode after saving any dirty YAML draft.
 *
 * @async
 * @returns {Promise<void>} Resolves when the modal opens or the prompt is cancelled.
 */
async function openAddService(): Promise<void> {
  const ok = await guards.confirmLeave([composeGuardId])
  if (!ok) return
  editingService.value = null
  serviceModalOpen.value = true
}

/**
 * Opens the service modal in edit mode for the given service after saving any dirty YAML draft.
 *
 * @async
 * @param {string} name - Existing compose service key.
 * @returns {Promise<void>} Resolves when the modal opens or the prompt is cancelled.
 */
async function openEditService(name: string): Promise<void> {
  const ok = await guards.confirmLeave([composeGuardId])
  if (!ok) return
  editingService.value = name
  serviceModalOpen.value = true
}

/**
 * Closes the service modal.
 *
 * @returns {void}
 */
function closeServiceModal(): void {
  serviceModalOpen.value = false
  editingService.value = null
}

/**
 * Handles a service saved by the modal and syncs the editor copy.
 *
 * @param {Project} fresh - Updated project record.
 * @returns {void}
 */
function onServiceSaved(fresh: Project): void {
  yaml.value = fresh.composeYaml
  emit('saved', fresh)
}

/**
 * Confirms and deletes a service from the compose file.
 *
 * @param {string} name - Service key to remove.
 * @returns {Promise<void>} Resolves when the delete finishes or is cancelled.
 */
async function removeService(name: string): Promise<void> {
  if (saving.value) return
  if (services.value.length <= 1) {
    ui.toast(t('projects.composeEditor.lastServiceToast'), 'error')
    return
  }
  const ok = await ui.confirm({
    title: t('projects.composeEditor.removeConfirmTitle', { name }),
    message: t('projects.composeEditor.removeConfirmMessage'),
    confirmLabel: t('projects.composeEditor.removeConfirm'),
    requireText: name,
  })
  if (!ok) return
  try {
    const nextYaml = removeComposeService(yaml.value, name)
    await persist(nextYaml, t('projects.composeEditor.removedToast', { name }))
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
}
</script>

<template>
  <div class="space-y-3">
    <div class="glass-soft flex flex-wrap items-center gap-3 p-3.5">
      <div class="flex h-9 w-9 flex-none items-center justify-center rounded-xl bg-sky-400/10 text-sky-300">
        <MdiIcon :path="mdiFileCodeOutline" :size="20" />
      </div>
      <div class="min-w-0 flex-1">
        <p class="truncate text-sm font-bold text-white">{{ remotePath }}</p>
        <p class="mt-0.5 text-[11.5px] text-slate-400">
          {{ t(services.length === 1 ? 'projects.composeEditor.serviceOne' : 'projects.composeEditor.serviceMany', { n: services.length }) }}
          · {{ t(lineCount === 1 ? 'projects.composeEditor.linesOne' : 'projects.composeEditor.linesMany', { n: lineCount }) }}
          <span v-if="dirty" class="accent-text font-semibold"> · {{ t('projects.composeEditor.unsaved') }}</span>
        </p>
      </div>
      <button class="btn btn-sm" type="button" :disabled="!dirty || saving" @click="reset">
        <MdiIcon :path="mdiRestore" :size="15" />
        {{ t('projects.composeEditor.reset') }}
      </button>
      <button class="btn btn-primary btn-sm" type="button" :disabled="!dirty || saving" @click="save">
        <MdiIcon :path="mdiContentSave" :size="15" />
        {{ saving ? t('projects.composeEditor.saving') : t('projects.composeEditor.saveCompose') }}
      </button>
    </div>

    <!-- Services manager -->
    <section class="glass-soft p-3.5">
      <div class="mb-2.5 flex flex-wrap items-center justify-between gap-2 px-0.5">
        <div>
          <p class="text-sm font-bold text-white">{{ t('projects.composeEditor.servicesTitle') }}</p>
          <p class="text-[11.5px] text-slate-400">
            {{ t('projects.composeEditor.servicesSubtitle') }}
          </p>
        </div>
        <button class="btn btn-sm" type="button" :disabled="saving" @click="openAddService">
          <MdiIcon :path="mdiPlus" :size="14" />
          {{ t('projects.composeEditor.newService') }}
        </button>
      </div>

      <div v-if="services.length === 0" class="glass-inset px-4 py-5 text-center text-xs text-slate-400">
        {{ t('projects.composeEditor.empty') }}
      </div>

      <div v-else class="space-y-2">
        <article
          v-for="svc in services"
          :key="svc.name"
          class="glass-inset flex flex-wrap items-center gap-3 px-3.5 py-3"
        >
          <div class="flex h-9 w-9 flex-none items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-slate-200">
            <MdiIcon :path="mdiCubeOutline" :size="19" />
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <p class="mono truncate text-[13px] font-bold text-white">{{ svc.name }}</p>
              <span v-if="svc.build" class="pill pill-warn pill-sm">{{ t('projects.composeEditor.buildBadge') }}</span>
              <span v-for="port in svc.ports" :key="port" class="chip chip-tag">{{ port }}</span>
              <span v-for="dep in svc.dependsOn" :key="dep" class="chip chip-tag">{{ t('projects.composeEditor.dependsOn', { dep }) }}</span>
            </div>
            <p class="mono mt-1 truncate text-[11.5px] text-slate-400">
              {{ svc.image || (svc.build ? t('projects.composeEditor.builtFromContext') : t('projects.composeEditor.noImage')) }}
            </p>
          </div>
          <div class="flex flex-none items-center gap-1.5">
            <button class="btn btn-sm" type="button" :disabled="saving" @click="openEditService(svc.name)">
              <MdiIcon :path="mdiPencil" :size="14" />
              {{ t('common.actions.edit') }}
            </button>
            <button
              class="btn btn-ghost btn-danger-ghost btn-sm"
              type="button"
              :disabled="saving"
              @click="removeService(svc.name)"
            >
              <MdiIcon :path="mdiDeleteOutline" :size="14" />
              {{ t('common.actions.remove') }}
            </button>
          </div>
        </article>
      </div>
    </section>

    <CodeEditor v-model="yaml" language="yaml" height="min(52vh, 560px)" />

    <ServiceFormModal
      :open="serviceModalOpen"
      :project="project"
      :service-name="editingService"
      :yaml-source="yaml"
      @close="closeServiceModal"
      @saved="onServiceSaved"
    />
  </div>
</template>

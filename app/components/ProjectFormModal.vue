<script setup lang="ts">
/**
 * @file Modal form for creating and editing deployment projects.
 *
 * Collects the project name, description, target host, working directory,
 * compose filename and (for new projects) a starter compose YAML edited with
 * the bundled CodeMirror editor. New projects are created with an initial
 * `.env` file by the backend.
 *
 * @module components/ProjectFormModal
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T07:42:00Z
 *
 * @changelog
 *   - 2026-12-31T07:42:00Z | by AI Agent | Added unsaved-changes guard and save-or-stay prompt on modal close with save success reporting
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created project create/edit modal with host selection and compose starter editor
 */
import { computed, reactive, ref, watch } from 'vue'
import { mdiLayersOutline, mdiServerNetwork } from '@mdi/js'
import CodeEditor from '@/components/ui/CodeEditor.vue'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import type { Project } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useAppStore } from '@/stores/app'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'

const props = withDefaults(defineProps<{ open: boolean; project?: Project | null }>(), { project: null })
const emit = defineEmits<{ (e: 'close'): void; (e: 'saved', project: Project): void }>()

const app = useAppStore()
const ui = useUiStore()
const guards = useUnsavedGuardStore()

/** Starter compose template for brand new projects. */
const starterYaml = 'services:\n  app:\n    image: nginx:alpine\n    ports:\n      - "8080:80"\n'

/** Form state. */
const form = reactive({
  name: '',
  description: '',
  hostId: '',
  workDir: '',
  composeFilename: 'docker-compose.yml',
  composeYaml: starterYaml,
})
/** Whether a save request is in flight. */
const saving = ref(false)
/** Serialized form snapshot captured when the modal opened. */
const baseline = ref('')

/**
 * Captures the current form state for dirty comparison.
 *
 * @returns {string} Serialized form fields.
 */
function snapshot(): string {
  return JSON.stringify({ ...form })
}

/** True when the open form differs from its initial state. */
const dirty = computed(() => props.open && snapshot() !== baseline.value)

/**
 * Closes the modal, prompting to save or stay when the form has unsaved input.
 *
 * @returns {Promise<void>} Resolves after the modal closes or the prompt is cancelled.
 */
async function requestClose(): Promise<void> {
  if (saving.value) return
  if (!dirty.value) {
    emit('close')
    return
  }
  const ok = await guards.confirmLeave([guardId])
  if (ok) emit('close')
}

/** Whether we are editing an existing project. */
const isEdit = computed(() => Boolean(props.project))
/** Title text for the modal. */
const title = computed(() => (isEdit.value ? 'Edit project' : 'New project'))

watch(
  () => [props.open, props.project?.id] as const,
  ([open]) => {
    if (!open) return
    const p = props.project
    form.name = p?.name ?? ''
    form.description = p?.description ?? ''
    form.hostId = p?.hostId ?? app.hosts[0]?.id ?? ''
    form.workDir = p?.workDir ?? ''
    form.composeFilename = p?.composeFilename ?? 'docker-compose.yml'
    form.composeYaml = p?.composeYaml ?? starterYaml
    saving.value = false
    baseline.value = snapshot()
  },
  { immediate: true },
)

/**
 * Validates and saves the project through the backend.
 *
 * @returns {Promise<boolean>} True when saved, false when validation or the backend rejected it.
 */
async function submit(): Promise<boolean> {
  if (saving.value) return false
  if (!form.name.trim()) {
    ui.toast('Project name is required', 'error')
    return false
  }
  if (!form.hostId) {
    ui.toast('Choose a target host for the project', 'error')
    return false
  }
  if (!form.composeYaml.trim()) {
    ui.toast('Compose YAML is required', 'error')
    return false
  }
  saving.value = true
  try {
    let saved: Project
    if (props.project) {
      saved = await api.updateProject(props.project.id, {
        name: form.name.trim(),
        description: form.description.trim(),
        hostId: form.hostId,
        workDir: form.workDir.trim(),
        composeFilename: form.composeFilename.trim(),
        composeYaml: form.composeYaml,
        selectedEnvIds: props.project.selectedEnvIds,
      })
      ui.toast(`Project “${saved.name}” updated`, 'success')
    } else {
      saved = await api.createProject({
        name: form.name.trim(),
        description: form.description.trim(),
        hostId: form.hostId,
        workDir: form.workDir.trim(),
        composeFilename: form.composeFilename.trim(),
        composeYaml: form.composeYaml,
      })
      ui.toast(`Project “${saved.name}” created`, 'success')
    }
    emit('saved', saved)
    emit('close')
    return true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
    return false
  } finally {
    saving.value = false
  }
}

/** Guard id used when closing this modal so only its draft is checked. */
const guardId = useUnsavedGuard({
  label: 'Project form',
  isDirty: () => dirty.value,
  save: () => submit(),
})
</script>

<template>
  <BaseModal
    :open="open"
    :title="title"
    :subtitle="isEdit ? 'Update project metadata and target host' : 'A project bundles compose YAML, env files and deployment history'"
    :icon="mdiLayersOutline"
    width="max-w-3xl"
    :dismissible="!saving"
    @close="requestClose"
  >
    <div v-if="app.hosts.length === 0" class="rounded-2xl border border-amber-400/25 bg-amber-400/10 px-4 py-3 text-sm text-amber-200">
      <p class="font-semibold">Add a Docker host first</p>
      <p class="mt-1 text-xs opacity-80">Projects deploy to a host, so connect a local or SSH Docker engine before creating one.</p>
    </div>

    <div class="space-y-4">
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div>
          <label class="label">Project name</label>
          <input v-model="form.name" class="input" placeholder="Storefront API" autofocus />
        </div>
        <div>
          <label class="label">Target host</label>
          <select v-model="form.hostId" class="select">
            <option v-if="app.hosts.length === 0" value="">No hosts available</option>
            <option v-for="host in app.hosts" :key="host.id" :value="host.id">
              {{ host.name }} · {{ host.kind === 'local' ? 'local' : 'SSH' }}
            </option>
          </select>
        </div>
      </div>

      <div>
        <label class="label">Description <span class="normal-case tracking-normal text-slate-500">(optional)</span></label>
        <input v-model="form.description" class="input" placeholder="Public API and background worker" />
      </div>

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div>
          <label class="label">Working directory on host <span class="normal-case tracking-normal text-slate-500">(optional)</span></label>
          <input v-model="form.workDir" class="input mono" placeholder="~/deploydev/projects/<slug>" />
          <p class="field-hint">Blank uses the base directory from Settings plus the project slug.</p>
        </div>
        <div>
          <label class="label">Compose file name</label>
          <input v-model="form.composeFilename" class="input mono" placeholder="docker-compose.yml" />
        </div>
      </div>

      <div>
        <div class="mb-1.5 flex items-center justify-between">
          <label class="label mb-0">Compose YAML</label>
          <span class="flex items-center gap-1.5 text-[11px] text-slate-500">
            <MdiIcon :path="mdiServerNetwork" :size="13" />
            Validated as services: mapping
          </span>
        </div>
        <CodeEditor v-model="form.composeYaml" language="yaml" height="240px" />
      </div>
    </div>

    <template #footer>
      <button class="btn" type="button" :disabled="saving" @click="requestClose">Cancel</button>
      <button
        class="btn btn-primary"
        type="button"
        :disabled="saving || app.hosts.length === 0"
        @click="submit"
      >
        {{ saving ? 'Saving…' : isEdit ? 'Save changes' : 'Create project' }}
      </button>
    </template>
  </BaseModal>
</template>

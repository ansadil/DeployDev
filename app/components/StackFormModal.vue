<script setup lang="ts">
/**
 * @file Modal form for creating and editing managed compose stacks.
 *
 * Edits stack identity (display name, compose project name), host location
 * settings and the compose YAML plus optional `.env` content using the bundled
 * CodeMirror editor. Saves through the backend which validates the YAML.
 *
 * @module components/StackFormModal
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T02:00:47Z
 *
 * @changelog
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created managed stack form modal with YAML and env editors
 */
import { reactive, ref, watch } from 'vue'
import { mdiLayersOutline } from '@mdi/js'
import CodeEditor from '@/components/ui/CodeEditor.vue'
import BaseModal from '@/components/ui/BaseModal.vue'
import * as api from '@/lib/api'
import type { StackInfo } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

const props = withDefaults(defineProps<{ open: boolean; hostId: string; stack?: StackInfo | null }>(), {
  stack: null,
})
const emit = defineEmits<{ (e: 'close'): void; (e: 'saved', stack: StackInfo): void }>()

const ui = useUiStore()

/** Form state for the managed stack. */
const form = reactive({
  name: '',
  projectName: '',
  workDir: '',
  composeFilename: 'docker-compose.yml',
  composeYaml: '',
  envContent: '',
})
/** Whether a save request is in flight. */
const saving = ref(false)

/** Starter compose template used for new stacks. */
const starterYaml = 'services:\n  app:\n    image: nginx:alpine\n    ports:\n      - "8080:80"\n'

watch(
  () => [props.open, props.stack?.id] as const,
  ([open]) => {
    if (!open) return
    const s = props.stack
    form.name = s?.name ?? ''
    form.projectName = s?.projectName ?? ''
    form.workDir = s?.workDir ?? ''
    form.composeFilename = s?.composeFilename ?? 'docker-compose.yml'
    form.composeYaml = s?.composeYaml || starterYaml
    form.envContent = s?.envContent ?? ''
    saving.value = false
  },
  { immediate: true },
)

/**
 * Validates and saves the managed stack.
 *
 * @returns {Promise<void>} Resolves when saved.
 */
async function submit(): Promise<void> {
  if (saving.value) return
  if (!form.name.trim()) {
    ui.toast('Stack name is required', 'error')
    return
  }
  if (!form.composeYaml.trim()) {
    ui.toast('Compose YAML is required', 'error')
    return
  }
  saving.value = true
  try {
    const saved = await api.saveStack({
      id: props.stack?.id ?? undefined,
      hostId: props.hostId,
      name: form.name.trim(),
      projectName: form.projectName.trim(),
      workDir: form.workDir.trim(),
      composeFilename: form.composeFilename.trim(),
      composeYaml: form.composeYaml,
      envContent: form.envContent,
    })
    ui.toast(`Stack “${saved.name}” saved`, 'success')
    emit('saved', saved)
    emit('close')
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <BaseModal
    :open="open"
    :title="stack ? 'Edit stack' : 'New managed stack'"
    subtitle="Synced to the host and controlled with docker compose"
    :icon="mdiLayersOutline"
    width="max-w-4xl"
    @close="emit('close')"
  >
    <div class="space-y-4">
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div>
          <label class="label">Stack name</label>
          <input v-model="form.name" class="input" placeholder="Observability stack" />
        </div>
        <div>
          <label class="label">Compose project name <span class="normal-case tracking-normal text-slate-500">(optional)</span></label>
          <input v-model="form.projectName" class="input mono" placeholder="auto from name" />
        </div>
        <div>
          <label class="label">Working directory on host <span class="normal-case tracking-normal text-slate-500">(optional)</span></label>
          <input v-model="form.workDir" class="input mono" placeholder="~/deploydev/stacks/<name>" />
        </div>
        <div>
          <label class="label">Compose file name</label>
          <input v-model="form.composeFilename" class="input mono" placeholder="docker-compose.yml" />
        </div>
      </div>

      <div>
        <label class="label">Compose YAML</label>
        <CodeEditor v-model="form.composeYaml" language="yaml" height="260px" />
      </div>

      <div>
        <label class="label">Environment file (.env) <span class="normal-case tracking-normal text-slate-500">(optional)</span></label>
        <CodeEditor v-model="form.envContent" language="env" height="150px" />
      </div>
    </div>

    <template #footer>
      <button class="btn" type="button" @click="emit('close')">Cancel</button>
      <button class="btn btn-primary" type="button" :disabled="saving" @click="submit">
        {{ saving ? 'Saving…' : stack ? 'Save stack' : 'Create stack' }}
      </button>
    </template>
  </BaseModal>
</template>

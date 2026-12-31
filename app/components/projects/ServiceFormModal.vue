<script setup lang="ts">
/**
 * @file Modal form for adding and editing every attribute of a compose service.
 *
 * Maps the selected service from the project's compose YAML into a structured
 * form grouped into tabbed sections (general, networking, configuration,
 * health/deploy, runtime/security and advanced YAML). On submit it rebuilds
 * the service mapping, preserves unknown nested keys, writes the YAML back
 * with comments intact and persists the project through the backend.
 *
 * @module components/projects/ServiceFormModal
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2026-12-31T07:42:00Z
 *
 * @changelog
 *   - 2026-12-31T07:42:00Z | by AI Agent | Added unsaved-changes guard and save-or-stay prompt on modal close with save success reporting
 *   - 2026-12-31T00:26:39Z | by Eng.Adel Agent | Created tabbed compose service form covering all attributes with add, edit and rename persistence
 */
import { computed, reactive, ref, watch } from 'vue'
import {
  mdiContentSave,
  mdiCubeOutline,
  mdiPuzzleOutline,
  mdiServerNetwork,
  mdiTune,
  mdiWrenchOutline,
} from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import {
  emptyServiceForm,
  getComposeServiceAttributes,
  serviceAttributesFromForm,
  serviceFormFromAttributes,
  upsertComposeService,
  type ServiceFormValues,
} from '@/lib/compose'
import type { Project } from '@/lib/types'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{
  open: boolean
  project: Project
  /** Existing service key when editing, or null when adding a new service. */
  serviceName: string | null
  /** Compose YAML to edit; defaults to the project's saved compose YAML. */
  yamlSource?: string
}>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'saved', project: Project): void }>()

const ui = useUiStore()
const guards = useUnsavedGuardStore()

/** Editable form model for the selected compose service. */
const form = reactive<ServiceFormValues>(emptyServiceForm())
/** Currently selected form section. */
const activeTab = ref('general')
/** Whether a save request is in flight. */
const saving = ref(false)
/** Validation or backend error shown above the footer. */
const error = ref('')

/** Tabs grouping the compose service attributes. */
const tabs = [
  { key: 'general', label: 'General', icon: mdiCubeOutline },
  { key: 'network', label: 'Ports & network', icon: mdiServerNetwork },
  { key: 'config', label: 'Config & storage', icon: mdiTune },
  { key: 'health', label: 'Health & deploy', icon: mdiContentSave },
  { key: 'runtime', label: 'Runtime & security', icon: mdiWrenchOutline },
  { key: 'advanced', label: 'Advanced YAML', icon: mdiPuzzleOutline },
]

/** Compose YAML currently being edited. */
const sourceYaml = computed(() => props.yamlSource ?? props.project.composeYaml)
/** Existing raw attributes of the edited service. */
const originalAttributes = computed<Record<string, unknown>>(() =>
  props.serviceName ? getComposeServiceAttributes(sourceYaml.value, props.serviceName) : {},
)
/** Modal title based on add/edit mode. */
const modalTitle = computed(() =>
  props.serviceName ? `Edit service · ${props.serviceName}` : 'Add compose service',
)
/** Modal subtitle describing the target project and compose file. */
const modalSubtitle = computed(() => `${props.project.name} · ${props.project.composeFilename}`)

/**
 * Resets the form from the selected service or a blank template.
 *
 * @returns {void}
 */
function resetForm(): void {
  error.value = ''
  activeTab.value = 'general'
  if (props.serviceName) {
    Object.assign(form, serviceFormFromAttributes(props.serviceName, originalAttributes.value))
  } else {
    Object.assign(form, emptyServiceForm())
  }
}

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

/** True when the open form differs from the service it was loaded from. */
const dirty = computed(() => props.open && snapshot() !== baseline.value)

watch(
  () => [props.open, props.serviceName] as const,
  ([open]) => {
    if (!open) return
    resetForm()
    baseline.value = snapshot()
  },
  { immediate: true },
)

/**
 * Returns the parsed YAML for the current form state.
 *
 * @returns {Record<string, unknown>} Service attributes without the service key.
 * @throws {Error} When the advanced YAML is invalid or not a mapping.
 */
function buildAttributes(): Record<string, unknown> {
  return serviceAttributesFromForm(form, originalAttributes.value)
}

/**
 * Validates the form and persists the updated compose YAML through the backend.
 *
 * @returns {Promise<boolean>} True when saved, false when validation or the backend rejected it.
 */
async function save(): Promise<boolean> {
  if (saving.value) return false
  error.value = ''
  const name = form.name.trim()
  if (!name) {
    error.value = 'Service name is required'
    return false
  }
  if (!/^[a-zA-Z0-9][a-zA-Z0-9_.-]*$/.test(name)) {
    error.value = 'Service name may only contain letters, numbers, dots, dashes and underscores'
    return false
  }
  if (!form.image.trim() && !(form.buildEnabled && form.buildContext.trim())) {
    error.value = 'Provide an image or enable build with a build context'
    return false
  }
  let nextYaml = ''
  let attributes: Record<string, unknown>
  try {
    attributes = buildAttributes()
    nextYaml = upsertComposeService(sourceYaml.value, props.serviceName, name, attributes)
  } catch (e: unknown) {
    error.value = e instanceof Error ? e.message : String(e)
    return false
  }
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
    ui.toast(props.serviceName ? `Service "${name}" updated` : `Service "${name}" added`, 'success')
    emit('saved', saved)
    emit('close')
    return true
  } catch (e: unknown) {
    const message = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    error.value = message
    ui.toast(message, 'error')
    return false
  } finally {
    saving.value = false
  }
}

/** Guard id used when closing this modal so only its draft is checked. */
const guardId = useUnsavedGuard({
  label: 'Compose service form',
  isDirty: () => dirty.value,
  save: () => save(),
})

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
</script>

<template>
  <BaseModal
    :open="open"
    :title="modalTitle"
    :subtitle="modalSubtitle"
    :icon="mdiPuzzleOutline"
    width="max-w-4xl"
    :dismissible="!saving"
    @close="requestClose"
  >
    <div class="space-y-4">
      <div class="glass-inset flex flex-wrap items-center gap-3 px-3.5 py-3">
        <div class="min-w-[180px] flex-1">
          <label class="label" for="svc-name">Service name</label>
          <input id="svc-name" v-model="form.name" class="input mono" placeholder="app" autocomplete="off" />
        </div>
        <div class="min-w-[180px] flex-[2]">
          <label class="label" for="svc-image">Image</label>
          <input id="svc-image" v-model="form.image" class="input mono" placeholder="nginx:alpine" autocomplete="off" />
        </div>
        <label class="flex cursor-pointer items-center gap-2 self-end pb-2 text-[12.5px] text-slate-200">
          <input v-model="form.buildEnabled" type="checkbox" class="checkbox" />
          Build instead / also
        </label>
      </div>

      <nav class="glass-soft no-scrollbar flex items-center gap-1.5 overflow-x-auto p-1.5">
        <button
          v-for="item in tabs"
          :key="item.key"
          class="subtab"
          :class="{ 'subtab-active': activeTab === item.key }"
          type="button"
          @click="activeTab = item.key"
        >
          <MdiIcon :path="item.icon" :size="15" class="subtab-icon" />
          {{ item.label }}
        </button>
      </nav>

      <!-- General -->
      <div v-if="activeTab === 'general'" class="space-y-4">
        <section class="glass-inset space-y-3 p-4">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500">Build</p>
          <div class="flex flex-wrap gap-x-6 gap-y-2">
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.buildEnabled" type="checkbox" class="checkbox" />
              Enable build section
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.buildNoCache" type="checkbox" class="checkbox" :disabled="!form.buildEnabled" />
              No cache
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.buildPull" type="checkbox" class="checkbox" :disabled="!form.buildEnabled" />
              Always pull base image
            </label>
          </div>
          <div v-if="form.buildEnabled" class="grid grid-cols-1 gap-3 md:grid-cols-2">
            <div class="md:col-span-2">
              <label class="label">Build context</label>
              <input v-model="form.buildContext" class="input mono" placeholder=". or https://github.com/org/repo.git" />
            </div>
            <div>
              <label class="label">Dockerfile</label>
              <input v-model="form.buildDockerfile" class="input mono" placeholder="Dockerfile" />
            </div>
            <div>
              <label class="label">Target stage</label>
              <input v-model="form.buildTarget" class="input mono" placeholder="production" />
            </div>
            <div>
              <label class="label">Build network</label>
              <input v-model="form.buildNetwork" class="input mono" placeholder="host" />
            </div>
            <div>
              <label class="label">Build args</label>
              <textarea v-model="form.buildArgs" class="textarea mono" rows="3" placeholder="NODE_ENV=production" />
            </div>
            <div>
              <label class="label">Build labels</label>
              <textarea v-model="form.buildLabels" class="textarea mono" rows="3" placeholder="org.example=value" />
            </div>
          </div>
        </section>

        <section class="grid grid-cols-1 gap-3 md:grid-cols-3">
          <div>
            <label class="label">Container name</label>
            <input v-model="form.containerName" class="input mono" placeholder="my-app" />
          </div>
          <div>
            <label class="label">Restart policy</label>
            <select v-model="form.restart" class="input">
              <option value="">Unset</option>
              <option value="no">no</option>
              <option value="always">always</option>
              <option value="on-failure">on-failure</option>
              <option value="unless-stopped">unless-stopped</option>
            </select>
          </div>
          <div>
            <label class="label">Pull policy</label>
            <select v-model="form.pullPolicy" class="input">
              <option value="">Unset</option>
              <option value="always">always</option>
              <option value="never">never</option>
              <option value="missing">missing</option>
              <option value="build">build</option>
            </select>
          </div>
          <div>
            <label class="label">Platform</label>
            <input v-model="form.platform" class="input mono" placeholder="linux/amd64" />
          </div>
          <div>
            <label class="label">Hostname</label>
            <input v-model="form.hostname" class="input mono" placeholder="app.local" />
          </div>
          <div>
            <label class="label">Domain name</label>
            <input v-model="form.domainname" class="input mono" placeholder="example.local" />
          </div>
          <div>
            <label class="label">User</label>
            <input v-model="form.user" class="input mono" placeholder="1000:1000" />
          </div>
          <div>
            <label class="label">Working directory</label>
            <input v-model="form.workingDir" class="input mono" placeholder="/app" />
          </div>
          <div>
            <label class="label">Stop signal</label>
            <input v-model="form.stopSignal" class="input mono" placeholder="SIGTERM" />
          </div>
          <div class="md:col-span-3">
            <label class="label">Command override</label>
            <textarea v-model="form.command" class="textarea mono" rows="2" placeholder='["node", "server.js"] or plain shell text' />
            <p class="field-hint">Plain text is stored as a string; a JSON array like ["node", "server.js"] is stored in exec form.</p>
          </div>
          <div class="md:col-span-3">
            <label class="label">Entrypoint override</label>
            <textarea v-model="form.entrypoint" class="textarea mono" rows="2" placeholder='["/docker-entrypoint.sh"]' />
          </div>
        </section>

        <section class="glass-inset p-4">
          <p class="mb-3 text-[11px] font-bold uppercase tracking-wider text-slate-500">Container flags</p>
          <div class="grid grid-cols-2 gap-2.5 md:grid-cols-3">
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.tty" type="checkbox" class="checkbox" />
              Allocate TTY
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.stdinOpen" type="checkbox" class="checkbox" />
              Keep stdin open
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.privileged" type="checkbox" class="checkbox" />
              Privileged
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.readOnly" type="checkbox" class="checkbox" />
              Read-only root filesystem
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.init" type="checkbox" class="checkbox" />
              Run init process
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.oomKillDisable" type="checkbox" class="checkbox" />
              Disable OOM killer
            </label>
          </div>
        </section>
      </div>

      <!-- Ports & network -->
      <div v-else-if="activeTab === 'network'" class="space-y-4">
        <section class="grid grid-cols-1 gap-3 md:grid-cols-3">
          <div>
            <label class="label">Network mode</label>
            <input v-model="form.networkMode" class="input mono" placeholder="host / bridge / service:name" />
          </div>
          <div>
            <label class="label">IPC</label>
            <input v-model="form.ipc" class="input mono" placeholder="host / shareable" />
          </div>
          <div>
            <label class="label">PID</label>
            <input v-model="form.pid" class="input mono" placeholder="host" />
          </div>
          <div>
            <label class="label">UTS</label>
            <input v-model="form.uts" class="input mono" placeholder="host" />
          </div>
          <div>
            <label class="label">User namespace mode</label>
            <input v-model="form.usernsMode" class="input mono" placeholder="host" />
          </div>
          <div>
            <label class="label">Runtime</label>
            <input v-model="form.runtime" class="input mono" placeholder="runc" />
          </div>
          <div>
            <label class="label">Isolation</label>
            <input v-model="form.isolation" class="input mono" placeholder="default" />
          </div>
        </section>

        <section class="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <label class="label">Ports</label>
            <textarea v-model="form.ports" class="textarea mono" rows="4" placeholder="8080:80&#10;127.0.0.1:5432:5432" />
            <p class="field-hint">One mapping per line: <span class="mono">[host_ip:]published:target[/protocol]</span>.</p>
          </div>
          <div>
            <label class="label">Expose</label>
            <textarea v-model="form.expose" class="textarea mono" rows="4" placeholder="3000&#10;9229" />
          </div>
          <div>
            <label class="label">Networks</label>
            <textarea v-model="form.networks" class="textarea mono" rows="3" placeholder="frontend&#10;backend" />
            <p class="field-hint">Existing network options are preserved when editing a service that used the mapping syntax.</p>
          </div>
          <div>
            <label class="label">Depends on</label>
            <textarea v-model="form.dependsOn" class="textarea mono" rows="3" placeholder="db&#10;redis" />
          </div>
          <div>
            <label class="label">DNS servers</label>
            <textarea v-model="form.dns" class="textarea mono" rows="2" placeholder="8.8.8.8&#10;1.1.1.1" />
          </div>
          <div>
            <label class="label">DNS search</label>
            <textarea v-model="form.dnsSearch" class="textarea mono" rows="2" placeholder="example.com" />
          </div>
          <div>
            <label class="label">DNS options</label>
            <textarea v-model="form.dnsOpt" class="textarea mono" rows="2" placeholder="ndots:2" />
          </div>
          <div>
            <label class="label">Extra hosts</label>
            <textarea v-model="form.extraHosts" class="textarea mono" rows="2" placeholder="host.docker.internal:host-gateway" />
          </div>
          <div>
            <label class="label">Links</label>
            <textarea v-model="form.links" class="textarea mono" rows="2" placeholder="db:database" />
          </div>
          <div>
            <label class="label">External links</label>
            <textarea v-model="form.externalLinks" class="textarea mono" rows="2" placeholder="other-container:alias" />
          </div>
        </section>
      </div>

      <!-- Config & storage -->
      <div v-else-if="activeTab === 'config'" class="space-y-4">
        <section class="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <label class="label">Environment variables</label>
            <textarea v-model="form.environment" class="textarea mono" rows="6" placeholder="NODE_ENV=production&#10;API_KEY=${API_KEY}" />
            <p class="field-hint">One <span class="mono">KEY=VALUE</span> per line. Values may reference variables from env files.</p>
          </div>
          <div>
            <label class="label">Labels</label>
            <textarea v-model="form.labels" class="textarea mono" rows="6" placeholder="traefik.enable=true" />
          </div>
          <div>
            <label class="label">Volumes</label>
            <textarea v-model="form.volumes" class="textarea mono" rows="5" placeholder="./data:/var/lib/data&#10;cache:/cache:ro" />
            <p class="field-hint">One mount per line: <span class="mono">source:target[:ro]</span>. Long-syntax mounts are converted to short form.</p>
          </div>
          <div>
            <label class="label">Env files</label>
            <textarea v-model="form.envFile" class="textarea mono" rows="3" placeholder=".env&#10;.env.local" />
          </div>
          <div>
            <label class="label">Tmpfs mounts</label>
            <textarea v-model="form.tmpfs" class="textarea mono" rows="3" placeholder="/run&#10;/tmp:size=64m" />
          </div>
          <div>
            <label class="label">Volumes from</label>
            <textarea v-model="form.volumesFrom" class="textarea mono" rows="3" placeholder="data-container:ro" />
          </div>
          <div>
            <label class="label">Annotations</label>
            <textarea v-model="form.annotations" class="textarea mono" rows="3" placeholder="com.example.owner=team-a" />
          </div>
          <div>
            <label class="label">Profiles</label>
            <textarea v-model="form.profiles" class="textarea mono" rows="3" placeholder="debug&#10;tools" />
          </div>
          <div>
            <label class="label">Secrets</label>
            <textarea v-model="form.secrets" class="textarea mono" rows="2" placeholder="db_password" />
          </div>
          <div>
            <label class="label">Configs</label>
            <textarea v-model="form.configs" class="textarea mono" rows="2" placeholder="nginx_config" />
          </div>
        </section>
      </div>

      <!-- Health & deploy -->
      <div v-else-if="activeTab === 'health'" class="space-y-4">
        <section class="glass-inset grid grid-cols-1 gap-3 p-4 md:grid-cols-4">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500 md:col-span-4">Healthcheck</p>
          <div>
            <label class="label">Test kind</label>
            <select v-model="form.healthTestKind" class="input">
              <option value="CMD-SHELL">CMD-SHELL</option>
              <option value="CMD">CMD (exec form)</option>
              <option value="NONE">NONE (disabled)</option>
            </select>
          </div>
          <div class="md:col-span-3">
            <label class="label">Command</label>
            <input
              v-model="form.healthTest"
              class="input mono"
              :disabled="form.healthTestKind === 'NONE' || form.healthDisable"
              placeholder="curl -f http://localhost/ || exit 1"
            />
          </div>
          <div>
            <label class="label">Interval</label>
            <input v-model="form.healthInterval" class="input mono" placeholder="30s" />
          </div>
          <div>
            <label class="label">Timeout</label>
            <input v-model="form.healthTimeout" class="input mono" placeholder="10s" />
          </div>
          <div>
            <label class="label">Retries</label>
            <input v-model="form.healthRetries" class="input mono" type="number" min="0" placeholder="3" />
          </div>
          <div>
            <label class="label">Start period</label>
            <input v-model="form.healthStartPeriod" class="input mono" placeholder="5s" />
          </div>
          <div>
            <label class="label">Start interval</label>
            <input v-model="form.healthStartInterval" class="input mono" placeholder="2s" />
          </div>
          <label class="flex cursor-pointer items-center gap-2 self-end pb-2 text-[12.5px] text-slate-200">
            <input v-model="form.healthDisable" type="checkbox" class="checkbox" />
            Disable healthcheck
          </label>
        </section>

        <section class="glass-inset grid grid-cols-1 gap-3 p-4 md:grid-cols-4">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500 md:col-span-4">Deploy</p>
          <div>
            <label class="label">Mode</label>
            <select v-model="form.deployMode" class="input">
              <option value="">Unset</option>
              <option value="replicated">replicated</option>
              <option value="global">global</option>
            </select>
          </div>
          <div>
            <label class="label">Replicas</label>
            <input v-model="form.replicas" class="input mono" type="number" min="0" placeholder="1" />
          </div>
          <div>
            <label class="label">CPUs limit</label>
            <input v-model="form.cpusLimit" class="input mono" placeholder="0.50" />
          </div>
          <div>
            <label class="label">Memory limit</label>
            <input v-model="form.memoryLimit" class="input mono" placeholder="512M" />
          </div>
          <div>
            <label class="label">CPUs reservation</label>
            <input v-model="form.cpusReservation" class="input mono" placeholder="0.25" />
          </div>
          <div>
            <label class="label">Memory reservation</label>
            <input v-model="form.memoryReservation" class="input mono" placeholder="256M" />
          </div>
          <div>
            <label class="label">Restart condition</label>
            <select v-model="form.restartCondition" class="input">
              <option value="">Unset</option>
              <option value="none">none</option>
              <option value="on-failure">on-failure</option>
              <option value="any">any</option>
            </select>
          </div>
          <div>
            <label class="label">Restart delay</label>
            <input v-model="form.restartDelay" class="input mono" placeholder="5s" />
          </div>
          <div>
            <label class="label">Max attempts</label>
            <input v-model="form.restartMaxAttempts" class="input mono" type="number" min="0" placeholder="3" />
          </div>
          <div>
            <label class="label">Restart window</label>
            <input v-model="form.restartWindow" class="input mono" placeholder="120s" />
          </div>
        </section>
      </div>

      <!-- Runtime & security -->
      <div v-else-if="activeTab === 'runtime'" class="space-y-4">
        <section class="grid grid-cols-1 gap-3 md:grid-cols-3">
          <div>
            <label class="label">Stop grace period</label>
            <input v-model="form.stopGracePeriod" class="input mono" placeholder="30s" />
          </div>
          <div>
            <label class="label">Shared memory size</label>
            <input v-model="form.shmSize" class="input mono" placeholder="64m" />
          </div>
          <div>
            <label class="label">OOM score adjustment</label>
            <input v-model="form.oomScoreAdj" class="input mono" placeholder="0" />
          </div>
        </section>

        <section class="glass-inset grid grid-cols-1 gap-3 p-4 md:grid-cols-4">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500 md:col-span-4">Legacy resource limits</p>
          <div>
            <label class="label">CPUs</label>
            <input v-model="form.cpus" class="input mono" placeholder="1.0" />
          </div>
          <div>
            <label class="label">Memory limit</label>
            <input v-model="form.memLimit" class="input mono" placeholder="512m" />
          </div>
          <div>
            <label class="label">Memory reservation</label>
            <input v-model="form.memReservation" class="input mono" placeholder="256m" />
          </div>
          <div>
            <label class="label">Memory + swap limit</label>
            <input v-model="form.memswapLimit" class="input mono" placeholder="1g" />
          </div>
          <div>
            <label class="label">CPU shares</label>
            <input v-model="form.cpuShares" class="input mono" placeholder="1024" />
          </div>
          <div>
            <label class="label">CPU quota</label>
            <input v-model="form.cpuQuota" class="input mono" placeholder="50000" />
          </div>
          <div>
            <label class="label">CPU set</label>
            <input v-model="form.cpuset" class="input mono" placeholder="0-1" />
          </div>
          <div>
            <label class="label">PIDs limit</label>
            <input v-model="form.pidsLimit" class="input mono" placeholder="256" />
          </div>
        </section>

        <section class="glass-inset grid grid-cols-1 gap-3 p-4 md:grid-cols-2">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500 md:col-span-2">Logging</p>
          <div>
            <label class="label">Driver</label>
            <input v-model="form.logDriver" class="input mono" placeholder="json-file" />
          </div>
          <div>
            <label class="label">Options</label>
            <textarea v-model="form.logOptions" class="textarea mono" rows="2" placeholder="max-size=10m&#10;max-file=3" />
          </div>
        </section>

        <section class="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <label class="label">Add capabilities</label>
            <textarea v-model="form.capAdd" class="textarea mono" rows="2" placeholder="NET_ADMIN" />
          </div>
          <div>
            <label class="label">Drop capabilities</label>
            <textarea v-model="form.capDrop" class="textarea mono" rows="2" placeholder="ALL" />
          </div>
          <div>
            <label class="label">Security options</label>
            <textarea v-model="form.securityOpt" class="textarea mono" rows="2" placeholder="no-new-privileges:true" />
          </div>
          <div>
            <label class="label">Sysctls</label>
            <textarea v-model="form.sysctls" class="textarea mono" rows="2" placeholder="net.core.somaxconn=1024" />
          </div>
          <div>
            <label class="label">Devices</label>
            <textarea v-model="form.devices" class="textarea mono" rows="2" placeholder="/dev/ttyUSB0:/dev/ttyUSB0" />
          </div>
          <div>
            <label class="label">Ulimits</label>
            <textarea v-model="form.ulimits" class="textarea mono" rows="2" placeholder="nofile=1024:2048" />
            <p class="field-hint">One per line: <span class="mono">name=soft:hard</span> or <span class="mono">name=value</span>.</p>
          </div>
          <div>
            <label class="label">Supplementary groups</label>
            <textarea v-model="form.groupAdd" class="textarea mono" rows="2" placeholder="audio&#10;video" />
          </div>
        </section>
      </div>

      <!-- Advanced YAML -->
      <div v-else class="space-y-3">
        <div class="glass-inset px-4 py-3 text-[12px] leading-relaxed text-slate-400">
          Any extra compose service attributes not covered by the structured form (for example
          <span class="mono text-slate-300">extends</span>, <span class="mono text-slate-300">credential_spec</span> or
          <span class="mono text-slate-300">storage_opt</span>) can be edited here as a YAML mapping. Values entered here are
          merged last and override generated keys. Unknown keys found when the form opened are preserved automatically.
        </div>
        <textarea
          v-model="form.extraYaml"
          class="textarea mono"
          rows="12"
          spellcheck="false"
          placeholder="extends:&#10;  service: base&#10;  file: common.yml"
        />
      </div>

      <div
        v-if="error"
        class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-4 py-3 text-[12.5px] text-rose-200"
      >
        <MdiIcon :path="mdiPuzzleOutline" :size="16" class="mt-0.5 flex-none" />
        <p class="min-w-0 break-words">{{ error }}</p>
      </div>
    </div>

    <template #footer>
      <button class="btn" type="button" :disabled="saving" @click="requestClose">Cancel</button>
      <button class="btn btn-primary" type="button" :disabled="saving" @click="save">
        <MdiIcon :path="mdiContentSave" :size="16" />
        {{ saving ? 'Saving…' : serviceName ? 'Save service' : 'Add service' }}
      </button>
    </template>
  </BaseModal>
</template>

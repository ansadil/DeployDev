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
 * @lastModified 2027-01-01T15:26:00Z
 *
 * @changelog
 *   - 2027-01-01T15:26:00Z | by AI Agent | Made the service form unsaved-guard label follow the active language
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized ServiceFormModal strings to Arabic and added RTL-safe layout classes
 *   - 2026-12-31T07:42:00Z | by AI Agent | Added unsaved-changes guard and save-or-stay prompt on modal close with save success reporting
 *   - 2026-12-31T00:26:39Z | by Eng.Adel Agent | Created tabbed compose service form covering all attributes with add, edit and rename persistence
 */
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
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

const { t } = useI18n()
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

/** Tabs grouping the compose service attributes with translation keys resolved in the template. */
const tabs = [
  { key: 'general', labelKey: 'projects.serviceForm.tabs.general', icon: mdiCubeOutline },
  { key: 'network', labelKey: 'projects.serviceForm.tabs.network', icon: mdiServerNetwork },
  { key: 'config', labelKey: 'projects.serviceForm.tabs.config', icon: mdiTune },
  { key: 'health', labelKey: 'projects.serviceForm.tabs.health', icon: mdiContentSave },
  { key: 'runtime', labelKey: 'projects.serviceForm.tabs.runtime', icon: mdiWrenchOutline },
  { key: 'advanced', labelKey: 'projects.serviceForm.tabs.advanced', icon: mdiPuzzleOutline },
]

/** Compose YAML currently being edited. */
const sourceYaml = computed(() => props.yamlSource ?? props.project.composeYaml)
/** Existing raw attributes of the edited service. */
const originalAttributes = computed<Record<string, unknown>>(() =>
  props.serviceName ? getComposeServiceAttributes(sourceYaml.value, props.serviceName) : {},
)
/** Modal title based on add/edit mode. */
const modalTitle = computed(() =>
  props.serviceName
    ? t('projects.serviceForm.titleEdit', { name: props.serviceName })
    : t('projects.serviceForm.titleNew'),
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
    error.value = t('projects.serviceForm.errors.nameRequired')
    return false
  }
  if (!/^[a-zA-Z0-9][a-zA-Z0-9_.-]*$/.test(name)) {
    error.value = t('projects.serviceForm.errors.nameInvalid')
    return false
  }
  if (!form.image.trim() && !(form.buildEnabled && form.buildContext.trim())) {
    error.value = t('projects.serviceForm.errors.imageOrBuild')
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
    ui.toast(
      props.serviceName
        ? t('projects.serviceForm.toasts.updated', { name })
        : t('projects.serviceForm.toasts.added', { name }),
      'success',
    )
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
  label: () => t('projects.serviceForm.guardLabel'),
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
          <label class="label" for="svc-name">{{ t('projects.serviceForm.fields.serviceName') }}</label>
          <input id="svc-name" v-model="form.name" class="input mono" dir="ltr" placeholder="app" autocomplete="off" />
        </div>
        <div class="min-w-[180px] flex-[2]">
          <label class="label" for="svc-image">{{ t('projects.serviceForm.fields.image') }}</label>
          <input id="svc-image" v-model="form.image" class="input mono" dir="ltr" placeholder="nginx:alpine" autocomplete="off" />
        </div>
        <label class="flex cursor-pointer items-center gap-2 self-end pb-2 text-[12.5px] text-slate-200">
          <input v-model="form.buildEnabled" type="checkbox" class="checkbox" />
          {{ t('projects.serviceForm.buildInstead') }}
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
          {{ t(item.labelKey) }}
        </button>
      </nav>

      <!-- General -->
      <div v-if="activeTab === 'general'" class="space-y-4">
        <section class="glass-inset space-y-3 p-4">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500">{{ t('projects.serviceForm.sections.build') }}</p>
          <div class="flex flex-wrap gap-x-6 gap-y-2">
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.buildEnabled" type="checkbox" class="checkbox" />
              {{ t('projects.serviceForm.build.enable') }}
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.buildNoCache" type="checkbox" class="checkbox" :disabled="!form.buildEnabled" />
              {{ t('projects.serviceForm.build.noCache') }}
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.buildPull" type="checkbox" class="checkbox" :disabled="!form.buildEnabled" />
              {{ t('projects.serviceForm.build.pull') }}
            </label>
          </div>
          <div v-if="form.buildEnabled" class="grid grid-cols-1 gap-3 md:grid-cols-2">
            <div class="md:col-span-2">
              <label class="label">{{ t('projects.serviceForm.fields.buildContext') }}</label>
              <input v-model="form.buildContext" class="input mono" dir="ltr" placeholder=". or https://github.com/org/repo.git" />
            </div>
            <div>
              <label class="label">{{ t('projects.serviceForm.fields.dockerfile') }}</label>
              <input v-model="form.buildDockerfile" class="input mono" dir="ltr" placeholder="Dockerfile" />
            </div>
            <div>
              <label class="label">{{ t('projects.serviceForm.fields.targetStage') }}</label>
              <input v-model="form.buildTarget" class="input mono" dir="ltr" placeholder="production" />
            </div>
            <div>
              <label class="label">{{ t('projects.serviceForm.fields.buildNetwork') }}</label>
              <input v-model="form.buildNetwork" class="input mono" dir="ltr" placeholder="host" />
            </div>
            <div>
              <label class="label">{{ t('projects.serviceForm.fields.buildArgs') }}</label>
              <textarea v-model="form.buildArgs" class="textarea mono" dir="ltr" rows="3" placeholder="NODE_ENV=production" />
            </div>
            <div>
              <label class="label">{{ t('projects.serviceForm.fields.buildLabels') }}</label>
              <textarea v-model="form.buildLabels" class="textarea mono" dir="ltr" rows="3" placeholder="org.example=value" />
            </div>
          </div>
        </section>

        <section class="grid grid-cols-1 gap-3 md:grid-cols-3">
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.containerName') }}</label>
            <input v-model="form.containerName" class="input mono" dir="ltr" placeholder="my-app" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.restartPolicy') }}</label>
            <select v-model="form.restart" class="input">
              <option value="">{{ t('projects.serviceForm.options.unset') }}</option>
              <option value="no">no</option>
              <option value="always">always</option>
              <option value="on-failure">on-failure</option>
              <option value="unless-stopped">unless-stopped</option>
            </select>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.pullPolicy') }}</label>
            <select v-model="form.pullPolicy" class="input">
              <option value="">{{ t('projects.serviceForm.options.unset') }}</option>
              <option value="always">always</option>
              <option value="never">never</option>
              <option value="missing">missing</option>
              <option value="build">build</option>
            </select>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.platform') }}</label>
            <input v-model="form.platform" class="input mono" dir="ltr" placeholder="linux/amd64" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.hostname') }}</label>
            <input v-model="form.hostname" class="input mono" dir="ltr" placeholder="app.local" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.domainname') }}</label>
            <input v-model="form.domainname" class="input mono" dir="ltr" placeholder="example.local" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.user') }}</label>
            <input v-model="form.user" class="input mono" dir="ltr" placeholder="1000:1000" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.workingDir') }}</label>
            <input v-model="form.workingDir" class="input mono" dir="ltr" placeholder="/app" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.stopSignal') }}</label>
            <input v-model="form.stopSignal" class="input mono" dir="ltr" placeholder="SIGTERM" />
          </div>
          <div class="md:col-span-3">
            <label class="label">{{ t('projects.serviceForm.fields.command') }}</label>
            <textarea v-model="form.command" class="textarea mono" dir="ltr" rows="2" :placeholder="t('projects.serviceForm.placeholders.command')" />
            <p class="field-hint">{{ t('projects.serviceForm.hints.command') }}</p>
          </div>
          <div class="md:col-span-3">
            <label class="label">{{ t('projects.serviceForm.fields.entrypoint') }}</label>
            <textarea v-model="form.entrypoint" class="textarea mono" dir="ltr" rows="2" placeholder='["/docker-entrypoint.sh"]' />
          </div>
        </section>

        <section class="glass-inset p-4">
          <p class="mb-3 text-[11px] font-bold uppercase tracking-wider text-slate-500">{{ t('projects.serviceForm.sections.containerFlags') }}</p>
          <div class="grid grid-cols-2 gap-2.5 md:grid-cols-3">
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.tty" type="checkbox" class="checkbox" />
              {{ t('projects.serviceForm.flags.tty') }}
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.stdinOpen" type="checkbox" class="checkbox" />
              {{ t('projects.serviceForm.flags.stdin') }}
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.privileged" type="checkbox" class="checkbox" />
              {{ t('projects.serviceForm.flags.privileged') }}
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.readOnly" type="checkbox" class="checkbox" />
              {{ t('projects.serviceForm.flags.readOnly') }}
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.init" type="checkbox" class="checkbox" />
              {{ t('projects.serviceForm.flags.init') }}
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
              <input v-model="form.oomKillDisable" type="checkbox" class="checkbox" />
              {{ t('projects.serviceForm.flags.oomKill') }}
            </label>
          </div>
        </section>
      </div>

      <!-- Ports & network -->
      <div v-else-if="activeTab === 'network'" class="space-y-4">
        <section class="grid grid-cols-1 gap-3 md:grid-cols-3">
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.networkMode') }}</label>
            <input v-model="form.networkMode" class="input mono" dir="ltr" placeholder="host / bridge / service:name" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.ipc') }}</label>
            <input v-model="form.ipc" class="input mono" dir="ltr" placeholder="host / shareable" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.pid') }}</label>
            <input v-model="form.pid" class="input mono" dir="ltr" placeholder="host" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.uts') }}</label>
            <input v-model="form.uts" class="input mono" dir="ltr" placeholder="host" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.usernsMode') }}</label>
            <input v-model="form.usernsMode" class="input mono" dir="ltr" placeholder="host" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.runtime') }}</label>
            <input v-model="form.runtime" class="input mono" dir="ltr" placeholder="runc" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.isolation') }}</label>
            <input v-model="form.isolation" class="input mono" dir="ltr" placeholder="default" />
          </div>
        </section>

        <section class="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.ports') }}</label>
            <textarea v-model="form.ports" class="textarea mono" dir="ltr" rows="4" placeholder="8080:80&#10;127.0.0.1:5432:5432" />
            <p class="field-hint">{{ t('projects.serviceForm.hints.portsPrefix') }} <span class="mono" dir="ltr">[host_ip:]published:target[/protocol]</span>.</p>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.expose') }}</label>
            <textarea v-model="form.expose" class="textarea mono" dir="ltr" rows="4" placeholder="3000&#10;9229" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.networks') }}</label>
            <textarea v-model="form.networks" class="textarea mono" dir="ltr" rows="3" placeholder="frontend&#10;backend" />
            <p class="field-hint">{{ t('projects.serviceForm.hints.networks') }}</p>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.dependsOn') }}</label>
            <textarea v-model="form.dependsOn" class="textarea mono" dir="ltr" rows="3" placeholder="db&#10;redis" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.dns') }}</label>
            <textarea v-model="form.dns" class="textarea mono" dir="ltr" rows="2" placeholder="8.8.8.8&#10;1.1.1.1" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.dnsSearch') }}</label>
            <textarea v-model="form.dnsSearch" class="textarea mono" dir="ltr" rows="2" placeholder="example.com" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.dnsOpt') }}</label>
            <textarea v-model="form.dnsOpt" class="textarea mono" dir="ltr" rows="2" placeholder="ndots:2" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.extraHosts') }}</label>
            <textarea v-model="form.extraHosts" class="textarea mono" dir="ltr" rows="2" placeholder="host.docker.internal:host-gateway" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.links') }}</label>
            <textarea v-model="form.links" class="textarea mono" dir="ltr" rows="2" placeholder="db:database" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.externalLinks') }}</label>
            <textarea v-model="form.externalLinks" class="textarea mono" dir="ltr" rows="2" placeholder="other-container:alias" />
          </div>
        </section>
      </div>

      <!-- Config & storage -->
      <div v-else-if="activeTab === 'config'" class="space-y-4">
        <section class="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.environment') }}</label>
            <textarea v-model="form.environment" class="textarea mono" dir="ltr" rows="6" placeholder="NODE_ENV=production&#10;API_KEY=${API_KEY}" />
            <p class="field-hint">{{ t('projects.serviceForm.hints.environmentPrefix') }} <span class="mono" dir="ltr">KEY=VALUE</span> {{ t('projects.serviceForm.hints.environmentSuffix') }}</p>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.labels') }}</label>
            <textarea v-model="form.labels" class="textarea mono" dir="ltr" rows="6" placeholder="traefik.enable=true" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.volumes') }}</label>
            <textarea v-model="form.volumes" class="textarea mono" dir="ltr" rows="5" placeholder="./data:/var/lib/data&#10;cache:/cache:ro" />
            <p class="field-hint">{{ t('projects.serviceForm.hints.volumesPrefix') }} <span class="mono" dir="ltr">source:target[:ro]</span>{{ t('projects.serviceForm.hints.volumesSuffix') }}</p>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.envFiles') }}</label>
            <textarea v-model="form.envFile" class="textarea mono" dir="ltr" rows="3" placeholder=".env&#10;.env.local" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.tmpfs') }}</label>
            <textarea v-model="form.tmpfs" class="textarea mono" dir="ltr" rows="3" placeholder="/run&#10;/tmp:size=64m" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.volumesFrom') }}</label>
            <textarea v-model="form.volumesFrom" class="textarea mono" dir="ltr" rows="3" placeholder="data-container:ro" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.annotations') }}</label>
            <textarea v-model="form.annotations" class="textarea mono" dir="ltr" rows="3" placeholder="com.example.owner=team-a" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.profiles') }}</label>
            <textarea v-model="form.profiles" class="textarea mono" dir="ltr" rows="3" placeholder="debug&#10;tools" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.secrets') }}</label>
            <textarea v-model="form.secrets" class="textarea mono" dir="ltr" rows="2" placeholder="db_password" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.configs') }}</label>
            <textarea v-model="form.configs" class="textarea mono" dir="ltr" rows="2" placeholder="nginx_config" />
          </div>
        </section>
      </div>

      <!-- Health & deploy -->
      <div v-else-if="activeTab === 'health'" class="space-y-4">
        <section class="glass-inset grid grid-cols-1 gap-3 p-4 md:grid-cols-4">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500 md:col-span-4">{{ t('projects.serviceForm.sections.healthcheck') }}</p>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.testKind') }}</label>
            <select v-model="form.healthTestKind" class="input">
              <option value="CMD-SHELL">CMD-SHELL</option>
              <option value="CMD">{{ t('projects.serviceForm.options.cmdExec') }}</option>
              <option value="NONE">{{ t('projects.serviceForm.options.noneDisabled') }}</option>
            </select>
          </div>
          <div class="md:col-span-3">
            <label class="label">{{ t('projects.serviceForm.fields.healthCommand') }}</label>
            <input
              v-model="form.healthTest"
              class="input mono" dir="ltr"
              :disabled="form.healthTestKind === 'NONE' || form.healthDisable"
              placeholder="curl -f http://localhost/ || exit 1"
            />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.interval') }}</label>
            <input v-model="form.healthInterval" class="input mono" dir="ltr" placeholder="30s" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.timeout') }}</label>
            <input v-model="form.healthTimeout" class="input mono" dir="ltr" placeholder="10s" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.retries') }}</label>
            <input v-model="form.healthRetries" class="input mono" dir="ltr" type="number" min="0" placeholder="3" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.startPeriod') }}</label>
            <input v-model="form.healthStartPeriod" class="input mono" dir="ltr" placeholder="5s" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.startInterval') }}</label>
            <input v-model="form.healthStartInterval" class="input mono" dir="ltr" placeholder="2s" />
          </div>
          <label class="flex cursor-pointer items-center gap-2 self-end pb-2 text-[12.5px] text-slate-200">
            <input v-model="form.healthDisable" type="checkbox" class="checkbox" />
            {{ t('projects.serviceForm.health.disable') }}
          </label>
        </section>

        <section class="glass-inset grid grid-cols-1 gap-3 p-4 md:grid-cols-4">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500 md:col-span-4">{{ t('projects.serviceForm.sections.deploy') }}</p>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.mode') }}</label>
            <select v-model="form.deployMode" class="input">
              <option value="">{{ t('projects.serviceForm.options.unset') }}</option>
              <option value="replicated">replicated</option>
              <option value="global">global</option>
            </select>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.replicas') }}</label>
            <input v-model="form.replicas" class="input mono" dir="ltr" type="number" min="0" placeholder="1" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.cpusLimit') }}</label>
            <input v-model="form.cpusLimit" class="input mono" dir="ltr" placeholder="0.50" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.memoryLimit') }}</label>
            <input v-model="form.memoryLimit" class="input mono" dir="ltr" placeholder="512M" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.cpusReservation') }}</label>
            <input v-model="form.cpusReservation" class="input mono" dir="ltr" placeholder="0.25" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.memoryReservation') }}</label>
            <input v-model="form.memoryReservation" class="input mono" dir="ltr" placeholder="256M" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.restartCondition') }}</label>
            <select v-model="form.restartCondition" class="input">
              <option value="">{{ t('projects.serviceForm.options.unset') }}</option>
              <option value="none">none</option>
              <option value="on-failure">on-failure</option>
              <option value="any">any</option>
            </select>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.restartDelay') }}</label>
            <input v-model="form.restartDelay" class="input mono" dir="ltr" placeholder="5s" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.maxAttempts') }}</label>
            <input v-model="form.restartMaxAttempts" class="input mono" dir="ltr" type="number" min="0" placeholder="3" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.restartWindow') }}</label>
            <input v-model="form.restartWindow" class="input mono" dir="ltr" placeholder="120s" />
          </div>
        </section>
      </div>

      <!-- Runtime & security -->
      <div v-else-if="activeTab === 'runtime'" class="space-y-4">
        <section class="grid grid-cols-1 gap-3 md:grid-cols-3">
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.stopGracePeriod') }}</label>
            <input v-model="form.stopGracePeriod" class="input mono" dir="ltr" placeholder="30s" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.shmSize') }}</label>
            <input v-model="form.shmSize" class="input mono" dir="ltr" placeholder="64m" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.oomScoreAdj') }}</label>
            <input v-model="form.oomScoreAdj" class="input mono" dir="ltr" placeholder="0" />
          </div>
        </section>

        <section class="glass-inset grid grid-cols-1 gap-3 p-4 md:grid-cols-4">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500 md:col-span-4">{{ t('projects.serviceForm.sections.legacyLimits') }}</p>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.cpus') }}</label>
            <input v-model="form.cpus" class="input mono" dir="ltr" placeholder="1.0" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.memoryLimit') }}</label>
            <input v-model="form.memLimit" class="input mono" dir="ltr" placeholder="512m" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.memoryReservation') }}</label>
            <input v-model="form.memReservation" class="input mono" dir="ltr" placeholder="256m" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.memswapLimit') }}</label>
            <input v-model="form.memswapLimit" class="input mono" dir="ltr" placeholder="1g" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.cpuShares') }}</label>
            <input v-model="form.cpuShares" class="input mono" dir="ltr" placeholder="1024" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.cpuQuota') }}</label>
            <input v-model="form.cpuQuota" class="input mono" dir="ltr" placeholder="50000" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.cpuset') }}</label>
            <input v-model="form.cpuset" class="input mono" dir="ltr" placeholder="0-1" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.pidsLimit') }}</label>
            <input v-model="form.pidsLimit" class="input mono" dir="ltr" placeholder="256" />
          </div>
        </section>

        <section class="glass-inset grid grid-cols-1 gap-3 p-4 md:grid-cols-2">
          <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500 md:col-span-2">{{ t('projects.serviceForm.sections.logging') }}</p>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.logDriver') }}</label>
            <input v-model="form.logDriver" class="input mono" dir="ltr" placeholder="json-file" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.logOptions') }}</label>
            <textarea v-model="form.logOptions" class="textarea mono" dir="ltr" rows="2" placeholder="max-size=10m&#10;max-file=3" />
          </div>
        </section>

        <section class="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.capAdd') }}</label>
            <textarea v-model="form.capAdd" class="textarea mono" dir="ltr" rows="2" placeholder="NET_ADMIN" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.capDrop') }}</label>
            <textarea v-model="form.capDrop" class="textarea mono" dir="ltr" rows="2" placeholder="ALL" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.securityOpt') }}</label>
            <textarea v-model="form.securityOpt" class="textarea mono" dir="ltr" rows="2" placeholder="no-new-privileges:true" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.sysctls') }}</label>
            <textarea v-model="form.sysctls" class="textarea mono" dir="ltr" rows="2" placeholder="net.core.somaxconn=1024" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.devices') }}</label>
            <textarea v-model="form.devices" class="textarea mono" dir="ltr" rows="2" placeholder="/dev/ttyUSB0:/dev/ttyUSB0" />
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.ulimits') }}</label>
            <textarea v-model="form.ulimits" class="textarea mono" dir="ltr" rows="2" placeholder="nofile=1024:2048" />
            <p class="field-hint">{{ t('projects.serviceForm.hints.ulimitsPrefix') }} <span class="mono" dir="ltr">name=soft:hard</span> {{ t('projects.serviceForm.hints.ulimitsOr') }} <span class="mono" dir="ltr">name=value</span>.</p>
          </div>
          <div>
            <label class="label">{{ t('projects.serviceForm.fields.groupAdd') }}</label>
            <textarea v-model="form.groupAdd" class="textarea mono" dir="ltr" rows="2" placeholder="audio&#10;video" />
          </div>
        </section>
      </div>

      <!-- Advanced YAML -->
      <div v-else class="space-y-3">
        <div class="glass-inset px-4 py-3 text-[12px] leading-relaxed text-slate-400">
          {{ t('projects.serviceForm.advanced.intro') }}
          <span class="mono text-slate-300" dir="ltr">extends</span>,
          <span class="mono text-slate-300" dir="ltr">credential_spec</span>
          {{ t('projects.serviceForm.advanced.or') }}
          <span class="mono text-slate-300" dir="ltr">storage_opt</span>{{ t('projects.serviceForm.advanced.afterExamples') }}
        </div>
        <textarea
          v-model="form.extraYaml"
          class="textarea mono" dir="ltr"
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
      <button class="btn" type="button" :disabled="saving" @click="requestClose">{{ t('common.actions.cancel') }}</button>
      <button class="btn btn-primary" type="button" :disabled="saving" @click="save">
        <MdiIcon :path="mdiContentSave" :size="16" />
        {{ saving ? t('common.unsaved.saving') : serviceName ? t('projects.serviceForm.saveService') : t('projects.serviceForm.addService') }}
      </button>
    </template>
  </BaseModal>
</template>

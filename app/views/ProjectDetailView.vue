<script setup lang="ts">
/**
 * @file Project deployment workspace: overview, compose editor, env files, history and settings.
 *
 * Drives the full project lifecycle: env file selection, deploy option flags,
 * whole-project deploys and per-service deploys with live streamed logs, live
 * compose status polling, lifecycle controls (start/stop/restart/recreate/scale/
 * remove/pull), compose-level actions (up/down/restart) and follow logs. Each
 * operation streams through the shared log modal and refreshes status and
 * history when it finishes.
 *
 * @module views/ProjectDetailView
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-31T07:42:00Z
 *
 * @changelog
 *   - 2026-12-31T07:42:00Z | by AI Agent | Routed workspace sub-tab changes through an unsaved-changes prompt and bypassed the leave guard after project deletion
 *   - 2026-12-31T07:02:00Z | by AI Agent | Added Files workspace tab hosting the project working directory browser
 *   - 2026-12-31T00:28:55Z | by Eng.Adel Agent | Added Edit service action on overview service cards wired to the compose service form modal
 *   - 2026-12-30T22:32:46Z | by Eng.Adel Agent | Guarded live compose status polling against overlapping requests when a host probe is slow
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created project workspace with deploy controls, service lifecycle actions, live status, monitoring and log streaming
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  mdiAlertCircle,
  mdiArrowLeft,
  mdiCloudUploadOutline,
  mdiCogOutline,
  mdiConsole,
  mdiCubeOutline,
  mdiDeleteOutline,
  mdiDownload,
  mdiFileCodeOutline,
  mdiFileTreeOutline,
  mdiFolderOutline,
  mdiHistory,
  mdiLayersOutline,
  mdiPencil,
  mdiRefresh,
  mdiRestart,
  mdiRocketLaunchOutline,
  mdiScaleBalance,
  mdiServerNetwork,
  mdiStop,
  mdiTagOutline,
  mdiTune,
} from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import LogModal from '@/components/ui/LogModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import StatusPill from '@/components/ui/StatusPill.vue'
import ComposeEditorPanel from '@/components/projects/ComposeEditorPanel.vue'
import DeployHistoryPanel from '@/components/projects/DeployHistoryPanel.vue'
import EnvFilesPanel from '@/components/projects/EnvFilesPanel.vue'
import FilesPanel from '@/components/projects/FilesPanel.vue'
import ProjectSettingsPanel from '@/components/projects/ProjectSettingsPanel.vue'
import ServiceFormModal from '@/components/projects/ServiceFormModal.vue'
import ProjectFormModal from '@/components/ProjectFormModal.vue'
import { useOperation } from '@/composables/useOperation'
import * as api from '@/lib/api'
import { actionLabel, formatDuration, normalizeComposeRows, timeAgo } from '@/lib/format'
import type { ComposeService, DeployOptions, Deployment, LiveService, Project, ProjectStatus } from '@/lib/types'
import { useAppStore } from '@/stores/app'
import { useUnsavedGuardStore } from '@/stores/guards'
import { useUiStore } from '@/stores/ui'
import { useWorkspaceStore } from '@/stores/workspace'

/** Workspace sub-tab keys available on a project page. */
type ProjectTab = 'overview' | 'compose' | 'env' | 'files' | 'history' | 'settings'

const route = useRoute()
const router = useRouter()
const app = useAppStore()
const ui = useUiStore()
const workspace = useWorkspaceStore()
const guards = useUnsavedGuardStore()
const op = useOperation()

/** Project id from the route. */
const projectId = computed(() => String(route.params.id ?? ''))
/** Loaded project. */
const project = ref<Project | null>(null)
/** Whether the initial project load is running. */
const loading = ref(true)
/** Error from loading the project. */
const loadError = ref('')
/** Active workspace tab. */
const tab = ref<ProjectTab>('overview')
/** Counter bumped after operations to refresh deployment history. */
const historyKey = ref(0)
/** Env file ids selected for the next operation. */
const selectedEnvIds = ref<string[]>([])
/** Live compose status. */
const status = ref<ProjectStatus | null>(null)
/** Whether live status is being fetched. */
const statusLoading = ref(false)
/** Deploy option flags. */
const options = reactive({
  build: false,
  pull: false,
  forceRecreate: false,
  removeOrphans: true,
})
/** Remove volumes when taking the project down. */
const removeVolumes = ref(false)
/** Whether the project edit modal is open. */
const editOpen = ref(false)
/** Whether the scale modal is open. */
const scaleOpen = ref(false)
/** Service targeted by the scale modal. */
const scaleService = ref('')
/** Desired replica count in the scale modal. */
const scaleValue = ref(2)
/** Whether the service edit modal is open. */
const serviceEditOpen = ref(false)
/** Service key being edited in the service modal. */
const serviceEditName = ref<string | null>(null)

let statusTimer: number | undefined
/** True while a background compose status poll is still in flight. */
let statusPollBusy = false

/** Workspace tabs for a project. */
const tabs = [
  { key: 'overview', label: 'Deploy & services', icon: mdiRocketLaunchOutline },
  { key: 'compose', label: 'Compose YAML', icon: mdiFileCodeOutline },
  { key: 'env', label: 'Env files', icon: mdiFolderOutline },
  { key: 'files', label: 'Files', icon: mdiFileTreeOutline },
  { key: 'history', label: 'History', icon: mdiHistory },
  { key: 'settings', label: 'Settings', icon: mdiCogOutline },
] as const

/** Host that receives this project's deployments. */
const host = computed(() => (project.value ? app.hostMap[project.value.hostId] ?? null : null))
/** Whether an operation is currently streaming. */
const busy = computed(() => op.running.value)
/** Last deployment summary. */
const lastDeploy = computed(() => project.value?.lastDeployment ?? null)

/** Live status rows grouped by service name. */
const liveByService = computed<Record<string, LiveService>>(() => {
  const map: Record<string, LiveService> = {}
  for (const row of normalizeComposeRows(status.value?.services ?? [])) {
    const key = row.service || row.name
    const existing = map[key]
    if (!existing || (row.state.includes('running') && !existing.state.includes('running'))) {
      map[key] = row
    }
  }
  return map
})

/** Env files currently selected, in project order. */
const selectedEnvs = computed(() => (project.value?.envFiles ?? []).filter((f) => selectedEnvIds.value.includes(f.id)))

/** Message shown when live status cannot be read yet. */
const statusHint = computed(() => {
  if (!status.value || status.value.ok) return ''
  const err = status.value.error ?? ''
  if (/no configuration file|not found|no such file|does not exist/i.test(err)) {
    return 'Compose files have not been synced to the host yet. Deploy the project once to create them.'
  }
  return err
})

/**
 * Returns the live status row for a compose service.
 *
 * @param {string} name - Service name.
 * @returns {LiveService | undefined} Live row when present.
 */
function liveOf(name: string): LiveService | undefined {
  return liveByService.value[name]
}

/**
 * Loads the project from the backend and synchronizes local state.
 *
 * @param {boolean} silent - Keep current content visible while refreshing.
 * @returns {Promise<void>} Resolves when loaded.
 */
async function loadProject(silent = false): Promise<void> {
  if (!silent) loading.value = true
  loadError.value = ''
  try {
    const fresh = await api.getProject(projectId.value)
    project.value = fresh
    selectedEnvIds.value = [...fresh.selectedEnvIds]
    if (!silent) {
      app.loadProjects().catch(() => undefined)
    }
    workspace.open({
      path: route.path,
      title: fresh.name,
      icon: mdiRocketLaunchOutline,
      closable: true,
    })
  } catch (e: unknown) {
    loadError.value = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}

/**
 * Fetches live compose service status.
 *
 * @param {boolean} sync - When true, syncs compose/env files to the host first.
 * @param {boolean} silent - Avoid showing the loading flag for background polls.
 * @returns {Promise<void>} Resolves when status is updated.
 */
async function loadStatus(sync = false, silent = false): Promise<void> {
  if (!project.value || !project.value.selectedEnvIds) return
  if (!silent) statusLoading.value = true
  try {
    const result = await api.getProjectStatus(projectId.value, selectedEnvIds.value, sync)
    status.value = result
  } catch (e: unknown) {
    status.value = {
      ok: false,
      services: [],
      error: typeof e === 'string' ? e : e instanceof Error ? e.message : String(e),
    }
  } finally {
    statusLoading.value = false
  }
}

/**
 * Persists the selected env file ids so they survive reloads.
 *
 * @returns {Promise<void>} Resolves when saved.
 */
async function persistSelection(): Promise<void> {
  const p = project.value
  if (!p) return
  try {
    const saved = await api.updateProject(p.id, {
      name: p.name,
      description: p.description,
      hostId: p.hostId,
      workDir: p.workDir,
      composeFilename: p.composeFilename,
      composeYaml: p.composeYaml,
      selectedEnvIds: selectedEnvIds.value,
    })
    project.value = saved
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
}

/**
 * Toggles an env file in the selection used for upcoming operations.
 *
 * @param {string} id - Env file id.
 * @returns {Promise<void>} Resolves when persisted.
 */
async function toggleEnv(id: string): Promise<void> {
  if (op.running.value) return
  const set = new Set(selectedEnvIds.value)
  if (set.has(id)) set.delete(id)
  else set.add(id)
  selectedEnvIds.value = [...set]
  await persistSelection()
  void loadStatus(false, true)
}

/**
 * Finalizes an operation: notifies, refreshes project, status and history.
 *
 * @private
 * @param {Deployment | undefined} dep - Finished deployment record.
 * @returns {Promise<void>} Resolves when state is refreshed.
 */
async function finishOperation(dep: Deployment | undefined): Promise<void> {
  if (!dep) {
    await loadStatus(false, true)
    return
  }
  if (dep.status === 'success') {
    ui.toast(`${actionLabel(dep.action)}${dep.service ? ` (${dep.service})` : ''} succeeded`, 'success')
  } else if (dep.status === 'cancelled') {
    ui.toast(`${actionLabel(dep.action)} cancelled`, 'info')
  } else {
    ui.toast(`${actionLabel(dep.action)} failed — open history for the log`, 'error')
  }
  await loadProject(true)
  await loadStatus(false, true)
  historyKey.value += 1
}

/**
 * Deploys the whole project with the selected env files and options.
 *
 * @returns {Promise<void>} Resolves when the deploy finishes.
 */
async function deployAll(): Promise<void> {
  if (op.running.value || !project.value) return
  await op.run(
    `Deploy · ${project.value.name}`,
    `docker compose up -d · ${selectedEnvs.value.map((e) => e.name).join(', ') || 'no env file'}`,
    (opId, onChunk) =>
      api.deployProject({
        projectId: projectId.value,
        service: null,
        envFileIds: selectedEnvIds.value,
        options: { ...options, noDeps: false },
        opId,
        onChunk,
      }),
    finishOperation,
  )
}

/**
 * Deploys a single service without touching the rest of the stack.
 *
 * @param {ComposeService} svc - Service to deploy.
 * @param {boolean} build - Whether to force a rebuild.
 * @returns {Promise<void>} Resolves when the deploy finishes.
 */
async function deployService(svc: ComposeService, build = false): Promise<void> {
  if (op.running.value || !project.value) return
  await op.run(
    `Deploy service · ${svc.name}`,
    `docker compose up -d${build || options.build ? ' --build' : ''} ${svc.name}`,
    (opId, onChunk) =>
      api.deployProject({
        projectId: projectId.value,
        service: svc.name,
        envFileIds: selectedEnvIds.value,
        options: { ...options, build: build || options.build, noDeps: false },
        opId,
        onChunk,
      }),
    finishOperation,
  )
}

/**
 * Runs a lifecycle compose action for the project or a single service.
 *
 * @param {string} action - Compose action key.
 * @param {string | null} service - Optional target service.
 * @param {DeployOptions} [extra] - Additional options for this action.
 * @returns {Promise<void>} Resolves when the action finishes.
 */
async function runCompose(action: string, service: string | null, extra: DeployOptions = {}): Promise<void> {
  if (op.running.value || !project.value) return
  if (action === 'down') {
    const ok = await ui.confirm({
      title: `Take “${project.value.name}” down?`,
      message: removeVolumes.value
        ? 'All containers and networks are removed AND named volumes declared in the compose file are deleted.'
        : 'All containers and the default network are stopped and removed. Named volumes are kept.',
      confirmLabel: 'Compose down',
    })
    if (!ok) return
  }
  if (action === 'remove-service' && service) {
    const ok = await ui.confirm({
      title: `Remove service container “${service}”?`,
      message: 'Its container is stopped and removed. The service stays in the compose file and can be redeployed at any time.',
      confirmLabel: 'Remove service',
    })
    if (!ok) return
  }
  const merged: DeployOptions = { ...options, removeVolumes: removeVolumes.value, ...extra }
  if (action === 'deploy' || action === 'deploy-service') {
    merged.noDeps = false
  }
  const label = actionLabel(action)
  const target = service ? ` · ${service}` : ''
  await op.run(
    `${label}${target}`,
    `docker compose ${action}${service ? ` ${service}` : ''}`,
    (opId, onChunk) =>
      api.composeAction({
        projectId: projectId.value,
        action,
        service,
        envFileIds: selectedEnvIds.value,
        options: merged,
        opId,
        onChunk,
      }),
    finishOperation,
  )
}

/**
 * Opens the scale dialog for a service with its current replica count.
 *
 * @param {string} name - Service name.
 * @returns {void}
 */
function openScale(name: string): void {
  scaleService.value = name
  scaleValue.value = 2
  scaleOpen.value = true
}

/**
 * Applies the replica count from the scale dialog.
 *
 * @returns {Promise<void>} Resolves when the scale operation finishes.
 */
async function applyScale(): Promise<void> {
  const replicas = Math.round(Number(scaleValue.value))
  if (!Number.isFinite(replicas) || replicas < 1 || replicas > 100) {
    ui.toast('Replica count must be between 1 and 100', 'error')
    return
  }
  scaleOpen.value = false
  await runCompose('scale', scaleService.value, { scale: replicas })
}

/**
 * Follows logs for a compose service in the log modal.
 *
 * @param {string} service - Service name.
 * @returns {Promise<void>} Resolves when the stream ends or is cancelled.
 */
async function followLogs(service: string): Promise<void> {
  if (op.running.value) return
  await op.run(
    `Logs · ${service}`,
    'docker compose logs --follow --timestamps',
    (opId, onChunk) =>
      api.serviceLogs({
        projectId: projectId.value,
        service,
        tail: app.settings.logLines,
        envFileIds: selectedEnvIds.value,
        opId,
        onChunk,
      }),
  )
}

/**
 * Replaces the project after a child panel saved changes.
 *
 * @param {Project} fresh - Updated project record.
 * @returns {void}
 */
function onProjectUpdated(fresh: Project): void {
  project.value = fresh
  workspace.updateTab(route.path, fresh.name)
  app.loadProjects().catch(() => undefined)
  if (tab.value === 'compose' || tab.value === 'env') {
    void loadStatus(true, true)
  }
}

/**
 * Opens the compose service form modal for an existing service.
 *
 * @param {string} name - Compose service key.
 * @returns {void}
 */
function openServiceEdit(name: string): void {
  serviceEditName.value = name
  serviceEditOpen.value = true
}

/**
 * Closes the compose service edit modal.
 *
 * @returns {void}
 */
function closeServiceEdit(): void {
  serviceEditOpen.value = false
  serviceEditName.value = null
}

/**
 * Handles a compose service saved from the overview modal.
 *
 * @param {Project} fresh - Updated project record.
 * @returns {void}
 */
function onServiceSaved(fresh: Project): void {
  onProjectUpdated(fresh)
}

/**
 * Handles the edit modal saving project metadata.
 *
 * @param {Project} fresh - Updated project record.
 * @returns {void}
 */
function onProjectEdited(fresh: Project): void {
  project.value = fresh
  workspace.updateTab(route.path, fresh.name)
  app.loadProjects().catch(() => undefined)
  void loadStatus(false, true)
}

/**
 * Switches the project workspace sub-tab, prompting when an editor is dirty.
 *
 * Leaving a tab unmounts its panel, so the unsaved-guard store is asked first;
 * "Save & go" saves every dirty editor before the tab changes and "Stay" keeps
 * the current tab and its drafts intact.
 *
 * @param {ProjectTab} key - Target sub-tab key.
 * @returns {Promise<void>} Resolves after the switch or cancelled prompt.
 */
async function selectTab(key: ProjectTab): Promise<void> {
  if (tab.value === key) return
  const ok = await guards.confirmLeave()
  if (!ok) return
  tab.value = key
}

/**
 * Navigates back to the projects list.
 *
 * @returns {Promise<void>} Resolves after navigation.
 */
async function goBack(): Promise<void> {
  await router.push('/projects')
}

/**
 * Handles project deletion by closing the tab and returning to the list.
 *
 * The deleted project's drafts can no longer be saved, so the next navigation
 * skips the unsaved-changes prompt.
 *
 * @returns {Promise<void>} Resolves after navigation.
 */
async function onDeleted(): Promise<void> {
  app.loadProjects().catch(() => undefined)
  guards.allowNextNavigation()
  await workspace.close(route.path, router)
  await router.push('/projects')
}

onMounted(async () => {
  await loadProject()
  if (project.value) {
    void loadStatus(true)
  }
  statusTimer = window.setInterval(() => {
    if (document.visibilityState !== 'visible' || op.running.value || statusPollBusy) return
    if (tab.value !== 'overview' || !project.value) return
    const hostSummary = app.summaries[project.value.hostId]
    if (hostSummary && !hostSummary.online) return
    statusPollBusy = true
    void loadStatus(false, true).finally(() => {
      statusPollBusy = false
    })
  }, Math.max(3000, app.settings.pollInterval))
})

onBeforeUnmount(() => {
  if (statusTimer !== undefined) window.clearInterval(statusTimer)
})

watch(tab, (value) => {
  if (value === 'overview') void loadStatus(false, true)
  if (value === 'history') historyKey.value += 1
})
</script>

<template>
  <div class="fade-up space-y-4 pb-2">
    <!-- Loading -->
    <section v-if="loading && !project" class="glass flex items-center justify-center gap-2 py-20 text-sm text-slate-400">
      <MdiIcon :path="mdiRefresh" :size="18" class="spin" />
      Loading project…
    </section>

    <!-- Not found / error -->
    <section v-else-if="!project" class="glass flex flex-col items-center gap-3 px-6 py-16 text-center">
      <div class="glass-soft flex h-14 w-14 items-center justify-center text-slate-400">
        <MdiIcon :path="mdiLayersOutline" :size="28" />
      </div>
      <h2 class="text-lg font-bold text-white">Project unavailable</h2>
      <p class="max-w-md text-sm text-slate-400">{{ loadError || 'This project may have been deleted.' }}</p>
      <button class="btn btn-primary" type="button" @click="goBack">
        <MdiIcon :path="mdiArrowLeft" :size="16" />
        Back to projects
      </button>
    </section>

    <template v-else>
      <!-- Header -->
      <section class="glass flex flex-wrap items-center gap-4 p-5">
        <button class="btn btn-ghost btn-icon" type="button" title="Back to projects" @click="goBack">
          <MdiIcon :path="mdiArrowLeft" :size="20" />
        </button>
        <div
          class="accent-grad flex h-12 w-12 flex-none items-center justify-center rounded-2xl text-slate-950"
          style="box-shadow: 0 12px 30px -12px var(--accent)"
        >
          <MdiIcon :path="mdiRocketLaunchOutline" :size="25" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <h1 class="truncate text-xl font-extrabold tracking-tight text-white">{{ project.name }}</h1>
            <span class="pill pill-accent">
              <MdiIcon :path="mdiTagOutline" :size="11" />
              {{ project.slug }}
            </span>
            <StatusPill
              v-if="lastDeploy"
              :state="lastDeploy.status"
              :label="`${actionLabel(lastDeploy.action)} ${lastDeploy.status} · ${timeAgo(lastDeploy.startedAt)}`"
            />
            <span v-else class="pill">Never deployed</span>
          </div>
          <p class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[12px] text-slate-400">
            <span class="truncate">{{ project.description || 'No description' }}</span>
            <span class="text-slate-600">·</span>
            <span class="truncate">
              Host:
              <button
                class="accent-text font-semibold hover:underline"
                type="button"
                @click="router.push(`/hosts/${project.hostId}`)"
              >
                {{ host?.name ?? 'Unknown host' }}
              </button>
              <span class="mono text-slate-500"> ({{ host?.kind === 'local' ? 'local' : 'SSH' }})</span>
            </span>
          </p>
        </div>
        <button class="btn" type="button" @click="editOpen = true">
          <MdiIcon :path="mdiPencil" :size="16" />
          Edit
        </button>
        <button class="btn" type="button" :disabled="statusLoading" @click="loadStatus(true)">
          <MdiIcon :path="mdiRefresh" :size="16" :class="{ spin: statusLoading }" />
          Refresh status
        </button>
        <button class="btn btn-primary" type="button" :disabled="busy" @click="deployAll">
          <MdiIcon :path="mdiCloudUploadOutline" :size="17" />
          Deploy project
        </button>
      </section>

      <!-- Tabs -->
      <nav class="glass-soft no-scrollbar flex items-center gap-1.5 overflow-x-auto p-1.5">
        <button
          v-for="item in tabs"
          :key="item.key"
          class="subtab"
          :class="{ 'subtab-active': tab === item.key }"
          type="button"
          @click="selectTab(item.key)"
        >
          <MdiIcon :path="item.icon" :size="16" class="subtab-icon" />
          {{ item.label }}
          <span
            v-if="item.key === 'overview' && project.services.length"
            class="rounded-full bg-white/8 px-1.5 py-0.5 text-[10px] font-bold text-slate-400"
          >
            {{ project.services.length }}
          </span>
        </button>
      </nav>

      <!-- OVERVIEW -->
      <div v-if="tab === 'overview'" class="space-y-4">
        <!-- Deploy controls -->
        <section class="glass-soft grid grid-cols-1 gap-4 p-4 xl:grid-cols-[1fr_280px]">
          <div class="space-y-4">
            <div>
              <p class="label">Environment files for this operation</p>
              <div v-if="project.envFiles.length" class="flex flex-wrap gap-1.5">
                <button
                  v-for="file in project.envFiles"
                  :key="file.id"
                  class="chip"
                  :class="{ 'chip-active': selectedEnvIds.includes(file.id) }"
                  type="button"
                  :disabled="busy"
                  @click="toggleEnv(file.id)"
                >
                  <MdiIcon :path="selectedEnvIds.includes(file.id) ? mdiTagOutline : mdiFolderOutline" :size="13" />
                  {{ file.name }}
                </button>
              </div>
              <p v-else class="text-xs text-slate-500">
                No env files yet —
                <button class="accent-text font-semibold hover:underline" type="button" @click="selectTab('env')">create one</button>
                to inject variables into compose.
              </p>
              <p class="field-hint">Selected files are written next to the compose file and passed with --env-file in order.</p>
            </div>

            <div>
              <p class="label">Deploy options</p>
              <div class="flex flex-wrap gap-x-4 gap-y-2">
                <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
                  <input v-model="options.build" type="checkbox" class="checkbox" />
                  Build images <span class="text-slate-500">(--build)</span>
                </label>
                <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
                  <input v-model="options.pull" type="checkbox" class="checkbox" />
                  Pull latest images <span class="text-slate-500">(--pull always)</span>
                </label>
                <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
                  <input v-model="options.forceRecreate" type="checkbox" class="checkbox" />
                  Force recreate
                </label>
                <label class="flex cursor-pointer items-center gap-2 text-[12.5px] text-slate-200">
                  <input v-model="options.removeOrphans" type="checkbox" class="checkbox" />
                  Remove orphans
                </label>
              </div>
            </div>

            <div class="flex flex-wrap items-center gap-2 border-t border-white/[0.07] pt-3">
              <span class="mr-1 text-[11px] font-bold uppercase tracking-wider text-slate-500">Project actions</span>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('start', null)">
                <MdiIcon :path="mdiRocketLaunchOutline" :size="14" />
                Start all
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('restart', null)">
                <MdiIcon :path="mdiRestart" :size="14" />
                Restart all
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('stop', null)">
                <MdiIcon :path="mdiStop" :size="14" />
                Stop all
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('pull', null)">
                <MdiIcon :path="mdiDownload" :size="14" />
                Pull all
              </button>
              <label class="ml-1 flex cursor-pointer items-center gap-1.5 text-[11.5px] text-rose-200/80">
                <input v-model="removeVolumes" type="checkbox" class="checkbox" />
                with volumes
              </label>
              <button class="btn btn-danger btn-sm" type="button" :disabled="busy" @click="runCompose('down', null)">
                <MdiIcon :path="mdiStop" :size="14" />
                Compose down
              </button>
            </div>
          </div>

          <!-- Deploy call-to-action -->
          <div class="glass-inset flex flex-col justify-between gap-3 p-4">
            <div>
              <p class="text-[11px] font-bold uppercase tracking-wider text-slate-500">Latest deployment</p>
              <template v-if="lastDeploy">
                <p class="mt-1.5 flex flex-wrap items-center gap-2 text-sm font-bold text-white">
                  {{ actionLabel(lastDeploy.action) }}
                  <StatusPill :state="lastDeploy.status" />
                </p>
                <p class="mt-1 text-[11.5px] text-slate-400">
                  {{ timeAgo(lastDeploy.startedAt) }} · {{ formatDuration(lastDeploy.durationMs) }}
                  <span v-if="lastDeploy.service"> · {{ lastDeploy.service }}</span>
                </p>
                <p v-if="lastDeploy.error" class="mt-1 line-clamp-3 text-[11.5px] text-rose-300">{{ lastDeploy.error }}</p>
              </template>
              <p v-else class="mt-1.5 text-[12.5px] leading-relaxed text-slate-400">
                This project has not been deployed yet. Sync and start it on
                <span class="font-semibold text-slate-200">{{ host?.name ?? 'the target host' }}</span>.
              </p>
            </div>
            <button class="btn btn-primary w-full" type="button" :disabled="busy" @click="deployAll">
              <MdiIcon :path="mdiCloudUploadOutline" :size="17" />
              Deploy {{ selectedEnvs.length ? `with ${selectedEnvs.map((e) => e.name).join(', ')}` : 'project' }}
            </button>
            <p class="flex items-start gap-1.5 text-[11px] leading-snug text-slate-500">
              <MdiIcon :path="mdiServerNetwork" :size="13" class="mt-0.5 flex-none" />
              <span class="mono break-all">{{ project.workDir }}/{{ project.composeFilename }}</span>
            </p>
          </div>
        </section>

        <!-- Status hint -->
        <div
          v-if="statusHint"
          class="flex items-start gap-2.5 rounded-2xl border border-amber-400/25 bg-amber-400/10 px-4 py-3 text-[12.5px] text-amber-200"
        >
          <MdiIcon :path="mdiAlertCircle" :size="17" class="mt-0.5 flex-none" />
          <p class="min-w-0 break-words">{{ statusHint }}</p>
        </div>

        <!-- Services -->
        <section class="space-y-2.5">
          <div class="flex items-center justify-between px-1">
            <h2 class="text-sm font-bold text-white">Services</h2>
            <button class="text-[11.5px] font-semibold text-slate-400 transition hover:accent-text" type="button" @click="selectTab('compose')">
              Edit compose YAML
            </button>
          </div>

          <div v-if="project.services.length === 0" class="glass-soft flex flex-col items-center gap-2 px-6 py-10 text-center">
            <MdiIcon :path="mdiFileCodeOutline" :size="30" class="text-slate-500" />
            <p class="text-sm font-semibold text-slate-300">No services defined yet</p>
            <p class="max-w-md text-xs leading-relaxed text-slate-500">
              Add a top-level <span class="mono accent-text">services:</span> mapping in the compose file, then come back to deploy
              each service individually or all at once.
            </p>
            <button class="btn btn-primary btn-sm mt-1" type="button" @click="selectTab('compose')">
              <MdiIcon :path="mdiFileCodeOutline" :size="15" />
              Open compose editor
            </button>
          </div>

          <article
            v-for="svc in project.services"
            :key="svc.name"
            class="glass-soft flex flex-col gap-3 p-4"
          >
            <div class="flex flex-wrap items-start gap-3">
              <div class="flex h-10 w-10 flex-none items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-slate-200">
                <MdiIcon :path="mdiCubeOutline" :size="21" />
              </div>
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-2">
                  <h3 class="truncate text-[15px] font-bold text-white">{{ svc.name }}</h3>
                  <StatusPill
                    v-if="liveOf(svc.name)"
                    :state="liveOf(svc.name)?.state ?? 'unknown'"
                    :label="liveOf(svc.name)?.status || liveOf(svc.name)?.state"
                  />
                  <span v-else class="pill">not deployed</span>
                  <StatusPill
                    v-if="liveOf(svc.name)?.health"
                    :state="liveOf(svc.name)?.health ?? ''"
                    :label="liveOf(svc.name)?.health"
                    tone="accent"
                  />
                  <span v-if="svc.build" class="pill pill-warn pill-sm">build</span>
                </div>
                <p class="mono mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11.5px] text-slate-400">
                  <span v-if="svc.image" class="truncate">{{ svc.image }}</span>
                  <span v-if="liveOf(svc.name)?.name" class="text-slate-500">{{ liveOf(svc.name)?.name }}</span>
                </p>
                <div class="mt-2 flex flex-wrap items-center gap-1.5">
                  <span v-for="port in svc.ports" :key="port" class="chip chip-tag">
                    <MdiIcon :path="mdiServerNetwork" :size="12" />
                    {{ port }}
                  </span>
                  <span v-if="liveOf(svc.name)?.ports" class="chip chip-tag accent-text">
                    {{ liveOf(svc.name)?.ports }}
                  </span>
                  <span v-for="dep in svc.dependsOn" :key="dep" class="chip chip-tag">
                    depends on {{ dep }}
                  </span>
                </div>
              </div>
            </div>

            <div class="flex flex-wrap items-center gap-1.5 border-t border-white/[0.06] pt-3">
              <button class="btn btn-sm" type="button" :disabled="busy" @click="openServiceEdit(svc.name)">
                <MdiIcon :path="mdiPencil" :size="14" />
                Edit service
              </button>
              <button class="btn btn-primary btn-sm" type="button" :disabled="busy" @click="deployService(svc)">
                <MdiIcon :path="mdiCloudUploadOutline" :size="15" />
                Deploy service
              </button>
              <button v-if="svc.build" class="btn btn-sm" type="button" :disabled="busy" @click="deployService(svc, true)">
                <MdiIcon :path="mdiRestart" :size="14" />
                Build &amp; deploy
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('start', svc.name)">
                <MdiIcon :path="mdiRocketLaunchOutline" :size="14" />
                Start
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('stop', svc.name)">
                <MdiIcon :path="mdiStop" :size="14" />
                Stop
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('restart', svc.name)">
                <MdiIcon :path="mdiRestart" :size="14" />
                Restart
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('recreate', svc.name)">
                <MdiIcon :path="mdiTune" :size="14" />
                Recreate
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="runCompose('pull', svc.name)">
                <MdiIcon :path="mdiDownload" :size="14" />
                Pull
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="followLogs(svc.name)">
                <MdiIcon :path="mdiConsole" :size="14" />
                Follow logs
              </button>
              <button class="btn btn-sm" type="button" :disabled="busy" @click="openScale(svc.name)">
                <MdiIcon :path="mdiScaleBalance" :size="14" />
                Scale
              </button>
              <button
                class="btn btn-ghost btn-danger-ghost btn-sm ml-auto"
                type="button"
                :disabled="busy"
                @click="runCompose('remove-service', svc.name)"
              >
                <MdiIcon :path="mdiDeleteOutline" :size="14" />
                Remove service
              </button>
            </div>
          </article>
        </section>
      </div>

      <!-- COMPOSE -->
      <ComposeEditorPanel v-else-if="tab === 'compose'" :project="project" @saved="onProjectUpdated" />

      <!-- ENV FILES -->
      <EnvFilesPanel v-else-if="tab === 'env'" :project="project" @updated="onProjectUpdated" />

      <!-- FILES -->
      <FilesPanel v-else-if="tab === 'files'" :project="project" />

      <!-- HISTORY -->
      <DeployHistoryPanel v-else-if="tab === 'history'" :project-id="project.id" :refresh-key="historyKey" />

      <!-- SETTINGS -->
      <ProjectSettingsPanel
        v-else-if="tab === 'settings'"
        :project="project"
        @saved="onProjectEdited"
        @deleted="onDeleted"
      />

      <!-- Scale modal -->
      <BaseModal
        :open="scaleOpen"
        title="Scale service"
        :subtitle="`docker compose up -d --scale ${scaleService}=N`"
        :icon="mdiScaleBalance"
        width="max-w-md"
        @close="scaleOpen = false"
      >
        <div class="space-y-3">
          <p class="text-sm text-slate-300">
            Set how many containers should run for <span class="font-bold text-white">{{ scaleService }}</span>.
          </p>
          <div>
            <label class="label">Replicas</label>
            <input v-model.number="scaleValue" class="input mono" type="number" min="1" max="100" />
          </div>
          <p class="field-hint">Port publishing may conflict when scaling beyond one replica unless ports are omitted.</p>
        </div>
        <template #footer>
          <button class="btn" type="button" @click="scaleOpen = false">Cancel</button>
          <button class="btn btn-primary" type="button" @click="applyScale">Scale service</button>
        </template>
      </BaseModal>

      <ProjectFormModal :open="editOpen" :project="project" @close="editOpen = false" @saved="onProjectEdited" />

      <ServiceFormModal
        :open="serviceEditOpen"
        :project="project"
        :service-name="serviceEditName"
        @close="closeServiceEdit"
        @saved="onServiceSaved"
      />

      <LogModal
        :open="op.open.value"
        :title="op.title.value"
        :subtitle="op.subtitle.value"
        :chunks="op.chunks.value"
        :running="op.running.value"
        :error="op.error.value"
        @cancel="op.cancel"
        @close="op.close"
      />
    </template>
  </div>
</template>

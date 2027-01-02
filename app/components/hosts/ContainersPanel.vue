<script setup lang="ts">
/**
 * @file Host containers & stacks panel: containers grouped by compose stack plus standalone containers.
 *
 * Lists every container on a host grouped by its `com.docker.compose.project`
 * label; containers without a compose project are collected in one standalone
 * group. Each stack group merges live `docker compose ls` status and managed
 * stack records, exposes stack lifecycle actions (up/down/restart/stop/pull,
 * edit, delete, compose down for discovered stacks) streamed in a log modal,
 * and keeps per-container actions: filters, stats, lifecycle controls, an
 * interactive exec CLI console, follow logs and a JSON inspect viewer.
 *
 * @module components/hosts/ContainersPanel
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-02T11:50:00+03:00
 *
 * @changelog
 *   - 2027-01-02T11:50:00+03:00 | by AI Agent | Added a per-container networks action that opens connect and disconnect management
 *   - 2027-01-01T15:35:00Z | by AI Agent | Wired vue-i18n into the containers panel so labels, confirmations and toasts use hosts.containers catalog keys
 *   - 2027-01-01T11:25:00Z | by AI Agent | Required typing the stack name before deleting a managed stack record
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T22:32:46Z | by Eng.Adel Agent | Guarded container stats polling against overlap and skipped it while the host summary is offline
 *   - 2026-12-30T21:23:56Z | by Eng.Adel Agent | Added container exec CLI button and wired the exec console modal into the containers panel
 *   - 2026-12-30T21:05:00Z | by Eng.Adel Agent | Merged stacks management into containers panel and grouped containers by compose stack with a standalone group
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created containers panel with stats, filters, lifecycle actions, follow logs and inspect modal
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiChevronDown,
  mdiChevronRight,
  mdiCloudUploadOutline,
  mdiConsole,
  mdiConsoleLine,
  mdiCubeOutline,
  mdiDeleteOutline,
  mdiDownload,
  mdiInformation,
  mdiLanConnect,
  mdiLayersOutline,
  mdiMagnify,
  mdiPause,
  mdiPencil,
  mdiPlay,
  mdiPlayCircleOutline,
  mdiPlus,
  mdiRefresh,
  mdiRestart,
  mdiStop,
  mdiTrashCanOutline,
} from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import LogModal from '@/components/ui/LogModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import ContainerExecModal from '@/components/ContainerExecModal.vue'
import ContainerNetworksModal from '@/components/hosts/ContainerNetworksModal.vue'
import RunContainerModal from '@/components/RunContainerModal.vue'
import StackFormModal from '@/components/StackFormModal.vue'
import StatusPill from '@/components/ui/StatusPill.vue'
import { useOperation } from '@/composables/useOperation'
import * as api from '@/lib/api'
import { shortId, splitConfigFiles } from '@/lib/format'
import type { LogChunk, StackInfo } from '@/lib/types'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ hostId: string }>()

const app = useAppStore()
const ui = useUiStore()
const { t } = useI18n()
const logsOp = useOperation()
const stackOp = useOperation()

/** Normalized container row used for grouping and display. */
interface ContainerRow {
  /** Full container id. */
  id: string
  /** Container name without the leading slash. */
  name: string
  /** Image reference. */
  image: string
  /** Lowercase container state. */
  state: string
  /** Raw human readable status text. */
  status: string
  /** Published ports text. */
  ports: string
  /** Relative creation time. */
  created: string
  /** Command shown by docker ps. */
  command: string
  /** Health status reported by docker ps. */
  health: string
  /** `com.docker.compose.project` label value. */
  composeProject: string
  /** `com.docker.compose.service` label value. */
  composeService: string
  /** `com.docker.compose.project.config_files` label value. */
  composeConfigFiles: string
  /** `com.docker.compose.project.working_dir` label value. */
  composeWorkDir: string
}

/** Visual tone accepted by StatusPill. */
type PillTone = 'success' | 'warn' | 'danger' | 'muted'

/** A group of containers that belong to one compose stack or are standalone. */
interface ContainerGroup {
  /** Stable key for collapsing and rendering. */
  key: string
  /** Compose project name or empty string for the standalone group. */
  project: string
  /** Display title for the group header. */
  title: string
  /** Secondary description line under the title. */
  subtitle: string
  /** True when the matching stack record is managed by DeployDev. */
  managed: boolean
  /** Matching stack record from `listStacks`, when available. */
  stack: StackInfo | null
  /** First compose config file usable for `compose down`. */
  configFile: string
  /** Containers assigned to this group (after filtering). */
  containers: ContainerRow[]
  /** Running container count inside the group. */
  running: number
  /** Total container count inside the group. */
  total: number
  /** Aggregate state passed to StatusPill. */
  state: string
  /** Aggregate label passed to StatusPill. */
  stateLabel: string
  /** Aggregate tone passed to StatusPill. */
  tone: PillTone
  /** True for the standalone containers group. */
  standalone: boolean
}

/** Raw container rows. */
const rows = ref<Record<string, unknown>[]>([])
/** Stats keyed by container name. */
const stats = ref<Record<string, Record<string, unknown>>>({})
/** Managed and discovered compose stacks on this host. */
const stacks = ref<StackInfo[]>([])
/** Whether the initial load is running. */
const loading = ref(true)
/** Error message from the last load. */
const loadError = ref('')
/** Free text filter. */
const query = ref('')
/** State filter key. */
const stateFilter = ref('all')
/** Collapsed group keys. */
const collapsed = ref<Record<string, boolean>>({})
/** Container id currently running an action. */
const busyId = ref('')
/** Stack id or project name currently running a stack action. */
const busyStack = ref('')
/** Whether the run modal is open. */
const runOpen = ref(false)
/** Whether the stack form modal is open. */
const formOpen = ref(false)
/** Stack being edited, or null when creating. */
const editing = ref<StackInfo | null>(null)
/** Inspect modal visibility. */
const inspectOpen = ref(false)
/** Pretty printed inspect JSON. */
const inspectText = ref('')
/** Inspect modal title. */
const inspectTitle = ref('')
/** Whether the exec CLI console modal is open. */
const execOpen = ref(false)
/** Container id targeted by the exec console. */
const execContainerId = ref('')
/** Whether the container networks modal is open. */
const networksOpen = ref(false)
/** Container targeted by the networks modal. */
const networksTarget = ref<ContainerRow | null>(null)

let statsTimer: number | undefined
/** True while a container stats request is still in flight. */
let statsBusy = false

/**
 * Reads a string field from a raw Docker JSON row trying several key casings.
 *
 * @private
 * @param {Record<string, unknown>} row - Raw row.
 * @param {string[]} keys - Candidate keys.
 * @returns {string} First non-empty string value.
 */
function field(row: Record<string, unknown>, ...keys: string[]): string {
  for (const key of keys) {
    const value = row[key]
    if (value !== undefined && value !== null && value !== '') return String(value)
  }
  return ''
}

/**
 * Extracts one value from Docker's comma separated `Labels` text.
 *
 * Values may themselves contain commas (for example multiple compose config
 * files), so the match ends only at the next `key=` token.
 *
 * @private
 * @param {string} labels - Raw labels string from `docker ps`.
 * @param {string} key - Label key to read.
 * @returns {string} Trimmed label value or an empty string.
 */
function labelValue(labels: string, key: string): string {
  if (!labels) return ''
  const escaped = key.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const pattern = new RegExp(`(?:^|,)${escaped}=([\\s\\S]*?)(?=,[A-Za-z0-9_][A-Za-z0-9_.\\-/]*=|$)`)
  const match = pattern.exec(labels)
  return match ? match[1].trim() : ''
}

/**
 * Normalizes raw container rows into display-friendly objects with compose labels.
 *
 * @returns {ContainerRow[]} Normalized containers.
 */
const containers = computed<ContainerRow[]>(() =>
  rows.value.map((row) => {
    const labels = field(row, 'Labels')
    return {
      id: field(row, 'ID', 'Id'),
      name: field(row, 'Names', 'Name').replace(/^\//, ''),
      image: field(row, 'Image'),
      state: field(row, 'State').toLowerCase(),
      status: field(row, 'Status'),
      ports: field(row, 'Ports'),
      created: field(row, 'RunningFor', 'CreatedAt'),
      command: field(row, 'Command'),
      health: field(row, 'HealthStatus', 'Health').toLowerCase(),
      composeProject: labelValue(labels, 'com.docker.compose.project'),
      composeService: labelValue(labels, 'com.docker.compose.service'),
      composeConfigFiles: labelValue(labels, 'com.docker.compose.project.config_files'),
      composeWorkDir: labelValue(labels, 'com.docker.compose.project.working_dir'),
    }
  }),
)

/**
 * Computes aggregate status for a stack group from its containers.
 *
 * @private
 * @param {ContainerRow[]} list - Containers in the group.
 * @param {StackInfo | null} stack - Matching stack record.
 * @returns {{ state: string, label: string, tone: PillTone }} Aggregate status.
 */
function groupStatus(
  list: ContainerRow[],
  stack: StackInfo | null,
): { state: string; label: string; tone: PillTone } {
  if (list.length === 0) {
    const status = stack?.status || 'not deployed'
    const tone: PillTone = /running/i.test(status) ? 'success' : /exit|fail/i.test(status) ? 'danger' : 'muted'
    const label = stack?.status || t('hosts.containers.notDeployed')
    return { state: status, label, tone }
  }
  const running = list.filter((c) => c.state === 'running').length
  const paused = list.filter((c) => c.state === 'paused').length
  const unhealthy = list.some((c) => c.health === 'unhealthy' || c.state === 'unhealthy')
  if (running === list.length) {
    return unhealthy
      ? {
          state: 'unhealthy',
          label: t('hosts.containers.groupStatus.runningUnhealthy', { running, total: list.length }),
          tone: 'warn',
        }
      : {
          state: 'running',
          label: t('hosts.containers.groupStatus.running', { running, total: list.length }),
          tone: 'success',
        }
  }
  if (running > 0) {
    return {
      state: 'degraded',
      label: t('hosts.containers.groupStatus.running', { running, total: list.length }),
      tone: 'warn',
    }
  }
  if (paused > 0) {
    return {
      state: 'paused',
      label: t('hosts.containers.groupStatus.paused', { paused, total: list.length }),
      tone: 'warn',
    }
  }
  const first = list[0]?.state || 'stopped'
  const same = list.every((c) => c.state === first)
  return {
    state: first,
    label: same
      ? t('hosts.containers.groupStatus.sameState', { count: list.length, state: first })
      : t('hosts.containers.groupStatus.containers', { count: list.length }),
    tone: 'danger',
  }
}

/** Distinct container states for the filter chips. */
const states = computed(() => {
  const set = new Set<string>(containers.value.map((c) => c.state).filter(Boolean))
  return ['all', ...Array.from(set).sort()]
})

/** Counts of running and stopped containers. */
const counts = computed(() => ({
  running: containers.value.filter((c) => c.state === 'running').length,
  total: containers.value.length,
}))

/**
 * Builds container groups from compose project labels and stack records.
 *
 * Stacks known to `listStacks` (managed and discovered) appear first in their
 * returned order, then compose projects only detected through container labels,
 * and finally one group for standalone containers without a compose project.
 *
 * @returns {ContainerGroup[]} Ordered container groups.
 */
const groups = computed<ContainerGroup[]>(() => {
  const byProject = new Map<string, ContainerRow[]>()
  const standalone: ContainerRow[] = []
  for (const container of containers.value) {
    if (container.composeProject) {
      const list = byProject.get(container.composeProject) ?? []
      list.push(container)
      byProject.set(container.composeProject, list)
    } else {
      standalone.push(container)
    }
  }

  const result: ContainerGroup[] = []
  const seen = new Set<string>()

  /**
   * Appends a group entry with computed status fields.
   *
   * @param {ContainerGroup} group - Group without derived status fields.
   * @returns {ContainerGroup} Completed group.
   */
  function push(group: ContainerGroup): ContainerGroup {
    const status = groupStatus(group.containers, group.stack)
    const completed: ContainerGroup = {
      ...group,
      running: group.containers.filter((c) => c.state === 'running').length,
      total: group.containers.length,
      state: status.state,
      stateLabel: status.label,
      tone: status.tone,
    }
    result.push(completed)
    return completed
  }

  for (const stack of stacks.value) {
    const project = stack.projectName
    if (!project || seen.has(project)) continue
    seen.add(project)
    const list = byProject.get(project) ?? []
    const managed = stack.managed
    push({
      key: `stack:${project}`,
      project,
      title: managed ? stack.name : stack.projectName,
      subtitle: managed
        ? t('hosts.containers.stackSubtitle', {
            project: stack.projectName,
            dir: stack.workDir || t('hosts.containers.defaultDirectory'),
          })
        : stack.configFiles || t('hosts.containers.composeFileUnknown'),
      managed,
      stack,
      configFile: splitConfigFiles(stack.configFiles)[0] ?? '',
      containers: list,
      running: 0,
      total: 0,
      state: '',
      stateLabel: '',
      tone: 'muted',
      standalone: false,
    })
  }

  for (const [project, list] of byProject) {
    if (seen.has(project)) continue
    seen.add(project)
    const configFiles = list.find((c) => c.composeConfigFiles)?.composeConfigFiles ?? ''
    const workDir = list.find((c) => c.composeWorkDir)?.composeWorkDir ?? ''
    push({
      key: `compose:${project}`,
      project,
      title: project,
      subtitle: configFiles || workDir || t('hosts.containers.discoveredSubtitle'),
      managed: false,
      stack: null,
      configFile: splitConfigFiles(configFiles)[0] ?? '',
      containers: list,
      running: 0,
      total: 0,
      state: '',
      stateLabel: '',
      tone: 'muted',
      standalone: false,
    })
  }

  if (standalone.length > 0) {
    push({
      key: 'standalone',
      project: '',
      title: t('hosts.containers.standaloneTitle'),
      subtitle:
        standalone.length === 1
          ? t('hosts.containers.standaloneSubtitleOne', { count: standalone.length })
          : t('hosts.containers.standaloneSubtitleMany', { count: standalone.length }),
      managed: false,
      stack: null,
      configFile: '',
      containers: standalone,
      running: 0,
      total: 0,
      state: '',
      stateLabel: '',
      tone: 'muted',
      standalone: true,
    })
  }

  return result
})

/** Container currently targeted by the exec console, resolved from live rows. */
const execTarget = computed<ContainerRow | null>(
  () => containers.value.find((c) => c.id === execContainerId.value) ?? null,
)

/** Number of stack groups shown in the toolbar summary. */
const stackCount = computed(() => groups.value.filter((g) => !g.standalone).length)

/** True when a text or state filter is active. */
const filtering = computed(() => stateFilter.value !== 'all' || query.value.trim().length > 0)

/** Groups filtered by state, container text and group name. */
const visibleGroups = computed<ContainerGroup[]>(() => {
  const q = query.value.trim().toLowerCase()
  const out: ContainerGroup[] = []
  for (const group of groups.value) {
    const groupMatches = q.length > 0 && (group.title.toLowerCase().includes(q) || group.project.toLowerCase().includes(q))
    const list = group.containers.filter((c) => {
      if (stateFilter.value !== 'all' && c.state !== stateFilter.value) return false
      if (!q || groupMatches) return true
      return (
        c.name.toLowerCase().includes(q) ||
        c.image.toLowerCase().includes(q) ||
        c.id.toLowerCase().includes(q) ||
        c.status.toLowerCase().includes(q) ||
        c.composeService.toLowerCase().includes(q) ||
        c.composeProject.toLowerCase().includes(q)
      )
    })
    if (list.length > 0) {
      out.push({ ...group, containers: list })
    } else if (!filtering.value && !group.standalone) {
      // Keep stacks without containers visible while unfiltered (for example a managed stack not deployed yet).
      out.push(group)
    }
  }
  return out
})

/**
 * Loads container stats without failing the whole refresh when stats error out.
 *
 * Skips the request while a previous stats call is still in flight so slow
 * SSH hosts do not accumulate overlapping `docker stats` connections.
 *
 * @returns {Promise<void>} Resolves when stats are refreshed.
 */
async function loadStats(): Promise<void> {
  if (statsBusy) return
  statsBusy = true
  try {
    const statsRows = await api.listContainerStats(props.hostId)
    const map: Record<string, Record<string, unknown>> = {}
    for (const row of statsRows) {
      const name = field(row, 'Name', 'Container').replace(/^\//, '')
      if (name) map[name] = row
    }
    stats.value = map
  } catch {
    stats.value = {}
  } finally {
    statsBusy = false
  }
}

/**
 * Loads containers, stacks and stats for the host.
 *
 * @param {boolean} silent - When true, keeps the previous list visible while refreshing.
 * @returns {Promise<void>} Resolves when loaded.
 */
async function load(silent = false): Promise<void> {
  if (!silent) loading.value = true
  loadError.value = ''
  try {
    const [containerRows, stackRows] = await Promise.all([
      api.listContainers(props.hostId),
      api.listStacks(props.hostId).catch(() => stacks.value),
    ])
    rows.value = containerRows
    stacks.value = stackRows
    void loadStats()
  } catch (e: unknown) {
    loadError.value = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}

/**
 * Toggles whether a container group is collapsed.
 *
 * @param {string} key - Group key.
 * @returns {void}
 */
function toggleGroup(key: string): void {
  collapsed.value = { ...collapsed.value, [key]: !collapsed.value[key] }
}

/**
 * Returns whether a container group is collapsed.
 *
 * @param {string} key - Group key.
 * @returns {boolean} True when collapsed.
 */
function isCollapsed(key: string): boolean {
  return collapsed.value[key] === true
}

/**
 * Returns the localized toast label for a container lifecycle action.
 *
 * @private
 * @param {string} action - Backend action key such as `start` or `remove`.
 * @returns {string} Translated action label, or the raw key when unknown.
 */
function containerActionLabel(action: string): string {
  switch (action) {
    case 'start':
      return t('hosts.containers.actions.start')
    case 'stop':
      return t('hosts.containers.actions.stop')
    case 'restart':
      return t('hosts.containers.actions.restart')
    case 'pause':
      return t('hosts.containers.actions.pause')
    case 'unpause':
      return t('hosts.containers.actions.unpause')
    case 'remove':
      return t('hosts.containers.actions.remove')
    default:
      return action
  }
}

/**
 * Returns the localized progress label for a managed stack compose action.
 *
 * @private
 * @param {string} action - Backend action key such as `up` or `pull`.
 * @returns {string} Translated stack action label.
 */
function stackActionLabel(action: string): string {
  switch (action) {
    case 'up':
      return t('hosts.containers.stackActions.up')
    case 'down':
      return t('hosts.containers.stackActions.down')
    case 'restart':
      return t('hosts.containers.stackActions.restart')
    case 'stop':
      return t('hosts.containers.stackActions.stop')
    case 'pull':
      return t('hosts.containers.stackActions.pull')
    default:
      return t('hosts.containers.stackActions.fallback')
  }
}

/**
 * Runs a lifecycle action against a container and refreshes the list.
 *
 * @param {string} id - Container id.
 * @param {string} name - Container name (display only).
 * @param {string} action - Backend action key.
 * @returns {Promise<void>} Resolves when the action completes.
 */
async function act(id: string, name: string, action: string): Promise<void> {
  if (action === 'remove') {
    const ok = await ui.confirm({
      title: t('hosts.containers.removeConfirmTitle', { name }),
      message: t('hosts.containers.removeConfirmMessage'),
      confirmLabel: t('hosts.containers.removeConfirmLabel'),
    })
    if (!ok) return
  }
  busyId.value = id
  try {
    await api.containerAction(props.hostId, id, action)
    ui.toast(t('hosts.containers.actionSucceeded', { name, action: containerActionLabel(action) }), 'success')
    await load(true)
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    busyId.value = ''
  }
}

/**
 * Opens a live log follower for a container in the shared log modal.
 *
 * @param {string} id - Container id.
 * @param {string} name - Container name.
 * @returns {Promise<void>} Resolves when the stream ends or is cancelled.
 */
async function followLogs(id: string, name: string): Promise<void> {
  await logsOp.run(
    t('hosts.containers.logsTitle', { name }),
    'docker logs --follow --timestamps',
    (opId, onChunk: (chunk: LogChunk) => void) =>
      api.streamContainerLogs(props.hostId, id, app.settings.logLines, opId, onChunk),
  )
}

/**
 * Fetches and displays the full inspect JSON for a container.
 *
 * @param {string} id - Container id.
 * @param {string} name - Container name.
 * @returns {Promise<void>} Resolves when the modal is populated.
 */
async function inspect(id: string, name: string): Promise<void> {
  try {
    const data = await api.inspectContainer(props.hostId, id)
    inspectTitle.value = t('hosts.containers.inspectTitle', { name })
    inspectText.value = JSON.stringify(data, null, 2)
    inspectOpen.value = true
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
}

/**
 * Opens the interactive CLI exec console for a container.
 *
 * @param {ContainerRow} container - Target container row.
 * @returns {void}
 */
function openExec(container: ContainerRow): void {
  execContainerId.value = container.id
  execOpen.value = true
}

/**
 * Opens the Docker network membership modal for a container.
 *
 * @param {ContainerRow} container - Target container row.
 * @returns {void}
 */
function openNetworks(container: ContainerRow): void {
  networksTarget.value = container
  networksOpen.value = true
}

/**
 * Returns the formatted CPU and memory use for a container name.
 *
 * @param {string} name - Container name.
 * @returns {string} Compact stats summary.
 */
function statOf(name: string): string {
  const s = stats.value[name]
  if (!s) return ''
  const cpu = field(s, 'CPUPerc')
  const mem = field(s, 'MemUsage')
  if (!cpu && !mem) return ''
  return `${cpu || '0%'} · ${mem.split('/')[0]?.trim() ?? ''}`
}

/**
 * Opens the stack form in create mode.
 *
 * @returns {void}
 */
function createStack(): void {
  editing.value = null
  formOpen.value = true
}

/**
 * Opens the stack form in edit mode.
 *
 * @param {StackInfo} stack - Stack to edit.
 * @returns {void}
 */
function editStack(stack: StackInfo): void {
  editing.value = stack
  formOpen.value = true
}

/**
 * Runs a streamed compose action against a managed stack and reloads the host view.
 *
 * @param {StackInfo} stack - Target managed stack.
 * @param {string} action - `up`, `down`, `restart`, `stop` or `pull`.
 * @returns {Promise<void>} Resolves when the action completes.
 */
async function runStackAction(stack: StackInfo, action: string): Promise<void> {
  if (!stack.id || stackOp.running.value) return
  if (action === 'down') {
    const ok = await ui.confirm({
      title: t('hosts.containers.downConfirmTitle', { name: stack.name }),
      message: t('hosts.containers.downConfirmMessage'),
      confirmLabel: t('hosts.containers.composeDown'),
    })
    if (!ok) return
  }
  const actionLabel = stackActionLabel(action)
  busyStack.value = stack.id
  await stackOp.run(
    t('hosts.containers.stackActionTitle', { action: actionLabel, stack: stack.name }),
    `docker compose -p ${stack.projectName} ${action}`,
    (opId, onChunk) => api.stackAction(stack.id as string, action, opId, onChunk),
    async (result) => {
      if (result.ok) ui.toast(t('hosts.containers.stackActionSucceeded', { name: stack.name, action: actionLabel }), 'success')
      else ui.toast(t('hosts.containers.stackActionFailed', { name: stack.name, action: actionLabel }), 'error')
      await load(true)
    },
  )
  busyStack.value = ''
}

/**
 * Brings down a compose stack that is not managed by DeployDev (discovered on the host
 * or detected only through container labels).
 *
 * @param {ContainerGroup} group - Stack group to take down.
 * @returns {Promise<void>} Resolves when the action completes.
 */
async function stopComposeGroup(group: ContainerGroup): Promise<void> {
  if (!group.project || stackOp.running.value) return
  const ok = await ui.confirm({
    title: t('hosts.containers.composeDownConfirmTitle', { title: group.title }),
    message: t('hosts.containers.composeDownConfirmMessage'),
    confirmLabel: t('hosts.containers.composeDown'),
  })
  if (!ok) return
  const configFile = group.configFile || undefined
  busyStack.value = group.project
  await stackOp.run(
    t('hosts.containers.composeDownTitle', { title: group.title }),
    `docker compose -p ${group.project} down --remove-orphans`,
    (opId, onChunk) => api.stopDiscoveredStack(props.hostId, group.project, configFile, opId, onChunk),
    async (result) => {
      if (result.ok) ui.toast(t('hosts.containers.stopped', { title: group.title }), 'success')
      else ui.toast(t('hosts.containers.composeDownFailed', { title: group.title }), 'error')
      await load(true)
    },
  )
  busyStack.value = ''
}

/**
 * Deletes a managed stack definition after confirmation.
 *
 * @param {StackInfo} stack - Stack to delete.
 * @returns {Promise<void>} Resolves when deleted.
 */
async function removeStack(stack: StackInfo): Promise<void> {
  if (!stack.id) return
  const ok = await ui.confirm({
    title: t('hosts.containers.deleteStackConfirmTitle', { name: stack.name }),
    message: t('hosts.containers.deleteStackConfirmMessage'),
    confirmLabel: t('hosts.containers.deleteStackConfirmLabel'),
    requireText: stack.name,
  })
  if (!ok) return
  try {
    await api.deleteStack(stack.id)
    ui.toast(t('hosts.containers.stackDeleted', { name: stack.name }), 'success')
    await load(true)
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
}

onMounted(async () => {
  await load()
  statsTimer = window.setInterval(() => {
    if (document.visibilityState !== 'visible' || statsBusy) return
    const summary = app.summaries[props.hostId]
    if (summary && !summary.online) return
    void loadStats()
  }, Math.max(3000, app.settings.pollInterval))
})

onBeforeUnmount(() => {
  if (statsTimer !== undefined) window.clearInterval(statsTimer)
})
</script>

<template>
  <div class="space-y-3">
    <!-- Toolbar -->
    <div class="glass-soft flex flex-wrap items-center gap-2 p-3">
      <div class="relative min-w-[200px] flex-1">
        <MdiIcon :path="mdiMagnify" :size="17" class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-slate-500" />
        <input v-model="query" class="input pl-9" :placeholder="t('hosts.containers.filterPlaceholder')" />
      </div>
      <div class="no-scrollbar flex items-center gap-1.5 overflow-x-auto">
        <button
          v-for="state in states"
          :key="state"
          class="chip"
          :class="{ 'chip-active': stateFilter === state }"
          type="button"
          @click="stateFilter = state"
        >
          {{ state === 'all' ? t('hosts.containers.allStates') : state }}
        </button>
      </div>
      <span class="px-1 text-xs font-semibold text-slate-400">
        {{ t('hosts.containers.counts.running', { count: counts.running }) }} ·
        {{ t('hosts.containers.counts.total', { count: counts.total }) }} ·
        {{
          stackCount === 1
            ? t('hosts.containers.counts.stackOne', { count: stackCount })
            : t('hosts.containers.counts.stackMany', { count: stackCount })
        }}
      </span>
      <button class="btn btn-sm" type="button" @click="load(true)">
        <MdiIcon :path="mdiRefresh" :size="15" />
        {{ t('common.actions.refresh') }}
      </button>
      <button class="btn btn-sm" type="button" @click="createStack">
        <MdiIcon :path="mdiPlus" :size="15" />
        {{ t('hosts.containers.newStack') }}
      </button>
      <button class="btn btn-primary btn-sm" type="button" @click="runOpen = true">
        <MdiIcon :path="mdiPlayCircleOutline" :size="16" />
        {{ t('hosts.containers.runContainer') }}
      </button>
    </div>

    <div
      v-if="loadError"
      class="rounded-2xl border border-rose-400/25 bg-rose-400/10 px-4 py-3 text-sm text-rose-200"
    >
      {{ loadError }}
    </div>

    <div v-if="loading" class="glass-soft flex items-center justify-center gap-2 py-12 text-sm text-slate-400">
      <MdiIcon :path="mdiRefresh" :size="18" class="spin" />
      {{ t('hosts.containers.loading') }}
    </div>

    <div v-else-if="visibleGroups.length === 0" class="glass-soft flex flex-col items-center gap-2 py-12 text-center">
      <MdiIcon :path="mdiCubeOutline" :size="30" class="text-slate-500" />
      <p class="text-sm font-semibold text-slate-300">
        {{
          filtering
            ? t('hosts.containers.emptyFilterTitle')
            : t('hosts.containers.emptyTitle')
        }}
      </p>
      <p class="text-xs text-slate-500">
        {{
          filtering
            ? t('hosts.containers.emptyFilterHint')
            : t('hosts.containers.emptyHint')
        }}
      </p>
    </div>

    <!-- Groups by stack + standalone group -->
    <div v-else class="space-y-3">
      <section
        v-for="group in visibleGroups"
        :key="group.key"
        class="glass-soft overflow-hidden"
        :class="group.standalone ? 'border-white/[0.07]' : ''"
      >
        <!-- Group header -->
        <header class="flex flex-wrap items-center gap-3 border-b border-white/[0.06] bg-white/[0.02] px-3.5 py-3">
          <button
            class="flex h-8 w-8 flex-none items-center justify-center rounded-xl border border-white/[0.07] bg-white/[0.03] text-slate-400 transition hover:border-white/20 hover:text-white"
            type="button"
            :title="isCollapsed(group.key) ? t('hosts.containers.expandGroup') : t('hosts.containers.collapseGroup')"
            :aria-expanded="!isCollapsed(group.key)"
            @click="toggleGroup(group.key)"
          >
            <MdiIcon :path="isCollapsed(group.key) ? mdiChevronRight : mdiChevronDown" :size="18" />
          </button>

          <div
            class="flex h-10 w-10 flex-none items-center justify-center rounded-xl"
            :class="group.standalone ? 'bg-white/[0.05] text-slate-300' : 'bg-sky-400/10 text-sky-300'"
          >
            <MdiIcon :path="group.standalone ? mdiCubeOutline : mdiLayersOutline" :size="21" />
          </div>

          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <h3 class="truncate text-sm font-bold text-white">{{ group.title }}</h3>
              <span v-if="group.managed" class="pill pill-accent pill-sm">{{ t('hosts.containers.pills.managed') }}</span>
              <span v-else-if="!group.standalone" class="pill pill-sm">{{ t('hosts.containers.pills.compose') }}</span>
              <span v-else class="pill pill-sm">{{ t('hosts.containers.pills.standalone') }}</span>
              <StatusPill :state="group.state" :label="group.stateLabel" :tone="group.tone" />
              <span class="text-[11.5px] font-semibold text-slate-400">
                {{
                  group.total === 1
                    ? t('hosts.containers.countOne', { count: group.total })
                    : t('hosts.containers.countMany', { count: group.total })
                }}
              </span>
            </div>
            <p class="mono mt-0.5 truncate text-[11.5px] text-slate-500" :title="group.subtitle">{{ group.subtitle }}</p>
          </div>

          <!-- Stack actions -->
          <div v-if="!group.standalone" class="flex flex-wrap items-center justify-end gap-1.5">
            <template v-if="group.managed && group.stack && group.stack.id">
              <button
                class="btn btn-primary btn-sm"
                type="button"
                :disabled="busyStack === group.stack.id || stackOp.running.value"
                @click="runStackAction(group.stack, 'up')"
              >
                <MdiIcon :path="mdiCloudUploadOutline" :size="15" />
                {{ t('hosts.containers.buttons.up') }}
              </button>
              <button
                class="btn btn-sm"
                type="button"
                :disabled="busyStack === group.stack.id || stackOp.running.value"
                @click="runStackAction(group.stack, 'restart')"
              >
                <MdiIcon :path="mdiRestart" :size="15" />
                {{ t('hosts.containers.buttons.restart') }}
              </button>
              <button
                class="btn btn-sm"
                type="button"
                :disabled="busyStack === group.stack.id || stackOp.running.value"
                @click="runStackAction(group.stack, 'stop')"
              >
                <MdiIcon :path="mdiStop" :size="15" />
                {{ t('hosts.containers.buttons.stop') }}
              </button>
              <button
                class="btn btn-sm"
                type="button"
                :disabled="busyStack === group.stack.id || stackOp.running.value"
                @click="runStackAction(group.stack, 'pull')"
              >
                <MdiIcon :path="mdiDownload" :size="15" />
                {{ t('hosts.containers.buttons.pull') }}
              </button>
              <button
                class="btn btn-danger btn-sm"
                type="button"
                :disabled="busyStack === group.stack.id || stackOp.running.value"
                @click="runStackAction(group.stack, 'down')"
              >
                <MdiIcon :path="mdiStop" :size="15" />
                {{ t('hosts.containers.buttons.down') }}
              </button>
              <span class="flex items-center gap-1">
                <button
                  class="btn btn-ghost btn-icon btn-sm"
                  type="button"
                  :title="t('hosts.containers.editStack')"
                  @click="editStack(group.stack)"
                >
                  <MdiIcon :path="mdiPencil" :size="15" />
                </button>
                <button
                  class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
                  type="button"
                  :title="t('hosts.containers.deleteStackTitle')"
                  @click="removeStack(group.stack)"
                >
                  <MdiIcon :path="mdiTrashCanOutline" :size="15" />
                </button>
              </span>
            </template>
            <button
              v-else
              class="btn btn-danger btn-sm"
              type="button"
              :disabled="busyStack === group.project || stackOp.running.value"
              @click="stopComposeGroup(group)"
            >
              <MdiIcon :path="mdiStop" :size="15" />
              {{ t('hosts.containers.composeDown') }}
            </button>
          </div>
        </header>

        <!-- Group containers -->
        <div v-show="!isCollapsed(group.key)">
          <p v-if="group.containers.length === 0" class="px-4 py-5 text-center text-xs text-slate-500">
            {{ t('hosts.containers.noContainersUse') }}
            <span class="font-semibold text-slate-300">{{ t('hosts.containers.buttons.up') }}</span>
            {{ t('hosts.containers.noContainersDeploy') }}
          </p>

          <article v-for="c in group.containers" :key="c.id" class="data-row group-row">
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <StatusPill :state="c.state" />
                <span class="truncate text-sm font-bold text-white">{{ c.name || shortId(c.id) }}</span>
                <span v-if="c.composeService" class="chip chip-tag accent-text">
                  <MdiIcon :path="mdiLayersOutline" :size="12" />
                  {{ c.composeService }}
                </span>
                <span
                  v-if="c.health && c.health !== 'none' && c.health !== 'starting' && c.health !== 'healthy'"
                  class="pill pill-danger pill-sm"
                >
                  {{ c.health }}
                </span>
                <span class="mono hidden truncate text-[11px] text-slate-500 md:inline">{{ shortId(c.id, 12) }}</span>
              </div>
              <div class="mt-1 flex flex-wrap items-center gap-x-4 gap-y-1 text-[12px] text-slate-400">
                <span class="mono truncate">{{ c.image }}</span>
                <span v-if="c.ports" class="mono text-slate-500">{{ c.ports }}</span>
                <span class="text-slate-500">{{ c.status }}</span>
                <span v-if="statOf(c.name)" class="accent-text font-semibold">{{ statOf(c.name) }}</span>
              </div>
            </div>

            <div class="flex flex-none flex-wrap items-center justify-end gap-1.5">
              <button
                v-if="c.state === 'running'"
                class="btn btn-ghost btn-icon btn-sm"
                type="button"
                :title="t('hosts.containers.tips.stop')"
                :disabled="busyId === c.id"
                @click="act(c.id, c.name, 'stop')"
              >
                <MdiIcon :path="mdiStop" :size="16" class="text-amber-300" />
              </button>
              <button
                v-if="c.state === 'running'"
                class="btn btn-ghost btn-icon btn-sm"
                type="button"
                :title="t('hosts.containers.tips.pause')"
                :disabled="busyId === c.id"
                @click="act(c.id, c.name, 'pause')"
              >
                <MdiIcon :path="mdiPause" :size="16" class="text-sky-300" />
              </button>
              <button
                v-if="c.state === 'paused'"
                class="btn btn-ghost btn-icon btn-sm"
                type="button"
                :title="t('hosts.containers.tips.unpause')"
                :disabled="busyId === c.id"
                @click="act(c.id, c.name, 'unpause')"
              >
                <MdiIcon :path="mdiPlay" :size="16" class="text-emerald-300" />
              </button>
              <button
                v-if="c.state !== 'running' && c.state !== 'paused'"
                class="btn btn-ghost btn-icon btn-sm"
                type="button"
                :title="t('hosts.containers.tips.start')"
                :disabled="busyId === c.id"
                @click="act(c.id, c.name, 'start')"
              >
                <MdiIcon :path="mdiPlay" :size="16" class="text-emerald-300" />
              </button>
              <button
                class="btn btn-ghost btn-icon btn-sm"
                type="button"
                :title="t('hosts.containers.tips.restart')"
                :disabled="busyId === c.id"
                @click="act(c.id, c.name, 'restart')"
              >
                <MdiIcon :path="mdiRestart" :size="16" />
              </button>
              <button
                class="btn btn-ghost btn-icon btn-sm"
                type="button"
                :title="c.state === 'running' ? t('hosts.containers.tips.exec') : t('hosts.containers.tips.execDisabled')"
                :disabled="c.state !== 'running'"
                @click="openExec(c)"
              >
                <MdiIcon :path="mdiConsoleLine" :size="16" class="accent-text" />
              </button>
              <button class="btn btn-ghost btn-icon btn-sm" type="button" :title="t('hosts.containers.tips.logs')" @click="followLogs(c.id, c.name)">
                <MdiIcon :path="mdiConsole" :size="16" />
              </button>
              <button class="btn btn-ghost btn-icon btn-sm" type="button" :title="t('hosts.containers.tips.inspect')" @click="inspect(c.id, c.name)">
                <MdiIcon :path="mdiInformation" :size="16" />
              </button>
              <button class="btn btn-ghost btn-icon btn-sm" type="button" :title="t('hosts.containers.tips.networks')" @click="openNetworks(c)">
                <MdiIcon :path="mdiLanConnect" :size="16" class="text-violet-300" />
              </button>
              <button
                class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
                type="button"
                :title="t('hosts.containers.tips.remove')"
                :disabled="busyId === c.id"
                @click="act(c.id, c.name, 'remove')"
              >
                <MdiIcon :path="mdiDeleteOutline" :size="16" />
              </button>
            </div>
          </article>
        </div>
      </section>
    </div>

    <RunContainerModal :open="runOpen" :host-id="hostId" @close="runOpen = false" @created="load(true)" />

    <StackFormModal :open="formOpen" :host-id="hostId" :stack="editing" @close="formOpen = false" @saved="load(true)" />

    <ContainerExecModal
      :open="execOpen"
      :host-id="hostId"
      :container-id="execTarget?.id ?? ''"
      :container-name="execTarget?.name ?? ''"
      :image="execTarget?.image ?? ''"
      :running="execTarget?.state === 'running'"
      @close="execOpen = false"
    />

    <ContainerNetworksModal
      :open="networksOpen"
      :host-id="hostId"
      :container-id="networksTarget?.id ?? ''"
      :container-name="networksTarget?.name ?? ''"
      @close="networksOpen = false"
    />

    <LogModal
      :open="logsOp.open.value"
      :title="logsOp.title.value"
      :subtitle="logsOp.subtitle.value"
      :chunks="logsOp.chunks.value"
      :running="logsOp.running.value"
      :error="logsOp.error.value"
      @cancel="logsOp.cancel"
      @close="logsOp.close"
    />

    <LogModal
      :open="stackOp.open.value"
      :title="stackOp.title.value"
      :subtitle="stackOp.subtitle.value"
      :chunks="stackOp.chunks.value"
      :running="stackOp.running.value"
      :error="stackOp.error.value"
      @cancel="stackOp.cancel"
      @close="stackOp.close"
    />

    <BaseModal :open="inspectOpen" :title="inspectTitle" :icon="mdiInformation" width="max-w-3xl" @close="inspectOpen = false">
      <pre class="code-surface mono scroll-area max-h-[56vh] overflow-auto p-4 text-[11.5px] leading-relaxed text-slate-300">{{ inspectText }}</pre>
      <template #footer>
        <button class="btn btn-sm" type="button" @click="inspectOpen = false">{{ t('common.actions.close') }}</button>
      </template>
    </BaseModal>
  </div>
</template>

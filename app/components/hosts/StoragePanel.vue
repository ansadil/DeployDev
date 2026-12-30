<script setup lang="ts">
/**
 * @file Host storage panel for Docker volumes and networks.
 *
 * Shows volumes and networks side by side, supports creating named volumes and
 * custom networks, and removing them after confirmation. Each action refreshes
 * the affected list only.
 *
 * @module components/hosts/StoragePanel
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2026-12-30T10:20:00Z
 *
 * @changelog
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created volumes and networks storage panel with create and remove actions
 */
import { computed, onMounted, ref } from 'vue'
import { mdiEarth, mdiFolderOutline, mdiHarddisk, mdiPlus, mdiRefresh, mdiTrashCanOutline } from '@mdi/js'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import { shortId } from '@/lib/format'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ hostId: string }>()

const ui = useUiStore()

/** Raw volume rows. */
const volumes = ref<Record<string, unknown>[]>([])
/** Raw network rows. */
const networks = ref<Record<string, unknown>[]>([])
/** Loading state for volumes. */
const loadingVolumes = ref(true)
/** Loading state for networks. */
const loadingNetworks = ref(true)
/** Error messages keyed by resource kind. */
const errors = ref<Record<string, string>>({})
/** New volume name input. */
const volumeName = ref('')
/** New network name input. */
const networkName = ref('')
/** New network driver selection. */
const networkDriver = ref('bridge')
/** Busy flag for volume creation. */
const creatingVolume = ref(false)
/** Busy flag for network creation. */
const creatingNetwork = ref(false)
/** Volume name currently being removed. */
const busyVolume = ref('')
/** Network id currently being removed. */
const busyNetwork = ref('')

/** Supported network drivers. */
const drivers = ['bridge', 'overlay', 'macvlan', 'ipvlan', 'host', 'none']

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

/** Normalized volume rows. */
const volumeList = computed(() =>
  volumes.value.map((row) => ({
    name: field(row, 'Name'),
    driver: field(row, 'Driver'),
    scope: field(row, 'Scope'),
    mountpoint: field(row, 'Mountpoint'),
    created: field(row, 'CreatedAt'),
  })),
)

/** Normalized network rows. */
const networkList = computed(() =>
  networks.value.map((row) => ({
    id: field(row, 'ID', 'Id'),
    name: field(row, 'Name'),
    driver: field(row, 'Driver'),
    scope: field(row, 'Scope'),
    ipv6: field(row, 'IPv6') === 'true',
    internal: field(row, 'Internal') === 'true',
  })),
)

/**
 * Loads volumes from the host.
 *
 * @returns {Promise<void>} Resolves when loaded.
 */
async function loadVolumes(): Promise<void> {
  loadingVolumes.value = true
  try {
    volumes.value = await api.listVolumes(props.hostId)
    delete errors.value.volumes
  } catch (e: unknown) {
    errors.value.volumes = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  } finally {
    loadingVolumes.value = false
  }
}

/**
 * Loads networks from the host.
 *
 * @returns {Promise<void>} Resolves when loaded.
 */
async function loadNetworks(): Promise<void> {
  loadingNetworks.value = true
  try {
    networks.value = await api.listNetworks(props.hostId)
    delete errors.value.networks
  } catch (e: unknown) {
    errors.value.networks = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  } finally {
    loadingNetworks.value = false
  }
}

/**
 * Creates a named volume and refreshes the list.
 *
 * @returns {Promise<void>} Resolves when created.
 */
async function createVolume(): Promise<void> {
  const name = volumeName.value.trim()
  if (!name) {
    ui.toast('Enter a volume name', 'error')
    return
  }
  creatingVolume.value = true
  try {
    await api.createVolume(props.hostId, name)
    ui.toast(`Volume “${name}” created`, 'success')
    volumeName.value = ''
    await loadVolumes()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    creatingVolume.value = false
  }
}

/**
 * Confirms and removes a volume.
 *
 * @param {string} name - Volume name.
 * @returns {Promise<void>} Resolves when removed.
 */
async function removeVolume(name: string): Promise<void> {
  const ok = await ui.confirm({
    title: `Remove volume “${name}”?`,
    message: 'Data stored in this volume is permanently deleted and cannot be recovered.',
    confirmLabel: 'Remove volume',
  })
  if (!ok) return
  busyVolume.value = name
  try {
    await api.removeVolume(props.hostId, name)
    ui.toast(`Volume “${name}” removed`, 'success')
    await loadVolumes()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    busyVolume.value = ''
  }
}

/**
 * Creates a network with the chosen driver and refreshes the list.
 *
 * @returns {Promise<void>} Resolves when created.
 */
async function createNetwork(): Promise<void> {
  const name = networkName.value.trim()
  if (!name) {
    ui.toast('Enter a network name', 'error')
    return
  }
  creatingNetwork.value = true
  try {
    await api.createNetwork(props.hostId, name, networkDriver.value || undefined)
    ui.toast(`Network “${name}” created`, 'success')
    networkName.value = ''
    await loadNetworks()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    creatingNetwork.value = false
  }
}

/**
 * Confirms and removes a network.
 *
 * @param {string} id - Network id or name.
 * @param {string} name - Network display name.
 * @returns {Promise<void>} Resolves when removed.
 */
async function removeNetwork(id: string, name: string): Promise<void> {
  const ok = await ui.confirm({
    title: `Remove network “${name}”?`,
    message: 'Connected containers must be disconnected before the network can be removed.',
    confirmLabel: 'Remove network',
  })
  if (!ok) return
  busyNetwork.value = id
  try {
    await api.removeNetwork(props.hostId, id)
    ui.toast(`Network “${name}” removed`, 'success')
    await loadNetworks()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    busyNetwork.value = ''
  }
}

onMounted(() => {
  void loadVolumes()
  void loadNetworks()
})
</script>

<template>
  <div class="grid grid-cols-1 gap-3 xl:grid-cols-2">
    <!-- Volumes -->
    <section class="glass-soft flex flex-col gap-3 p-4">
      <header class="flex items-center gap-2.5">
        <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-sky-400/10 text-sky-300">
          <MdiIcon :path="mdiHarddisk" :size="20" />
        </div>
        <div class="min-w-0 flex-1">
          <h2 class="text-sm font-bold text-white">Volumes</h2>
          <p class="text-[11.5px] text-slate-400">{{ volumeList.length }} persistent volume{{ volumeList.length === 1 ? '' : 's' }}</p>
        </div>
        <button class="btn btn-ghost btn-icon btn-sm" type="button" title="Refresh volumes" @click="loadVolumes">
          <MdiIcon :path="mdiRefresh" :size="15" />
        </button>
      </header>

      <form class="flex items-center gap-2" @submit.prevent="createVolume">
        <input v-model="volumeName" class="input mono" placeholder="new-volume-name" />
        <button class="btn btn-primary btn-sm" type="submit" :disabled="creatingVolume">
          <MdiIcon :path="mdiPlus" :size="15" />
          Create
        </button>
      </form>

      <div v-if="errors.volumes" class="rounded-xl border border-rose-400/25 bg-rose-400/10 px-3 py-2 text-xs text-rose-200">
        {{ errors.volumes }}
      </div>
      <div v-if="loadingVolumes" class="flex items-center justify-center gap-2 py-8 text-xs text-slate-400">
        <MdiIcon :path="mdiRefresh" :size="16" class="spin" />
        Loading volumes…
      </div>
      <div v-else-if="volumeList.length === 0" class="glass-inset flex flex-col items-center gap-2 py-8 text-center">
        <MdiIcon :path="mdiFolderOutline" :size="26" class="text-slate-500" />
        <p class="text-xs font-semibold text-slate-300">No volumes yet</p>
      </div>
      <div v-else class="scroll-area max-h-[46vh] space-y-2 pr-1">
        <article v-for="vol in volumeList" :key="vol.name" class="data-row data-row-tight">
          <div class="min-w-0 flex-1">
            <p class="mono truncate text-[13px] font-semibold text-white">{{ vol.name }}</p>
            <p class="mt-0.5 flex flex-wrap items-center gap-2 text-[11px] text-slate-500">
              <span class="pill pill-sm">{{ vol.driver || 'local' }}</span>
              <span>{{ vol.scope || 'local' }}</span>
              <span class="mono truncate">{{ vol.mountpoint }}</span>
            </p>
          </div>
          <button
            class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
            type="button"
            title="Remove volume"
            :disabled="busyVolume === vol.name"
            @click="removeVolume(vol.name)"
          >
            <MdiIcon :path="mdiTrashCanOutline" :size="15" />
          </button>
        </article>
      </div>
    </section>

    <!-- Networks -->
    <section class="glass-soft flex flex-col gap-3 p-4">
      <header class="flex items-center gap-2.5">
        <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-violet-400/10 text-violet-300">
          <MdiIcon :path="mdiEarth" :size="20" />
        </div>
        <div class="min-w-0 flex-1">
          <h2 class="text-sm font-bold text-white">Networks</h2>
          <p class="text-[11.5px] text-slate-400">{{ networkList.length }} network{{ networkList.length === 1 ? '' : 's' }}</p>
        </div>
        <button class="btn btn-ghost btn-icon btn-sm" type="button" title="Refresh networks" @click="loadNetworks">
          <MdiIcon :path="mdiRefresh" :size="15" />
        </button>
      </header>

      <form class="flex items-center gap-2" @submit.prevent="createNetwork">
        <input v-model="networkName" class="input mono" placeholder="new-network-name" />
        <select v-model="networkDriver" class="select w-[120px] flex-none">
          <option v-for="drv in drivers" :key="drv" :value="drv">{{ drv }}</option>
        </select>
        <button class="btn btn-primary btn-sm" type="submit" :disabled="creatingNetwork">
          <MdiIcon :path="mdiPlus" :size="15" />
          Create
        </button>
      </form>

      <div v-if="errors.networks" class="rounded-xl border border-rose-400/25 bg-rose-400/10 px-3 py-2 text-xs text-rose-200">
        {{ errors.networks }}
      </div>
      <div v-if="loadingNetworks" class="flex items-center justify-center gap-2 py-8 text-xs text-slate-400">
        <MdiIcon :path="mdiRefresh" :size="16" class="spin" />
        Loading networks…
      </div>
      <div v-else-if="networkList.length === 0" class="glass-inset flex flex-col items-center gap-2 py-8 text-center">
        <MdiIcon :path="mdiEarth" :size="26" class="text-slate-500" />
        <p class="text-xs font-semibold text-slate-300">No networks found</p>
      </div>
      <div v-else class="scroll-area max-h-[46vh] space-y-2 pr-1">
        <article v-for="net in networkList" :key="net.id || net.name" class="data-row data-row-tight">
          <div class="min-w-0 flex-1">
            <p class="truncate text-[13px] font-semibold text-white">{{ net.name }}</p>
            <p class="mono mt-0.5 flex flex-wrap items-center gap-2 text-[11px] text-slate-500">
              <span class="pill pill-sm">{{ net.driver || 'bridge' }}</span>
              <span>{{ net.scope || 'local' }}</span>
              <span>{{ shortId(net.id, 12) }}</span>
              <span v-if="net.internal" class="pill pill-warn pill-sm">internal</span>
            </p>
          </div>
          <button
            class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
            type="button"
            title="Remove network"
            :disabled="busyNetwork === net.id"
            @click="removeNetwork(net.id, net.name)"
          >
            <MdiIcon :path="mdiTrashCanOutline" :size="15" />
          </button>
        </article>
      </div>
    </section>
  </div>
</template>

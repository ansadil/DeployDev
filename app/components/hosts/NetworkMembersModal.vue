<script setup lang="ts">
/**
 * @file Modal for connecting and disconnecting containers on one Docker network.
 *
 * Inspects the selected network, lists every attached container with its
 * addresses, lets the user disconnect a member and connect any other host
 * container with optional DNS aliases. Predefined `host` and `none` networks
 * keep their inspect view and surface Docker errors when membership changes.
 *
 * @module components/hosts/NetworkMembersModal
 * @author Eng.Adel
 * @since 2027-01-02
 * @lastModified 2027-01-02T12:05:00+03:00
 *
 * @changelog
 *   - 2027-01-02T12:05:00+03:00 | by AI Agent | Kept the network members modal open after disconnect confirmation and refreshed members without replacing the dialog with a loading screen
 *   - 2027-01-02T11:50:00+03:00 | by AI Agent | Created network membership modal so host networks can attach or detach containers
 */
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiCubeOutline, mdiEarth, mdiLanConnect, mdiLanDisconnect, mdiRefresh } from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import { parseNetworkMembers, parseNetworkSubnet, splitAliasInput } from '@/lib/dockerNetworks'
import { shortId } from '@/lib/format'
import type { NetworkMember } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{
  open: boolean
  hostId: string
  networkId: string
  networkName: string
}>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'changed'): void }>()

const ui = useUiStore()
const { t } = useI18n()

/** Whether inspect and container listing are in flight. */
const loading = ref(false)
/** Load or action error shown inside the modal. */
const error = ref('')
/** Containers currently attached to the network. */
const members = ref<NetworkMember[]>([])
/** Driver reported by network inspect. */
const driver = ref('')
/** First IPAM subnet when present. */
const subnet = ref('')
/** Raw container rows used for the connect picker. */
const containers = ref<Record<string, unknown>[]>([])
/** Selected container id to connect. */
const selectedContainer = ref('')
/** Optional aliases typed for the next connect. */
const aliasInput = ref('')
/** Whether disconnect should pass `--force`. */
const forceDisconnect = ref(false)
/** Busy key: `connect`, `disconnect:<id>` or empty. */
const busy = ref('')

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
 * Normalizes an unknown error into a toast-ready string.
 *
 * @private
 * @param {unknown} e - Thrown value.
 * @returns {string} Error message.
 */
function errorMessage(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
}

/** Container ids already attached to this network. */
const memberIds = computed(() => new Set(members.value.map((item) => item.id)))

/** Host containers that are not currently members of this network. */
const availableContainers = computed(() =>
  containers.value
    .map((row) => ({
      id: field(row, 'ID', 'Id'),
      name: field(row, 'Names', 'Name').replace(/^\//, ''),
      state: field(row, 'State').toLowerCase(),
    }))
    .filter((row) => row.id && !memberIds.value.has(row.id) && !members.value.some((member) => member.name === row.name))
    .sort((a, b) => (a.name || a.id).localeCompare(b.name || b.id)),
)

/** Network name passed to Docker CLI, falling back to the id. */
const networkRef = computed(() => props.networkName || props.networkId)

/** True when Docker treats this as a predefined mode network. */
const modeNetwork = computed(() => props.networkName === 'host' || props.networkName === 'none')

/** Modal title naming the network. */
const title = computed(() => t('hosts.networkMembers.title', { name: networkRef.value }))

/**
 * Loads network members and the host container list.
 *
 * @param {boolean} [silent=false] - When true, keeps the current members visible while refreshing.
 * @returns {Promise<void>} Resolves when both requests finish.
 */
async function load(silent = false): Promise<void> {
  if (!props.networkId && !props.networkName) return
  if (!silent) loading.value = true
  error.value = ''
  try {
    const [inspect, rows] = await Promise.all([
      api.inspectNetwork(props.hostId, networkRef.value),
      api.listContainers(props.hostId),
    ])
    members.value = parseNetworkMembers(inspect)
    driver.value = field(inspect, 'Driver', 'driver')
    subnet.value = parseNetworkSubnet(inspect)
    containers.value = rows
    if (!availableContainers.value.some((row) => row.id === selectedContainer.value)) {
      selectedContainer.value = availableContainers.value[0]?.id ?? ''
    }
  } catch (e: unknown) {
    error.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}

/**
 * Connects the selected container to this network.
 *
 * @returns {Promise<void>} Resolves after Docker accepts the connection.
 */
async function connect(): Promise<void> {
  const containerId = selectedContainer.value.trim()
  if (!containerId) {
    ui.toast(t('hosts.networkMembers.containerRequired'), 'error')
    return
  }
  const target = availableContainers.value.find((row) => row.id === containerId)
  busy.value = 'connect'
  error.value = ''
  try {
    await api.connectNetwork(props.hostId, networkRef.value, containerId, splitAliasInput(aliasInput.value))
    ui.toast(
      t('hosts.networkMembers.connected', {
        name: target?.name || shortId(containerId),
        network: networkRef.value,
      }),
      'success',
    )
    aliasInput.value = ''
    await load(true)
    emit('changed')
  } catch (e: unknown) {
    const message = errorMessage(e)
    error.value = message
    ui.toast(message, 'error')
  } finally {
    busy.value = ''
  }
}

/**
 * Confirms and disconnects one container from this network.
 *
 * @param {NetworkMember} member - Attached container.
 * @returns {Promise<void>} Resolves after Docker accepts the disconnect.
 */
async function disconnect(member: NetworkMember): Promise<void> {
  const label = member.name || shortId(member.id)
  const ok = await ui.confirm({
    title: t('hosts.networkMembers.disconnectTitle', { name: label }),
    message: t('hosts.networkMembers.disconnectMessage', { name: label, network: networkRef.value }),
    confirmLabel: t('hosts.networkMembers.disconnectConfirm'),
  })
  if (!ok) return
  busy.value = `disconnect:${member.id}`
  error.value = ''
  try {
    await api.disconnectNetwork(props.hostId, networkRef.value, member.id || member.name, forceDisconnect.value)
    ui.toast(t('hosts.networkMembers.disconnected', { name: label, network: networkRef.value }), 'success')
    await load(true)
    emit('changed')
  } catch (e: unknown) {
    const message = errorMessage(e)
    error.value = message
    ui.toast(message, 'error')
  } finally {
    busy.value = ''
  }
}

watch(
  () => [props.open, props.networkId, props.networkName, props.hostId] as const,
  ([open]) => {
    if (!open) return
    selectedContainer.value = ''
    aliasInput.value = ''
    forceDisconnect.value = false
    void load()
  },
)
</script>

<template>
  <BaseModal
    :open="open"
    :title="title"
    :subtitle="t('hosts.networkMembers.subtitle')"
    :icon="mdiEarth"
    width="max-w-2xl"
    :dismissible="!busy"
    @close="emit('close')"
  >
    <div class="space-y-4">
      <section class="glass-inset flex flex-wrap items-center gap-2 px-4 py-3">
        <span class="pill pill-sm">{{ driver || 'bridge' }}</span>
        <span v-if="subnet" class="mono text-[12px] text-slate-300" dir="ltr">{{ subnet }}</span>
        <span class="ms-auto text-[11.5px] text-slate-400">
          {{
            members.length === 1
              ? t('hosts.networkMembers.memberOne', { count: members.length })
              : t('hosts.networkMembers.memberMany', { count: members.length })
          }}
        </span>
        <button class="btn btn-ghost btn-icon btn-sm" type="button" :title="t('common.actions.refresh')" :disabled="loading || !!busy" @click="load()">
          <MdiIcon :path="mdiRefresh" :size="15" :class="{ spin: loading }" />
        </button>
      </section>

      <p v-if="modeNetwork" class="rounded-xl border border-amber-400/20 bg-amber-400/10 px-3 py-2 text-[12px] text-amber-100">
        {{ t('hosts.networkMembers.modeHint', { name: networkRef }) }}
      </p>

      <div v-if="loading" class="flex items-center justify-center gap-2 py-8 text-xs text-slate-400">
        <MdiIcon :path="mdiRefresh" :size="16" class="spin" />
        {{ t('hosts.networkMembers.loading') }}
      </div>

      <template v-else>
        <section class="space-y-2">
          <div class="flex items-center justify-between px-0.5">
            <p class="text-sm font-bold text-white">{{ t('hosts.networkMembers.membersTitle') }}</p>
            <label class="flex items-center gap-2 text-[11.5px] text-slate-400">
              <input v-model="forceDisconnect" class="accent-current" type="checkbox" :disabled="!!busy" />
              {{ t('hosts.networkMembers.force') }}
            </label>
          </div>
          <p v-if="members.length === 0" class="glass-inset px-4 py-5 text-center text-xs text-slate-400">
            {{ t('hosts.networkMembers.membersEmpty') }}
          </p>
          <article
            v-for="member in members"
            :key="member.id"
            class="glass-inset flex flex-wrap items-center gap-2 px-3.5 py-2.5"
          >
            <MdiIcon :path="mdiCubeOutline" :size="16" class="flex-none text-sky-300" />
            <div class="min-w-0 flex-1">
              <p class="truncate text-[13px] font-semibold text-white">{{ member.name || shortId(member.id) }}</p>
              <p class="mono mt-0.5 flex flex-wrap items-center gap-2 text-[11px] text-slate-500">
                <span v-if="member.ipv4" dir="ltr">{{ member.ipv4 }}</span>
                <span v-if="member.ipv6" dir="ltr">{{ member.ipv6 }}</span>
                <span dir="ltr">{{ shortId(member.id, 12) }}</span>
              </p>
            </div>
            <button
              class="btn btn-ghost btn-danger-ghost btn-sm"
              type="button"
              :disabled="!!busy"
              :title="t('hosts.networkMembers.disconnect')"
              @click="disconnect(member)"
            >
              <MdiIcon :path="mdiLanDisconnect" :size="14" />
              {{ busy === `disconnect:${member.id}` ? t('hosts.networkMembers.disconnecting') : t('hosts.networkMembers.disconnect') }}
            </button>
          </article>
        </section>

        <section class="glass-inset space-y-2 p-3.5">
          <label class="label" for="network-connect-container">{{ t('hosts.networkMembers.connectLabel') }}</label>
          <div class="flex flex-wrap items-center gap-2">
            <select
              id="network-connect-container"
              v-model="selectedContainer"
              class="select min-w-[180px] flex-1"
              :disabled="!!busy || availableContainers.length === 0"
            >
              <option value="" disabled>{{ t('hosts.networkMembers.pickContainer') }}</option>
              <option v-for="container in availableContainers" :key="container.id" :value="container.id">
                {{ container.name || shortId(container.id) }} · {{ container.state || 'unknown' }}
              </option>
            </select>
            <button class="btn btn-primary btn-sm" type="button" :disabled="!!busy || !selectedContainer" @click="connect">
              <MdiIcon :path="mdiLanConnect" :size="14" />
              {{ busy === 'connect' ? t('hosts.networkMembers.connecting') : t('hosts.networkMembers.connect') }}
            </button>
          </div>
          <input
            v-model="aliasInput"
            class="input mono"
            dir="ltr"
            :placeholder="t('hosts.networkMembers.aliasPlaceholder')"
            :disabled="!!busy"
            @keydown.enter.prevent="connect"
          />
          <p class="field-hint">{{ t('hosts.networkMembers.connectHint') }}</p>
          <p v-if="availableContainers.length === 0" class="text-[11.5px] text-slate-400">
            {{ t('hosts.networkMembers.noAvailable') }}
          </p>
        </section>
      </template>

      <div
        v-if="error"
        class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-4 py-3 text-[12.5px] text-rose-200"
      >
        <MdiIcon :path="mdiLanDisconnect" :size="16" class="mt-0.5 flex-none" />
        <p class="min-w-0 break-words">{{ error }}</p>
      </div>
    </div>

    <template #footer>
      <button class="btn" type="button" :disabled="!!busy" @click="emit('close')">{{ t('common.actions.close') }}</button>
    </template>
  </BaseModal>
</template>

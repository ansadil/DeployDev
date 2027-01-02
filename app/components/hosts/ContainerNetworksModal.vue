<script setup lang="ts">
/**
 * @file Modal for connecting and disconnecting one container from host Docker networks.
 *
 * Loads the container inspect payload and the host network list, shows every
 * current attachment with IP and aliases, and lets the user join another
 * network with optional DNS aliases or leave a network. A force disconnect
 * switch is available when Docker keeps a stale endpoint.
 *
 * @module components/hosts/ContainerNetworksModal
 * @author Eng.Adel
 * @since 2027-01-02
 * @lastModified 2027-01-02T12:05:00+03:00
 *
 * @changelog
 *   - 2027-01-02T12:05:00+03:00 | by AI Agent | Kept the networks modal open after disconnect confirmation and refreshed attachments without replacing the dialog with a loading screen
 *   - 2027-01-02T11:50:00+03:00 | by AI Agent | Created container network membership modal with connect, disconnect and force options
 */
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiLan, mdiLanConnect, mdiLanDisconnect, mdiRefresh } from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import {
  parseContainerNetworks,
  parseNetworkMode,
  splitAliasInput,
} from '@/lib/dockerNetworks'
import { shortId } from '@/lib/format'
import type { ContainerNetworkAttachment } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{
  open: boolean
  hostId: string
  containerId: string
  containerName: string
}>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'changed'): void }>()

const ui = useUiStore()
const { t } = useI18n()

/** Whether inspect and network listing are in flight. */
const loading = ref(false)
/** Load or action error shown inside the modal. */
const error = ref('')
/** Current network attachments for the container. */
const attachments = ref<ContainerNetworkAttachment[]>([])
/** Container network mode such as `bridge` or `host`. */
const networkMode = ref('')
/** Raw host network rows. */
const networks = ref<Record<string, unknown>[]>([])
/** Selected network name to connect. */
const selectedNetwork = ref('')
/** Optional aliases typed for the next connect. */
const aliasInput = ref('')
/** Whether disconnect should pass `--force`. */
const forceDisconnect = ref(false)
/** Busy key: `connect`, `disconnect:<network>` or empty. */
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

/** Network names the container is already attached to. */
const attachedNames = computed(() => new Set(attachments.value.map((item) => item.name)))

/** Host networks available to join, excluding current attachments. */
const availableNetworks = computed(() =>
  networks.value
    .map((row) => ({
      name: field(row, 'Name'),
      driver: field(row, 'Driver'),
      scope: field(row, 'Scope'),
    }))
    .filter((row) => row.name && !attachedNames.value.has(row.name))
    .sort((a, b) => a.name.localeCompare(b.name)),
)

/** True when the selected network cannot be joined with `docker network connect`. */
const selectedBlocked = computed(() => {
  const name = selectedNetwork.value
  return name === 'none' || name === 'host'
})

/** Modal title naming the container. */
const title = computed(() => t('hosts.containerNetworks.title', { name: props.containerName || shortId(props.containerId) }))

/**
 * Loads container attachments and the host network list.
 *
 * @param {boolean} [silent=false] - When true, keeps the current attachments visible while refreshing.
 * @returns {Promise<void>} Resolves when both requests finish.
 */
async function load(silent = false): Promise<void> {
  if (!props.containerId) return
  if (!silent) loading.value = true
  error.value = ''
  try {
    const [inspect, rows] = await Promise.all([
      api.inspectContainer(props.hostId, props.containerId),
      api.listNetworks(props.hostId),
    ])
    attachments.value = parseContainerNetworks(inspect)
    networkMode.value = parseNetworkMode(inspect)
    networks.value = rows
    if (!availableNetworks.value.some((row) => row.name === selectedNetwork.value)) {
      selectedNetwork.value = availableNetworks.value.find((row) => row.name !== 'none' && row.name !== 'host')?.name ?? ''
    }
  } catch (e: unknown) {
    error.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}

/**
 * Connects the container to the selected network.
 *
 * @returns {Promise<void>} Resolves after Docker accepts the connection.
 */
async function connect(): Promise<void> {
  const network = selectedNetwork.value.trim()
  if (!network) {
    ui.toast(t('hosts.containerNetworks.networkRequired'), 'error')
    return
  }
  if (selectedBlocked.value) {
    ui.toast(t('hosts.containerNetworks.modeBlocked', { name: network }), 'error')
    return
  }
  busy.value = 'connect'
  error.value = ''
  try {
    await api.connectNetwork(props.hostId, network, props.containerId, splitAliasInput(aliasInput.value))
    ui.toast(t('hosts.containerNetworks.connected', { name: props.containerName, network }), 'success')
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
 * Confirms and disconnects the container from one network.
 *
 * @param {ContainerNetworkAttachment} attachment - Attachment to remove.
 * @returns {Promise<void>} Resolves after Docker accepts the disconnect.
 */
async function disconnect(attachment: ContainerNetworkAttachment): Promise<void> {
  const ok = await ui.confirm({
    title: t('hosts.containerNetworks.disconnectTitle', { network: attachment.name }),
    message: t('hosts.containerNetworks.disconnectMessage', {
      name: props.containerName || shortId(props.containerId),
      network: attachment.name,
    }),
    confirmLabel: t('hosts.containerNetworks.disconnectConfirm'),
  })
  if (!ok) return
  busy.value = `disconnect:${attachment.name}`
  error.value = ''
  try {
    await api.disconnectNetwork(props.hostId, attachment.name, props.containerId, forceDisconnect.value)
    ui.toast(
      t('hosts.containerNetworks.disconnected', {
        name: props.containerName || shortId(props.containerId),
        network: attachment.name,
      }),
      'success',
    )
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
 * Formats an attachment address with an optional prefix length.
 *
 * @param {ContainerNetworkAttachment} attachment - Network attachment.
 * @returns {string} Address text or an em dash.
 */
function addressOf(attachment: ContainerNetworkAttachment): string {
  if (!attachment.ipAddress) return '—'
  return attachment.ipPrefixLen ? `${attachment.ipAddress}/${attachment.ipPrefixLen}` : attachment.ipAddress
}

watch(
  () => [props.open, props.containerId, props.hostId] as const,
  ([open]) => {
    if (!open) return
    selectedNetwork.value = ''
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
    :subtitle="t('hosts.containerNetworks.subtitle')"
    :icon="mdiLanConnect"
    width="max-w-2xl"
    :dismissible="!busy"
    @close="emit('close')"
  >
    <div class="space-y-4">
      <section class="glass-inset flex flex-wrap items-center gap-2 px-4 py-3">
        <MdiIcon :path="mdiLan" :size="16" class="flex-none text-violet-300" />
        <p class="text-[12.5px] text-slate-300">
          {{ t('hosts.containerNetworks.mode', { mode: networkMode || t('common.status.unknown') }) }}
        </p>
        <span class="ms-auto text-[11.5px] text-slate-400">
          {{
            attachments.length === 1
              ? t('hosts.containerNetworks.attachedOne', { count: attachments.length })
              : t('hosts.containerNetworks.attachedMany', { count: attachments.length })
          }}
        </span>
        <button class="btn btn-ghost btn-icon btn-sm" type="button" :title="t('common.actions.refresh')" :disabled="loading || !!busy" @click="load()">
          <MdiIcon :path="mdiRefresh" :size="15" :class="{ spin: loading }" />
        </button>
      </section>

      <div v-if="loading" class="flex items-center justify-center gap-2 py-8 text-xs text-slate-400">
        <MdiIcon :path="mdiRefresh" :size="16" class="spin" />
        {{ t('hosts.containerNetworks.loading') }}
      </div>

      <template v-else>
        <section class="space-y-2">
          <div class="flex items-center justify-between px-0.5">
            <p class="text-sm font-bold text-white">{{ t('hosts.containerNetworks.attachedTitle') }}</p>
            <label class="flex items-center gap-2 text-[11.5px] text-slate-400">
              <input v-model="forceDisconnect" class="accent-current" type="checkbox" :disabled="!!busy" />
              {{ t('hosts.containerNetworks.force') }}
            </label>
          </div>
          <p v-if="attachments.length === 0" class="glass-inset px-4 py-5 text-center text-xs text-slate-400">
            {{ t('hosts.containerNetworks.attachedEmpty') }}
          </p>
          <article
            v-for="item in attachments"
            :key="item.name"
            class="glass-inset flex flex-wrap items-center gap-2 px-3.5 py-2.5"
          >
            <div class="min-w-0 flex-1">
              <p class="truncate text-[13px] font-semibold text-white">{{ item.name }}</p>
              <p class="mono mt-0.5 flex flex-wrap items-center gap-2 text-[11px] text-slate-500">
                <span dir="ltr">{{ addressOf(item) }}</span>
                <span v-if="item.gateway" dir="ltr">{{ t('hosts.containerNetworks.gateway', { gateway: item.gateway }) }}</span>
                <span v-if="item.aliases.length" dir="ltr">{{ item.aliases.join(', ') }}</span>
              </p>
            </div>
            <button
              class="btn btn-ghost btn-danger-ghost btn-sm"
              type="button"
              :disabled="!!busy"
              :title="t('hosts.containerNetworks.disconnect')"
              @click="disconnect(item)"
            >
              <MdiIcon :path="mdiLanDisconnect" :size="14" />
              {{ busy === `disconnect:${item.name}` ? t('hosts.containerNetworks.disconnecting') : t('hosts.containerNetworks.disconnect') }}
            </button>
          </article>
        </section>

        <section class="glass-inset space-y-2 p-3.5">
          <label class="label" for="container-connect-network">{{ t('hosts.containerNetworks.connectLabel') }}</label>
          <div class="flex flex-wrap items-center gap-2">
            <select
              id="container-connect-network"
              v-model="selectedNetwork"
              class="select min-w-[180px] flex-1"
              :disabled="!!busy || availableNetworks.length === 0"
            >
              <option value="" disabled>{{ t('hosts.containerNetworks.pickNetwork') }}</option>
              <option v-for="net in availableNetworks" :key="net.name" :value="net.name">
                {{ net.name }} · {{ net.driver || 'bridge' }}
              </option>
            </select>
            <button class="btn btn-primary btn-sm" type="button" :disabled="!!busy || !selectedNetwork || selectedBlocked" @click="connect">
              <MdiIcon :path="mdiLanConnect" :size="14" />
              {{ busy === 'connect' ? t('hosts.containerNetworks.connecting') : t('hosts.containerNetworks.connect') }}
            </button>
          </div>
          <input
            v-model="aliasInput"
            class="input mono"
            dir="ltr"
            :placeholder="t('hosts.containerNetworks.aliasPlaceholder')"
            :disabled="!!busy"
            @keydown.enter.prevent="connect"
          />
          <p class="field-hint">{{ t('hosts.containerNetworks.connectHint') }}</p>
          <p v-if="availableNetworks.length === 0" class="text-[11.5px] text-slate-400">
            {{ t('hosts.containerNetworks.noAvailable') }}
          </p>
          <p v-else-if="selectedBlocked" class="text-[11.5px] text-amber-200">
            {{ t('hosts.containerNetworks.modeBlocked', { name: selectedNetwork }) }}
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

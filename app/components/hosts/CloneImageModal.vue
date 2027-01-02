<script setup lang="ts">
/**
 * @file Modal for cloning one Docker image from the current host to another host.
 *
 * Shows the source host and image details, lets the user pick a destination
 * among the other configured hosts and runs the backend clone command. The
 * backend skips the transfer when the destination already contains the image
 * id or any of its tags; the modal displays that outcome as an informational
 * result instead of an error.
 *
 * @module components/hosts/CloneImageModal
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2027-01-01T15:35:00Z
 *
 * @changelog
 *   - 2027-01-01T15:35:00Z | by AI Agent | Localized clone modal labels, host status text, validation and result banners
 *   - 2026-12-31T00:47:25Z | by Eng.Adel Agent | Created image clone modal with destination host picker, busy state and skipped/cloned result banner
 */
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiArrowRightThick,
  mdiCheck,
  mdiCheckCircleOutline,
  mdiContentDuplicate,
  mdiInformationOutline,
  mdiLaptop,
  mdiRefresh,
  mdiServerNetwork,
} from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import type { CloneImageResult, DockerImage, Host } from '@/lib/types'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{
  open: boolean
  sourceHostId: string
  image: DockerImage | null
}>()
const emit = defineEmits<{ (e: 'close'): void }>()

const app = useAppStore()
const ui = useUiStore()
const { t } = useI18n()

/** Selected destination host id. */
const targetId = ref('')
/** Whether the clone command is running. */
const busy = ref(false)
/** Inline validation or backend error text. */
const error = ref('')
/** Completed clone result, or null before a run finishes. */
const result = ref<CloneImageResult | null>(null)

/** Host that owns the image being cloned. */
const sourceHost = computed<Host | null>(
  () => app.hosts.find((host) => host.id === props.sourceHostId) ?? null,
)

/** Other configured hosts available as clone destinations. */
const destinations = computed<Host[]>(() =>
  app.hosts.filter((host) => host.id !== props.sourceHostId),
)

/** Currently selected destination host. */
const targetHost = computed<Host | null>(
  () => destinations.value.find((host) => host.id === targetId.value) ?? null,
)

/** Modal title naming the image being cloned. */
const title = computed(() => {
  if (!props.image) return t('hosts.cloneImage.title')
  return props.image.tags[0] ?? t('hosts.common.untaggedImage', { id: props.image.shortId })
})

/** Reference passed to Docker when saving the source image. */
const sourceReference = computed(() => {
  if (!props.image) return ''
  return props.image.tags[0] ?? props.image.id
})

/**
 * Resets transient state and selects the first available destination host.
 *
 * @returns {void}
 */
function resetState(): void {
  busy.value = false
  error.value = ''
  result.value = null
  targetId.value = destinations.value[0]?.id ?? ''
}

watch(
  () => [props.open, props.image?.id, props.sourceHostId] as const,
  ([open]) => {
    if (open) resetState()
  },
  { immediate: true },
)

watch(destinations, (hosts) => {
  if (!props.open) return
  if (!hosts.some((host) => host.id === targetId.value)) {
    targetId.value = hosts[0]?.id ?? ''
  }
})

/**
 * Returns the icon representing a host connection kind.
 *
 * @param {Host} host - Host record.
 * @returns {string} Material Design Icons path.
 */
function hostIcon(host: Host): string {
  return host.kind === 'local' ? mdiLaptop : mdiServerNetwork
}

/**
 * Selects a destination host and clears any previous clone result or error.
 *
 * @param {string} hostId - Destination host identifier.
 * @returns {void}
 */
function selectTarget(hostId: string): void {
  if (busy.value || targetId.value === hostId) return
  targetId.value = hostId
  error.value = ''
  result.value = null
}

/**
 * Builds a short host connection label.
 *
 * @param {Host} host - Host record.
 * @returns {string} Human readable host kind description.
 */
function hostKindLabel(host: Host): string {
  if (host.kind === 'local') return t('hosts.cloneImage.localDocker')
  const endpoint = host.sshHost ? `${host.sshHost}${host.sshPort ? `:${host.sshPort}` : ''}` : t('hosts.common.sshHost')
  return endpoint
}

/**
 * Describes the cached availability summary of a host.
 *
 * @param {Host} host - Host record.
 * @returns {string} Online, offline or unknown status text.
 */
function hostStatus(host: Host): string {
  const summary = app.summaries[host.id]
  if (!summary) return t('hosts.cloneImage.statusUnchecked')
  if (!summary.online) return summary.error ? t('hosts.cloneImage.statusOfflineError', { error: summary.error }) : t('common.status.offline')
  return summary.version ? t('hosts.cloneImage.statusOnlineVersion', { version: summary.version }) : t('common.status.online')
}

/**
 * Runs the clone operation for the selected destination host.
 *
 * @returns {Promise<void>} Resolves after the command finishes or fails.
 */
async function cloneImage(): Promise<void> {
  if (!props.image || busy.value) return
  const destination = targetHost.value
  if (!destination) {
    error.value = t('hosts.cloneImage.errors.noDestination')
    return
  }
  const reference = sourceReference.value.trim()
  if (!reference) {
    error.value = t('hosts.cloneImage.errors.noReference')
    return
  }
  error.value = ''
  result.value = null
  busy.value = true
  try {
    const outcome = await api.cloneImage(props.sourceHostId, destination.id, reference)
    result.value = outcome
    ui.toast(outcome.message, outcome.skipped ? 'info' : 'success')
  } catch (e: unknown) {
    const message = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    error.value = message
    ui.toast(message, 'error')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <BaseModal
    :open="open"
    :title="title"
    :subtitle="t('hosts.cloneImage.subtitle')"
    :icon="mdiContentDuplicate"
    width="max-w-xl"
    :dismissible="!busy"
    @close="emit('close')"
  >
    <div v-if="image" class="space-y-4">
      <section class="glass-inset flex flex-wrap items-center gap-3 px-4 py-3">
        <div class="flex h-10 w-10 flex-none items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-slate-300">
          <MdiIcon :path="mdiContentDuplicate" :size="20" />
        </div>
        <div class="min-w-0 flex-1">
          <p class="label">{{ t('hosts.cloneImage.source') }}</p>
          <p class="truncate text-[13px] font-bold text-white">
            {{ sourceHost?.name ?? t('hosts.cloneImage.currentHost') }}
          </p>
          <p class="mono truncate text-[11.5px] text-slate-400" :title="image.id">
            {{ image.tags[0] ?? t('hosts.common.untaggedImage', { id: image.shortId }) }}
          </p>
        </div>
        <span class="pill">{{ image.size || '—' }}</span>
      </section>

      <div class="flex items-center gap-2 px-1 text-[11.5px] font-semibold uppercase tracking-[0.12em] text-slate-500">
        <span class="h-px flex-1 bg-white/[0.07]" />
        <MdiIcon :path="mdiArrowRightThick" :size="14" />
        <span>{{ t('hosts.cloneImage.cloneTo') }}</span>
        <span class="h-px flex-1 bg-white/[0.07]" />
      </div>

      <section class="space-y-2">
        <div v-if="destinations.length === 0" class="glass-inset px-4 py-5 text-center text-xs text-slate-400">
          {{ t('hosts.cloneImage.noHosts') }}
        </div>

        <div v-else class="space-y-2">
          <button
            v-for="host in destinations"
            :key="host.id"
            type="button"
            class="glass-inset flex w-full items-center gap-3 px-3.5 py-3 text-left transition hover:border-white/20"
            :class="targetId === host.id ? 'accent-ring' : ''"
            :disabled="busy"
            @click="selectTarget(host.id)"
          >
            <div class="flex h-9 w-9 flex-none items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-slate-300">
              <MdiIcon :path="hostIcon(host)" :size="18" />
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <span class="truncate text-[13px] font-bold text-white">{{ host.name }}</span>
                <span class="pill pill-sm">{{ host.kind === 'local' ? t('hosts.cloneImage.localTag') : t('hosts.cloneImage.sshTag') }}</span>
              </div>
              <p class="truncate text-[11.5px] text-slate-400">{{ hostKindLabel(host) }}</p>
              <p class="truncate text-[11px] text-slate-500">{{ hostStatus(host) }}</p>
            </div>
            <MdiIcon
              v-if="targetId === host.id"
              :path="mdiCheck"
              :size="18"
              class="flex-none accent-text"
            />
          </button>
        </div>
      </section>

      <p class="field-hint">
        {{ t('hosts.cloneImage.hintUses') }} <span class="mono">docker save</span> {{ t('hosts.cloneImage.hintAnd') }} <span class="mono">docker load</span> {{ t('hosts.cloneImage.hintAfter') }}
      </p>

      <div
        v-if="result"
        class="flex items-start gap-2.5 rounded-2xl border px-4 py-3 text-[12.5px]"
        :class="
          result.skipped
            ? 'border-amber-400/25 bg-amber-400/10 text-amber-200'
            : 'border-emerald-400/25 bg-emerald-400/10 text-emerald-200'
        "
      >
        <MdiIcon
          :path="result.skipped ? mdiInformationOutline : mdiCheckCircleOutline"
          :size="16"
          class="mt-0.5 flex-none"
        />
        <div class="min-w-0 space-y-0.5">
          <p class="font-bold">{{ result.skipped ? t('hosts.cloneImage.resultSkipped') : t('hosts.cloneImage.resultDone') }}</p>
          <p class="break-words">{{ result.message }}</p>
        </div>
      </div>

      <div
        v-if="error"
        class="flex items-start gap-2.5 rounded-2xl border border-rose-400/25 bg-rose-400/10 px-4 py-3 text-[12.5px] text-rose-200"
      >
        <MdiIcon :path="mdiInformationOutline" :size="16" class="mt-0.5 flex-none" />
        <p class="min-w-0 break-words">{{ error }}</p>
      </div>
    </div>

    <template #footer>
      <button class="btn" type="button" :disabled="busy" @click="emit('close')">
        {{ result ? t('common.actions.close') : t('common.actions.cancel') }}
      </button>
      <button
        v-if="!result"
        class="btn btn-primary"
        type="button"
        :disabled="busy || !targetHost || !image"
        @click="cloneImage"
      >
        <MdiIcon
          :path="busy ? mdiRefresh : mdiContentDuplicate"
          :size="16"
          :class="{ spin: busy }"
        />
        {{ busy ? t('hosts.cloneImage.cloning') : t('hosts.cloneImage.submit') }}
      </button>
    </template>
  </BaseModal>
</template>

<script setup lang="ts">
/**
 * @file Host detail workspace with overview, containers, images, storage and system tabs.
 *
 * Resolves the host from the global store, keeps its MDI tab title in sync,
 * shows a live status header plus aggregate stat cards on the overview tab and
 * delegates each management surface to a dedicated panel component. Stacks
 * management lives inside the Containers tab, where containers are grouped by
 * compose stack plus one standalone group.
 *
 * @module views/HostDetailView
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-02T11:50:00+03:00
 *
 * @changelog
 *   - 2027-01-02T11:50:00+03:00 | by AI Agent | Updated containers and storage quick-action hints to mention Docker network connect and disconnect
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized host detail workspace strings to Arabic and added RTL-safe layout classes
 *   - 2026-12-31T00:47:25Z | by Eng.Adel Agent | Updated Images quick action hint to mention cloning between hosts
 *   - 2026-12-31T00:38:15Z | by Eng.Adel Agent | Updated Images quick action hint to mention import, export and tag management
 *   - 2026-12-30T21:12:00Z | by Eng.Adel Agent | Moved stacks management into the Containers tab and replaced the Stacks tab with Storage quick action
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created host detail workspace with tabbed panels, overview stats and live header
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  mdiArrowLeft,
  mdiBroom,
  mdiCogOutline,
  mdiCubeOutline,
  mdiHarddisk,
  mdiImageOutline,
  mdiPencil,
  mdiRefresh,
  mdiServerNetwork,
} from '@mdi/js'
import HostFormModal from '@/components/HostFormModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import StatusPill from '@/components/ui/StatusPill.vue'
import ContainersPanel from '@/components/hosts/ContainersPanel.vue'
import ImagesPanel from '@/components/hosts/ImagesPanel.vue'
import StoragePanel from '@/components/hosts/StoragePanel.vue'
import SystemPanel from '@/components/hosts/SystemPanel.vue'
import * as api from '@/lib/api'
import { formatBytes } from '@/lib/format'
import type { HostStats } from '@/lib/types'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'
import { useWorkspaceStore } from '@/stores/workspace'

const route = useRoute()
const router = useRouter()
const app = useAppStore()
const ui = useUiStore()
const workspace = useWorkspaceStore()
const { t } = useI18n()

/** Host id from the route. */
const hostId = computed(() => String(route.params.id ?? ''))
/** Resolved host record. */
const host = computed(() => app.hostMap[hostId.value] ?? null)
/** Whether the initial host lookup is running. */
const loading = ref(true)
/** Whether the edit modal is open. */
const editOpen = ref(false)
/** Active sub-tab key. */
const tab = ref('overview')
/** Overview statistics. */
const stats = ref<HostStats | null>(null)
/** Whether overview stats are loading. */
const statsLoading = ref(false)

/**
 * Sub-tab descriptors translated for the active locale.
 *
 * @returns {Array<{ key: string, label: string, icon: string }>} Available detail tabs.
 */
const tabs = computed(() => [
  { key: 'overview', label: t('hosts.detail.tabs.overview'), icon: mdiServerNetwork },
  { key: 'containers', label: t('hosts.detail.tabs.containers'), icon: mdiCubeOutline },
  { key: 'images', label: t('hosts.detail.tabs.images'), icon: mdiImageOutline },
  { key: 'storage', label: t('hosts.detail.tabs.storage'), icon: mdiHarddisk },
  { key: 'system', label: t('hosts.detail.tabs.system'), icon: mdiBroom },
])

/** Online summary for the host. */
const summary = computed(() => app.summaries[hostId.value] ?? null)

/** Memory formatted from docker info. */
const memoryText = computed(() => {
  const raw = Number(stats.value?.info?.MemTotal ?? 0)
  return raw > 0 ? formatBytes(raw) : '—'
})

/**
 * Loads overview statistics for the host.
 *
 * @returns {Promise<void>} Resolves when stats are loaded.
 */
async function loadStats(): Promise<void> {
  statsLoading.value = true
  try {
    stats.value = await api.hostStats(hostId.value)
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    statsLoading.value = false
  }
}

/**
 * Refreshes host list, summary and overview stats together.
 *
 * @returns {Promise<void>} Resolves when refreshed.
 */
async function refreshAll(): Promise<void> {
  await app.loadHosts()
  void app.refreshSummary(hostId.value)
  await loadStats()
}

/**
 * Navigates back to the hosts inventory.
 *
 * @returns {Promise<void>} Resolves after navigation.
 */
async function goBack(): Promise<void> {
  await router.push('/hosts')
}

/**
 * Handles a saved host from the edit modal.
 *
 * @returns {Promise<void>} Resolves when refreshed.
 */
async function onSaved(): Promise<void> {
  await refreshAll()
}

watch(
  () => host.value?.name,
  (name) => {
    if (name && host.value) {
      workspace.open({
        path: route.path,
        title: host.value.name,
        icon: host.value.kind === 'local' ? mdiServerNetwork : mdiCubeOutline,
        closable: true,
      })
    }
  },
  { immediate: true },
)

watch(hostId, async () => {
  tab.value = 'overview'
  stats.value = null
  await refreshAll()
  await app.refreshSummary(hostId.value)
})

onMounted(async () => {
  if (app.hosts.length === 0) {
    try {
      await app.loadHosts()
    } catch {
      // handled by the not-found state below
    }
  }
  loading.value = false
  if (host.value) {
    workspace.updateTab(route.path, host.value.name, mdiServerNetwork)
    void app.refreshSummary(hostId.value)
    void loadStats()
  }
})
</script>

<template>
  <div class="fade-up space-y-4 pb-2">
    <!-- Not found -->
    <section v-if="!loading && !host" class="glass flex flex-col items-center gap-3 px-6 py-16 text-center">
      <div class="glass-soft flex h-14 w-14 items-center justify-center text-slate-400">
        <MdiIcon :path="mdiServerNetwork" :size="28" />
      </div>
      <h2 class="text-lg font-bold text-white">{{ t('hosts.detail.notFound.title') }}</h2>
      <p class="max-w-sm text-sm text-slate-400">{{ t('hosts.detail.notFound.text') }}</p>
      <button class="btn btn-primary" type="button" @click="goBack">
        <MdiIcon :path="mdiArrowLeft" :size="16" class="rtl:rotate-180" />
        {{ t('hosts.detail.notFound.back') }}
      </button>
    </section>

    <template v-else-if="host">
      <!-- Header -->
      <section class="glass flex flex-wrap items-center gap-4 p-5">
        <button class="btn btn-ghost btn-icon" type="button" :title="t('hosts.detail.notFound.back')" @click="goBack">
          <MdiIcon :path="mdiArrowLeft" :size="20" class="rtl:rotate-180" />
        </button>
        <div
          class="flex h-12 w-12 flex-none items-center justify-center rounded-2xl border border-white/10"
          :class="host.kind === 'local' ? 'bg-sky-400/10 text-sky-300' : 'bg-violet-400/10 text-violet-300'"
        >
          <MdiIcon :path="host.kind === 'local' ? mdiCogOutline : mdiServerNetwork" :size="25" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <h1 class="truncate text-xl font-extrabold tracking-tight text-white">{{ host.name }}</h1>
            <span class="pill" :class="host.kind === 'local' ? 'pill-info' : 'pill-accent'">
              {{ host.kind === 'local' ? t('hosts.common.local') : t('hosts.common.ssh') }}
            </span>
            <StatusPill
              v-if="summary"
              :state="summary.online ? 'online' : 'offline'"
              :label="
                summary.online
                  ? summary.version
                    ? t('hosts.detail.onlineWithVersion', { version: summary.version })
                    : t('common.status.online')
                  : t('common.status.offline')
              "
            />
            <span v-else class="pill">{{ t('common.status.checking') }}</span>
          </div>
          <p class="mono mt-1 truncate text-[12px] text-slate-400" dir="ltr">
            {{ host.kind === 'local' ? host.dockerHost || t('hosts.common.localSocket') : `${host.sshUser}@${host.sshHost}:${host.sshPort ?? 22}` }}
          </p>
        </div>
        <button class="btn" type="button" @click="editOpen = true">
          <MdiIcon :path="mdiPencil" :size="16" />
          {{ t('hosts.detail.editConnection') }}
        </button>
        <button class="btn" type="button" @click="refreshAll">
          <MdiIcon :path="mdiRefresh" :size="16" :class="{ spin: statsLoading }" />
          {{ t('common.actions.refresh') }}
        </button>
      </section>

      <!-- Sub tabs -->
      <nav class="glass-soft no-scrollbar flex items-center gap-1.5 overflow-x-auto p-1.5">
        <button
          v-for="item in tabs"
          :key="item.key"
          class="subtab"
          :class="{ 'subtab-active': tab === item.key }"
          type="button"
          @click="tab = item.key"
        >
          <MdiIcon :path="item.icon" :size="16" class="subtab-icon" />
          {{ item.label }}
        </button>
      </nav>

      <!-- Overview -->
      <div v-if="tab === 'overview'" class="space-y-4">
        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
          <article class="glass glass-hover flex flex-col gap-3 p-4">
            <div class="flex items-center justify-between">
              <span class="text-[11px] font-bold uppercase tracking-[0.12em] text-slate-500">{{ t('hosts.detail.stats.containers') }}</span>
              <MdiIcon :path="mdiCubeOutline" :size="20" class="accent-text" />
            </div>
            <div>
              <p class="text-3xl font-extrabold tracking-tight text-white">{{ stats?.running ?? '—' }}</p>
              <p class="mt-0.5 text-xs text-slate-400">
                {{
                  t('hosts.detail.stats.containersMeta', {
                    total: stats?.containersTotal ?? '—',
                    stopped: stats?.stopped ?? 0,
                  })
                }}
              </p>
            </div>
            <div class="h-1.5 overflow-hidden rounded-full bg-white/[0.06]">
              <div
                class="accent-grad h-full rounded-full transition-all"
                :style="{
                  width: stats && stats.containersTotal ? `${Math.round((stats.running / stats.containersTotal) * 100)}%` : '0%',
                }"
              />
            </div>
          </article>

          <article class="glass glass-hover flex flex-col gap-3 p-4">
            <div class="flex items-center justify-between">
              <span class="text-[11px] font-bold uppercase tracking-[0.12em] text-slate-500">{{ t('hosts.detail.stats.images') }}</span>
              <MdiIcon :path="mdiImageOutline" :size="20" class="text-violet-300" />
            </div>
            <p class="text-3xl font-extrabold tracking-tight text-white">{{ stats?.images ?? '—' }}</p>
            <p class="text-xs text-slate-400">{{ t('hosts.detail.stats.imagesMeta') }}</p>
          </article>

          <article class="glass glass-hover flex flex-col gap-3 p-4">
            <div class="flex items-center justify-between">
              <span class="text-[11px] font-bold uppercase tracking-[0.12em] text-slate-500">{{ t('hosts.detail.stats.storage') }}</span>
              <MdiIcon :path="mdiHarddisk" :size="20" class="text-sky-300" />
            </div>
            <p class="text-3xl font-extrabold tracking-tight text-white">{{ stats?.volumes ?? '—' }}</p>
            <p class="text-xs text-slate-400">
              {{ t('hosts.detail.stats.storageMeta', { networks: stats?.networks ?? '—', stacks: stats?.stacks ?? '—' }) }}
            </p>
          </article>

          <article class="glass glass-hover flex flex-col gap-3 p-4">
            <div class="flex items-center justify-between">
              <span class="text-[11px] font-bold uppercase tracking-[0.12em] text-slate-500">{{ t('hosts.detail.stats.daemon') }}</span>
              <MdiIcon :path="mdiServerNetwork" :size="20" class="text-emerald-300" />
            </div>
            <p class="text-3xl font-extrabold tracking-tight text-white">{{ summary?.version ?? '—' }}</p>
            <p class="text-xs text-slate-400">
              {{ t('hosts.detail.stats.daemonMeta', { memory: memoryText, cpus: stats?.info?.NCPU ?? '—' }) }}
            </p>
          </article>
        </div>

        <div class="grid grid-cols-1 gap-3 xl:grid-cols-3">
          <section class="glass-soft p-4 xl:col-span-2">
            <h2 class="mb-3 text-sm font-bold text-white">{{ t('hosts.detail.quick.title') }}</h2>
            <div class="grid grid-cols-2 gap-2 md:grid-cols-4">
              <button class="glass-inset flex flex-col items-start gap-1.5 px-3.5 py-3 text-start transition hover:border-white/20" type="button" @click="tab = 'containers'">
                <MdiIcon :path="mdiCubeOutline" :size="20" class="accent-text" />
                <span class="text-[13px] font-bold text-white">{{ t('hosts.detail.quick.containers') }}</span>
                <span class="text-[11px] text-slate-400">{{ t('hosts.detail.quick.containersHint') }}</span>
              </button>
              <button class="glass-inset flex flex-col items-start gap-1.5 px-3.5 py-3 text-start transition hover:border-white/20" type="button" @click="tab = 'images'">
                <MdiIcon :path="mdiImageOutline" :size="20" class="text-violet-300" />
                <span class="text-[13px] font-bold text-white">{{ t('hosts.detail.quick.images') }}</span>
                <span class="text-[11px] text-slate-400">{{ t('hosts.detail.quick.imagesHint') }}</span>
              </button>
              <button class="glass-inset flex flex-col items-start gap-1.5 px-3.5 py-3 text-start transition hover:border-white/20" type="button" @click="tab = 'storage'">
                <MdiIcon :path="mdiHarddisk" :size="20" class="text-sky-300" />
                <span class="text-[13px] font-bold text-white">{{ t('hosts.detail.quick.storage') }}</span>
                <span class="text-[11px] text-slate-400">{{ t('hosts.detail.quick.storageHint') }}</span>
              </button>
              <button class="glass-inset flex flex-col items-start gap-1.5 px-3.5 py-3 text-start transition hover:border-white/20" type="button" @click="tab = 'system'">
                <MdiIcon :path="mdiBroom" :size="20" class="text-amber-300" />
                <span class="text-[13px] font-bold text-white">{{ t('hosts.detail.quick.prune') }}</span>
                <span class="text-[11px] text-slate-400">{{ t('hosts.detail.quick.pruneHint') }}</span>
              </button>
            </div>

            <div class="glass-inset mt-3 grid grid-cols-2 gap-3 p-3.5 md:grid-cols-4">
              <div>
                <p class="text-[10px] font-bold uppercase tracking-wider text-slate-500">{{ t('hosts.detail.info.os') }}</p>
                <p class="mono mt-0.5 truncate text-[12px] text-slate-200">{{ stats?.info?.OperatingSystem ?? '—' }}</p>
              </div>
              <div>
                <p class="text-[10px] font-bold uppercase tracking-wider text-slate-500">{{ t('hosts.detail.info.architecture') }}</p>
                <p class="mono mt-0.5 truncate text-[12px] text-slate-200">{{ stats?.info?.Architecture ?? '—' }}</p>
              </div>
              <div>
                <p class="text-[10px] font-bold uppercase tracking-wider text-slate-500">{{ t('hosts.detail.info.storageDriver') }}</p>
                <p class="mono mt-0.5 truncate text-[12px] text-slate-200">{{ stats?.info?.Driver ?? '—' }}</p>
              </div>
              <div>
                <p class="text-[10px] font-bold uppercase tracking-wider text-slate-500">{{ t('hosts.detail.info.kernel') }}</p>
                <p class="mono mt-0.5 truncate text-[12px] text-slate-200">{{ stats?.info?.KernelVersion ?? '—' }}</p>
              </div>
            </div>
          </section>

          <section class="glass-soft p-4">
            <h2 class="mb-3 text-sm font-bold text-white">{{ t('hosts.detail.connection.title') }}</h2>
            <dl class="space-y-2 text-[12.5px]">
              <div class="flex items-center justify-between gap-2">
                <dt class="text-slate-500">{{ t('hosts.detail.connection.type') }}</dt>
                <dd class="font-semibold text-slate-200">
                  {{ host.kind === 'local' ? t('hosts.common.localEngine') : t('hosts.common.sshTunnel') }}
                </dd>
              </div>
              <div v-if="host.kind === 'ssh'" class="flex items-center justify-between gap-2">
                <dt class="text-slate-500">{{ t('hosts.detail.connection.endpoint') }}</dt>
                <dd class="mono truncate font-semibold text-slate-200" dir="ltr">{{ host.sshUser }}@{{ host.sshHost }}:{{ host.sshPort ?? 22 }}</dd>
              </div>
              <div v-if="host.kind === 'ssh'" class="flex items-center justify-between gap-2">
                <dt class="text-slate-500">{{ t('hosts.detail.connection.authentication') }}</dt>
                <dd class="font-semibold text-slate-200">
                  {{ host.authType === 'key' ? t('hosts.common.privateKey') : t('hosts.common.password') }}
                </dd>
              </div>
              <div v-if="host.kind === 'ssh'" class="flex items-center justify-between gap-2">
                <dt class="text-slate-500">{{ t('hosts.detail.connection.hostKey') }}</dt>
                <dd class="font-semibold" :class="host.hostFingerprint ? 'text-emerald-300' : 'text-amber-300'">
                  {{ host.hostFingerprint ? t('hosts.detail.connection.pinned') : t('hosts.detail.connection.notPinned') }}
                </dd>
              </div>
              <div v-else class="flex items-center justify-between gap-2">
                <dt class="text-slate-500">{{ t('hosts.detail.connection.endpoint') }}</dt>
                <dd class="mono truncate font-semibold text-slate-200" dir="ltr">
                  {{ host.dockerHost || t('hosts.detail.connection.defaultSocket') }}
                </dd>
              </div>
              <div class="flex items-center justify-between gap-2">
                <dt class="text-slate-500">{{ t('hosts.detail.connection.added') }}</dt>
                <dd class="font-semibold text-slate-200">{{ new Date(host.createdAt).toLocaleDateString() }}</dd>
              </div>
            </dl>
            <p
              v-if="summary && !summary.online && summary.error"
              class="mt-3 max-h-28 overflow-auto rounded-xl border border-rose-400/20 bg-rose-400/10 px-3 py-2 text-[11.5px] leading-relaxed text-rose-200"
            >
              {{ summary.error }}
            </p>
          </section>
        </div>
      </div>

      <!-- Panels -->
      <ContainersPanel v-else-if="tab === 'containers'" :host-id="hostId" />
      <ImagesPanel v-else-if="tab === 'images'" :host-id="hostId" />
      <StoragePanel v-else-if="tab === 'storage'" :host-id="hostId" />
      <SystemPanel v-else-if="tab === 'system'" :host-id="hostId" @refreshed="loadStats" />

      <HostFormModal :open="editOpen" :host="host" @close="editOpen = false" @saved="onSaved" />
    </template>
  </div>
</template>

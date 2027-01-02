<script setup lang="ts">
/**
 * @file Hosts inventory view listing every Docker connection as a bento card.
 *
 * Shows local and SSH hosts with live online status, Docker version and
 * connection metadata. Supports adding, editing, deleting and opening hosts in
 * the MDI workspace, and keeps host summaries fresh while mounted.
 *
 * @module views/HostsView
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:25:00Z
 *
 * @changelog
 *   - 2027-01-01T11:25:00Z | by AI Agent | Required typing the host name in the delete confirmation dialog
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized hosts inventory view strings to Arabic and added RTL-safe layout classes
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created hosts inventory view with live status cards, add/edit modal and delete flow
 */
import { onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import {
  mdiCircleSmall,
  mdiDocker,
  mdiKey,
  mdiLaptop,
  mdiLock,
  mdiPencil,
  mdiPlus,
  mdiRefresh,
  mdiServerNetwork,
  mdiTrashCanOutline,
} from '@mdi/js'
import HostFormModal from '@/components/HostFormModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import type { Host } from '@/lib/types'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const router = useRouter()
const app = useAppStore()
const ui = useUiStore()
const { t } = useI18n()

/** Whether the add/edit modal is visible. */
const formOpen = ref(false)
/** Host being edited, or null when adding. */
const editing = ref<Host | null>(null)

/**
 * Opens the host form in create mode.
 *
 * @returns {void}
 */
function addHost(): void {
  editing.value = null
  formOpen.value = true
}

/**
 * Opens the host form in edit mode.
 *
 * @param {Host} host - Host to edit.
 * @returns {void}
 */
function editHost(host: Host): void {
  editing.value = host
  formOpen.value = true
}

/**
 * Navigates to a host's detail workspace.
 *
 * @param {string} id - Host identifier.
 * @returns {Promise<void>} Resolves after navigation.
 */
async function openHost(id: string): Promise<void> {
  await router.push(`/hosts/${id}`)
}

/**
 * Refreshes host list and availability summaries.
 *
 * @returns {Promise<void>} Resolves when refreshed.
 */
async function refresh(): Promise<void> {
  try {
    await app.loadHosts()
    await app.refreshSummaries()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : String(e), 'error')
  }
}

/**
 * Handles a saved host by reloading and probing it.
 *
 * @param {Host} host - Saved host record.
 * @returns {Promise<void>} Resolves when state is updated.
 */
async function onSaved(host: Host): Promise<void> {
  await refresh()
  void app.refreshSummary(host.id)
}

/**
 * Confirms and deletes a host with all related projects and stacks.
 *
 * @param {Host} host - Host to delete.
 * @returns {Promise<void>} Resolves when deleted.
 */
async function removeHost(host: Host): Promise<void> {
  const ok = await ui.confirm({
    title: t('hosts.list.deleteConfirmTitle', { name: host.name }),
    message: t('hosts.list.deleteConfirmMessage'),
    confirmLabel: t('hosts.list.deleteTitle'),
    requireText: host.name,
  })
  if (!ok) return
  try {
    await api.deleteHost(host.id)
    ui.toast(t('hosts.list.deleted', { name: host.name }), 'success')
    await refresh()
    void app.loadProjects()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : String(e), 'error')
  }
}

/**
 * Produces a compact connection summary line for a host card.
 *
 * @param {Host} host - Host record.
 * @returns {string} Connection target text.
 */
function targetOf(host: Host): string {
  if (host.kind === 'local') return host.dockerHost || t('hosts.common.localSocket')
  const port = host.sshPort && host.sshPort !== 22 ? `:${host.sshPort}` : ''
  return `${host.sshUser ?? 'user'}@${host.sshHost ?? 'host'}${port}`
}

onMounted(async () => {
  try {
    await app.loadHosts()
    void app.refreshSummaries()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : String(e), 'error')
  }
})
</script>

<template>
  <div class="fade-up space-y-4 pb-2">
    <!-- Header -->
    <section class="glass flex flex-wrap items-center gap-4 p-5">
      <div class="accent-grad flex h-12 w-12 flex-none items-center justify-center rounded-2xl text-slate-950">
        <MdiIcon :path="mdiServerNetwork" :size="26" />
      </div>
      <div class="min-w-0 flex-1">
        <h1 class="text-xl font-extrabold tracking-tight text-white">{{ t('hosts.list.title') }}</h1>
        <p class="mt-0.5 text-sm text-slate-400">
          {{ t('hosts.list.subtitle') }}
        </p>
      </div>
      <button class="btn" type="button" @click="refresh">
        <MdiIcon :path="mdiRefresh" :size="16" />
        {{ t('common.actions.refresh') }}
      </button>
      <button class="btn btn-primary" type="button" @click="addHost">
        <MdiIcon :path="mdiPlus" :size="17" />
        {{ t('hosts.list.addHost') }}
      </button>
    </section>

    <!-- Empty state -->
    <section v-if="app.hosts.length === 0" class="glass flex flex-col items-center justify-center gap-4 px-6 py-16 text-center">
      <div class="glass-soft flex h-16 w-16 items-center justify-center text-slate-400">
        <MdiIcon :path="mdiDocker" :size="34" />
      </div>
      <div>
        <h2 class="text-lg font-bold text-white">{{ t('hosts.list.emptyTitle') }}</h2>
        <p class="mx-auto mt-1 max-w-md text-sm text-slate-400">
          {{ t('hosts.list.emptyText') }}
        </p>
      </div>
      <button class="btn btn-primary" type="button" @click="addHost">
        <MdiIcon :path="mdiPlus" :size="17" />
        {{ t('hosts.list.addFirst') }}
      </button>
    </section>

    <!-- Host grid -->
    <section v-else class="grid grid-cols-1 gap-4 xl:grid-cols-2">
      <article
        v-for="host in app.hosts"
        :key="host.id"
        class="glass glass-hover group flex cursor-pointer flex-col gap-4 p-5"
        @click="openHost(host.id)"
      >
        <div class="flex items-start gap-3.5">
          <div
            class="flex h-12 w-12 flex-none items-center justify-center rounded-2xl border border-white/10"
            :class="host.kind === 'local' ? 'bg-sky-400/10 text-sky-300' : 'bg-violet-400/10 text-violet-300'"
          >
            <MdiIcon :path="host.kind === 'local' ? mdiLaptop : mdiDocker" :size="25" />
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2">
              <h2 class="truncate text-base font-bold text-white">{{ host.name }}</h2>
              <span class="pill" :class="host.kind === 'local' ? 'pill-info' : 'pill-accent'">
                {{ host.kind === 'local' ? t('hosts.common.local') : t('hosts.common.ssh') }}
              </span>
            </div>
            <p class="mono mt-1 truncate text-[12px] text-slate-400">{{ targetOf(host) }}</p>
          </div>
          <div class="flex flex-none items-center gap-1.5">
            <button
              class="btn btn-ghost btn-icon btn-sm"
              type="button"
              :title="t('hosts.list.editTitle')"
              @click.stop="editHost(host)"
            >
              <MdiIcon :path="mdiPencil" :size="16" />
            </button>
            <button
              class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
              type="button"
              :title="t('hosts.list.deleteTitle')"
              @click.stop="removeHost(host)"
            >
              <MdiIcon :path="mdiTrashCanOutline" :size="16" />
            </button>
          </div>
        </div>

        <div class="grid grid-cols-2 gap-2.5">
          <div class="glass-inset px-3 py-2.5">
            <p class="text-[10.5px] font-bold uppercase tracking-wider text-slate-500">{{ t('hosts.list.status') }}</p>
            <p class="mt-1 flex items-center gap-1.5 text-sm font-semibold">
              <template v-if="app.summaries[host.id]">
                <span
                  class="h-2 w-2 rounded-full"
                  :style="{
                    background: app.summaries[host.id].online ? '#34d399' : '#fb7185',
                    boxShadow: app.summaries[host.id].online ? '0 0 8px #34d399' : '0 0 8px #fb7185',
                  }"
                />
                <span :class="app.summaries[host.id].online ? 'text-emerald-300' : 'text-rose-300'">
                  {{ app.summaries[host.id].online ? t('common.status.online') : t('common.status.offline') }}
                </span>
              </template>
              <template v-else>
                <MdiIcon :path="mdiCircleSmall" :size="16" class="text-slate-500" />
                <span class="text-slate-400">{{ t('common.status.checking') }}</span>
              </template>
            </p>
          </div>
          <div class="glass-inset px-3 py-2.5">
            <p class="text-[10.5px] font-bold uppercase tracking-wider text-slate-500">{{ t('hosts.list.engine') }}</p>
            <p class="mono mt-1 truncate text-sm font-semibold text-slate-200">
              {{ app.summaries[host.id]?.version ? t('hosts.list.dockerVersion', { version: app.summaries[host.id]?.version }) : '—' }}
            </p>
          </div>
        </div>

        <div class="flex items-center gap-2 text-[11.5px] text-slate-400">
          <template v-if="host.kind === 'ssh'">
            <span class="chip chip-tag">
              <MdiIcon :path="host.authType === 'key' ? mdiKey : mdiLock" :size="13" />
              {{ host.authType === 'key' ? t('hosts.common.privateKey') : t('hosts.common.password') }}
            </span>
            <span class="chip chip-tag">
              {{ host.hostFingerprint ? t('hosts.list.keyPinned') : t('hosts.list.keyNotPinned') }}
            </span>
          </template>
          <template v-else>
            <span class="chip chip-tag">
              <MdiIcon :path="mdiCircleSmall" :size="13" />
              {{ t('hosts.list.managedLocally') }}
            </span>
          </template>
          <span class="ms-auto inline-flex items-center gap-1 font-semibold text-slate-500 transition group-hover:accent-text">
            {{ t('hosts.list.openWorkspace') }}
          </span>
        </div>

        <p
          v-if="app.summaries[host.id]?.online === false && app.summaries[host.id]?.error"
          class="truncate rounded-xl border border-rose-400/20 bg-rose-400/10 px-3 py-2 text-[11.5px] text-rose-200"
        >
          {{ app.summaries[host.id]?.error }}
        </p>
      </article>
    </section>

    <HostFormModal :open="formOpen" :host="editing" @close="formOpen = false" @saved="onSaved" />
  </div>
</template>

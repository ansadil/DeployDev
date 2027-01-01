<script setup lang="ts">
/**
 * @file Dashboard bento grid summarizing hosts, projects and recent deployments.
 *
 * The pinned home document of the MDI workspace: a hero card with quick actions,
 * fleet counters, a live host health list, project cards with last deployment
 * status and a recent deployment activity feed across every project.
 *
 * @module views/DashboardView
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized dashboard hero, counter, host and project panels and recent deployment feed, and switched the hero glow to logical positioning
 *   - 2027-01-01T10:35:10Z | by AI Agent | Opened the New project modal directly from dashboard project creation actions
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created dashboard bento grid with fleet stats, host health, projects and recent deployments
 */
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import {
  mdiArrowUpCircleOutline,
  mdiCubeOutline,
  mdiFolderOutline,
  mdiHistory,
  mdiLaptop,
  mdiLayersOutline,
  mdiPlus,
  mdiRefresh,
  mdiRocketLaunchOutline,
  mdiServerNetwork,
} from '@mdi/js'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import StatusPill from '@/components/ui/StatusPill.vue'
import { actionLabel, formatDuration, timeAgo } from '@/lib/format'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

const router = useRouter()
const app = useAppStore()
const ui = useUiStore()
const { t } = useI18n()

/** Whether a full dashboard refresh is running. */
const refreshing = ref(false)

/** Number of hosts whose last probe succeeded. */
const onlineCount = computed(
  () => app.hosts.filter((h) => app.summaries[h.id]?.online).length,
)

/** Total services across every project. */
const serviceCount = computed(() => app.projects.reduce((sum, p) => sum + p.services.length, 0))

/** Total env files across every project. */
const envCount = computed(() => app.projects.reduce((sum, p) => sum + p.envFiles.length, 0))

/** Successful recent deployments count. */
const successCount = computed(
  () => app.recentDeployments.filter((d) => d.status === 'success').length,
)

/** First six projects ordered by most recent update. */
const topProjects = computed(() =>
  [...app.projects]
    .sort((a, b) => (a.updatedAt < b.updatedAt ? 1 : -1))
    .slice(0, 5),
)

/** First six recent deployments. */
const recent = computed(() => app.recentDeployments.slice(0, 8))

/**
 * Refreshes all dashboard data sources.
 *
 * @returns {Promise<void>} Resolves when everything is reloaded.
 */
async function refresh(): Promise<void> {
  refreshing.value = true
  try {
    await Promise.all([
      app.loadHosts(),
      app.loadProjects(),
      app.loadRecent(12),
      app.loadSettings(),
    ])
    await app.refreshSummaries()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    refreshing.value = false
  }
}

/**
 * Navigates to the hosts inventory.
 *
 * @returns {Promise<void>} Resolves after navigation.
 */
async function goHosts(): Promise<void> {
  await router.push('/hosts')
}

/**
 * Navigates to the projects inventory.
 *
 * @returns {Promise<void>} Resolves after navigation.
 */
async function goProjects(): Promise<void> {
  await router.push('/projects')
}

/**
 * Opens the projects view with the create-project modal active.
 *
 * @returns {Promise<void>} Resolves after navigation.
 */
async function newProject(): Promise<void> {
  await router.push({ path: '/projects', query: { create: '1' } })
}

/**
 * Opens a project workspace.
 *
 * @param {string} id - Project identifier.
 * @returns {Promise<void>} Resolves after navigation.
 */
async function openProject(id: string): Promise<void> {
  await router.push(`/projects/${id}`)
}

/**
 * Opens a host workspace.
 *
 * @param {string} id - Host identifier.
 * @returns {Promise<void>} Resolves after navigation.
 */
async function openHost(id: string): Promise<void> {
  await router.push(`/hosts/${id}`)
}

onMounted(async () => {
  try {
    await Promise.all([app.loadHosts(), app.loadProjects(), app.loadRecent(12)])
    void app.refreshSummaries()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
})
</script>

<template>
  <div class="fade-up space-y-4 pb-2">
    <!-- Row 1: hero + stats -->
    <section class="grid grid-cols-1 gap-4 xl:grid-cols-12">
      <article class="glass relative flex flex-col justify-between gap-6 overflow-hidden p-6 xl:col-span-8">
        <div
          class="pointer-events-none absolute -end-24 -top-24 h-72 w-72 rounded-full opacity-25 blur-3xl"
          style="background: radial-gradient(circle, var(--accent), transparent 70%)"
        />
        <div class="relative">
          <span class="pill pill-accent">
            <MdiIcon :path="mdiRocketLaunchOutline" :size="12" />
            {{ t('dashboard.hero.badge') }}
          </span>
          <h1 class="mt-4 max-w-xl text-[28px] font-extrabold leading-tight tracking-tight text-white">
            {{ t('dashboard.hero.title') }}
          </h1>
          <p class="mt-2 max-w-xl text-sm leading-relaxed text-slate-400">
            {{ t('dashboard.hero.subtitle') }}
          </p>
        </div>
        <div class="relative flex flex-wrap items-center gap-2.5">
          <button class="btn btn-primary" type="button" @click="newProject">
            <MdiIcon :path="mdiPlus" :size="17" />
            {{ t('dashboard.hero.newProject') }}
          </button>
          <button class="btn" type="button" @click="goHosts">
            <MdiIcon :path="mdiServerNetwork" :size="17" />
            {{ t('dashboard.hero.manageHosts') }}
          </button>
          <button class="btn btn-ghost" type="button" :disabled="refreshing" @click="refresh">
            <MdiIcon :path="mdiRefresh" :size="16" :class="{ spin: refreshing }" />
            {{ t('dashboard.hero.refreshEverything') }}
          </button>
        </div>
      </article>

      <div class="grid grid-cols-2 gap-4 xl:col-span-4">
        <article class="glass glass-hover flex flex-col justify-between gap-3 p-4">
          <div class="flex items-center justify-between">
            <span class="text-[10.5px] font-bold uppercase tracking-[0.12em] text-slate-500">{{ t('dashboard.stats.hostsOnline') }}</span>
            <MdiIcon :path="mdiServerNetwork" :size="19" class="accent-text" />
          </div>
          <p class="text-3xl font-extrabold tracking-tight text-white">
            {{ onlineCount }}<span class="text-lg font-bold text-slate-500">/{{ app.hosts.length }}</span>
          </p>
          <p class="text-[11.5px] text-slate-400">{{ t('dashboard.stats.enginesResponding') }}</p>
        </article>

        <article class="glass glass-hover flex flex-col justify-between gap-3 p-4">
          <div class="flex items-center justify-between">
            <span class="text-[10.5px] font-bold uppercase tracking-[0.12em] text-slate-500">{{ t('dashboard.stats.projects') }}</span>
            <MdiIcon :path="mdiLayersOutline" :size="19" class="text-violet-300" />
          </div>
          <p class="text-3xl font-extrabold tracking-tight text-white">{{ app.projects.length }}</p>
          <p class="text-[11.5px] text-slate-400">{{ t('dashboard.stats.servicesDefined', { count: serviceCount }) }}</p>
        </article>

        <article class="glass glass-hover flex flex-col justify-between gap-3 p-4">
          <div class="flex items-center justify-between">
            <span class="text-[10.5px] font-bold uppercase tracking-[0.12em] text-slate-500">{{ t('dashboard.stats.envFiles') }}</span>
            <MdiIcon :path="mdiFolderOutline" :size="19" class="text-sky-300" />
          </div>
          <p class="text-3xl font-extrabold tracking-tight text-white">{{ envCount }}</p>
          <p class="text-[11.5px] text-slate-400">{{ t('dashboard.stats.variantsReady') }}</p>
        </article>

        <article class="glass glass-hover flex flex-col justify-between gap-3 p-4">
          <div class="flex items-center justify-between">
            <span class="text-[10.5px] font-bold uppercase tracking-[0.12em] text-slate-500">{{ t('dashboard.stats.recentWins') }}</span>
            <MdiIcon :path="mdiArrowUpCircleOutline" :size="19" class="text-emerald-300" />
          </div>
          <p class="text-3xl font-extrabold tracking-tight text-white">
            {{ successCount }}<span class="text-lg font-bold text-slate-500">/{{ app.recentDeployments.length }}</span>
          </p>
          <p class="text-[11.5px] text-slate-400">{{ t('dashboard.stats.successfulOps') }}</p>
        </article>
      </div>
    </section>

    <!-- Row 2: hosts + projects -->
    <section class="grid grid-cols-1 gap-4 xl:grid-cols-12">
      <!-- Hosts -->
      <article class="glass flex flex-col gap-3 p-5 xl:col-span-5">
        <header class="flex items-center gap-2.5">
          <div class="accent-grad flex h-9 w-9 items-center justify-center rounded-xl text-slate-950">
            <MdiIcon :path="mdiServerNetwork" :size="19" />
          </div>
          <div class="min-w-0 flex-1">
            <h2 class="text-sm font-bold text-white">{{ t('dashboard.hosts.title') }}</h2>
            <p class="text-[11.5px] text-slate-400">{{ t('dashboard.hosts.subtitle') }}</p>
          </div>
          <button class="btn btn-ghost btn-sm" type="button" @click="goHosts">{{ t('dashboard.hosts.viewAll') }}</button>
        </header>

        <div v-if="app.hosts.length === 0" class="glass-inset flex flex-col items-center gap-2 px-4 py-8 text-center">
          <MdiIcon :path="mdiServerNetwork" :size="28" class="text-slate-500" />
          <p class="text-sm font-semibold text-slate-300">{{ t('dashboard.hosts.emptyTitle') }}</p>
          <p class="max-w-xs text-xs leading-relaxed text-slate-500">
            {{ t('dashboard.hosts.emptyHint') }}
          </p>
          <button class="btn btn-primary btn-sm mt-1" type="button" @click="goHosts">
            <MdiIcon :path="mdiPlus" :size="15" />
            {{ t('dashboard.hosts.addHost') }}
          </button>
        </div>

        <div v-else class="space-y-2">
          <div
            v-for="host in app.hosts"
            :key="host.id"
            class="data-row data-row-tight cursor-pointer"
            role="button"
            tabindex="0"
            @click="openHost(host.id)"
            @keydown.enter="openHost(host.id)"
          >
            <div
              class="flex h-9 w-9 flex-none items-center justify-center rounded-xl border border-white/10"
              :class="host.kind === 'local' ? 'bg-sky-400/10 text-sky-300' : 'bg-violet-400/10 text-violet-300'"
            >
              <MdiIcon :path="host.kind === 'local' ? mdiLaptop : mdiServerNetwork" :size="18" />
            </div>
            <div class="min-w-0 flex-1">
              <p class="truncate text-[13px] font-bold text-white">{{ host.name }}</p>
              <p class="mono truncate text-[11px] text-slate-500">
                {{ host.kind === 'local' ? host.dockerHost || t('dashboard.hosts.localSocket') : `${host.sshUser}@${host.sshHost}` }}
              </p>
            </div>
            <StatusPill
              v-if="app.summaries[host.id]"
              :state="app.summaries[host.id].online ? 'online' : 'offline'"
              :label="app.summaries[host.id].online ? `v${app.summaries[host.id].version ?? '?'}` : t('common.status.offline')"
            />
            <span v-else class="pill pill-sm">{{ t('dashboard.hosts.checking') }}</span>
          </div>
        </div>
      </article>

      <!-- Projects -->
      <article class="glass flex flex-col gap-3 p-5 xl:col-span-7">
        <header class="flex items-center gap-2.5">
          <div class="accent-grad flex h-9 w-9 items-center justify-center rounded-xl text-slate-950">
            <MdiIcon :path="mdiLayersOutline" :size="19" />
          </div>
          <div class="min-w-0 flex-1">
            <h2 class="text-sm font-bold text-white">{{ t('dashboard.projects.title') }}</h2>
            <p class="text-[11.5px] text-slate-400">{{ t('dashboard.projects.subtitle') }}</p>
          </div>
          <button class="btn btn-ghost btn-sm" type="button" @click="goProjects">{{ t('dashboard.projects.viewAll') }}</button>
        </header>

        <div v-if="app.projects.length === 0" class="glass-inset flex flex-col items-center gap-2 px-4 py-8 text-center">
          <MdiIcon :path="mdiRocketLaunchOutline" :size="28" class="text-slate-500" />
          <p class="text-sm font-semibold text-slate-300">{{ t('dashboard.projects.emptyTitle') }}</p>
          <p class="max-w-sm text-xs leading-relaxed text-slate-500">
            {{ t('dashboard.projects.emptyHint') }}
          </p>
          <button class="btn btn-primary btn-sm mt-1" type="button" @click="newProject">
            <MdiIcon :path="mdiPlus" :size="15" />
            {{ t('dashboard.projects.createProject') }}
          </button>
        </div>

        <div v-else class="space-y-2">
          <div
            v-for="project in topProjects"
            :key="project.id"
            class="data-row cursor-pointer"
            role="button"
            tabindex="0"
            @click="openProject(project.id)"
            @keydown.enter="openProject(project.id)"
          >
            <div class="accent-grad flex h-9 w-9 flex-none items-center justify-center rounded-xl text-slate-950">
              <MdiIcon :path="mdiRocketLaunchOutline" :size="18" />
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <p class="truncate text-[13px] font-bold text-white">{{ project.name }}</p>
                <StatusPill
                  v-if="project.lastDeployment"
                  :state="project.lastDeployment.status"
                />
              </div>
              <p class="mt-0.5 flex flex-wrap items-center gap-x-2 text-[11px] text-slate-500">
                <span class="inline-flex items-center gap-1">
                  <MdiIcon :path="mdiCubeOutline" :size="12" />
                  {{ t('dashboard.projects.servicesCount', { count: project.services.length }) }}
                </span>
                <span>· {{ app.hostName(project.hostId) }}</span>
                <span v-if="project.lastDeployment">
                  · {{ actionLabel(project.lastDeployment.action) }} {{ timeAgo(project.lastDeployment.startedAt) }}
                </span>
              </p>
            </div>
            <div class="hidden flex-none flex-wrap items-center justify-end gap-1 sm:flex">
              <span v-for="svc in project.services.slice(0, 3)" :key="svc.name" class="chip chip-tag">{{ svc.name }}</span>
              <span v-if="project.services.length > 3" class="chip chip-tag">+{{ project.services.length - 3 }}</span>
            </div>
          </div>
        </div>
      </article>
    </section>

    <!-- Row 3: recent deployments -->
    <section class="glass flex flex-col gap-3 p-5">
      <header class="flex items-center gap-2.5">
        <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-violet-400/10 text-violet-300">
          <MdiIcon :path="mdiHistory" :size="19" />
        </div>
        <div class="min-w-0 flex-1">
          <h2 class="text-sm font-bold text-white">{{ t('dashboard.recent.title') }}</h2>
          <p class="text-[11.5px] text-slate-400">{{ t('dashboard.recent.subtitle') }}</p>
        </div>
        <button class="btn btn-ghost btn-icon btn-sm" type="button" :title="t('dashboard.recent.refreshTitle')" @click="refresh">
          <MdiIcon :path="mdiRefresh" :size="15" :class="{ spin: refreshing }" />
        </button>
      </header>

      <div v-if="recent.length === 0" class="glass-inset flex flex-col items-center gap-2 px-4 py-8 text-center">
        <MdiIcon :path="mdiHistory" :size="26" class="text-slate-500" />
        <p class="text-sm font-semibold text-slate-300">{{ t('dashboard.recent.emptyTitle') }}</p>
        <p class="text-xs text-slate-500">{{ t('dashboard.recent.emptyHint') }}</p>
      </div>

      <div v-else class="grid grid-cols-1 gap-2 2xl:grid-cols-2">
        <div
          v-for="dep in recent"
          :key="dep.id"
          class="data-row data-row-tight cursor-pointer"
          role="button"
          tabindex="0"
          @click="openProject(dep.projectId)"
          @keydown.enter="openProject(dep.projectId)"
        >
          <div class="flex h-8 w-8 flex-none items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-slate-300">
            <MdiIcon :path="mdiHistory" :size="16" />
          </div>
          <div class="min-w-0 flex-1">
            <p class="truncate text-[12.5px] font-bold text-white">
              {{ dep.projectName || app.projects.find((p) => p.id === dep.projectId)?.name || t('dashboard.projects.fallbackName') }}
              <span class="font-medium text-slate-400"> · {{ actionLabel(dep.action) }}</span>
              <span v-if="dep.service" class="accent-text"> · {{ dep.service }}</span>
            </p>
            <p class="mt-0.5 truncate text-[11px] text-slate-500">
              {{ timeAgo(dep.startedAt) }} · {{ formatDuration(dep.durationMs) }}
              <span v-if="dep.error"> · {{ dep.error }}</span>
            </p>
          </div>
          <StatusPill :state="dep.status" />
        </div>
      </div>
    </section>
  </div>
</template>

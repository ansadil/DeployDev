<script setup lang="ts">
/**
 * @file Projects inventory view listing deployment projects as bento cards.
 *
 * Shows every project with its target host, service summary, latest deployment
 * status and quick actions to open the workspace, edit or delete. Supports
 * searching, creating projects (also via the `?create=1` query from the
 * sidebar quick action) and reflects host availability.
 *
 * @module views/ProjectsView
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:25:00Z
 *
 * @changelog
 *   - 2027-01-01T11:25:00Z | by AI Agent | Required typing the project name in the delete confirmation dialog
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized ProjectsView strings to Arabic and added RTL-safe layout classes
 *   - 2027-01-01T10:35:10Z | by AI Agent | Reacted to create query changes so the sidebar New project action also opens the modal when already on the projects list
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created projects inventory view with search, deployment status cards and create/edit/delete flows
 */
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import {
  mdiCubeOutline,
  mdiLayersOutline,
  mdiMagnify,
  mdiPencil,
  mdiPlus,
  mdiRefresh,
  mdiRocketLaunchOutline,
  mdiServerNetwork,
  mdiTrashCanOutline,
} from '@mdi/js'
import ProjectFormModal from '@/components/ProjectFormModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import StatusPill from '@/components/ui/StatusPill.vue'
import * as api from '@/lib/api'
import { actionLabel, formatDuration, timeAgo } from '@/lib/format'
import type { Project } from '@/lib/types'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'
import { useWorkspaceStore } from '@/stores/workspace'

const route = useRoute()
const router = useRouter()
const { t } = useI18n()
const app = useAppStore()
const ui = useUiStore()
const workspace = useWorkspaceStore()

/** Whether the create/edit modal is open. */
const formOpen = ref(false)
/** Project being edited, or null when creating. */
const editing = ref<Project | null>(null)
/** Free text search query. */
const query = ref('')
/** Whether the initial load is running. */
const loading = ref(true)

/** Projects matching the search query. */
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return app.projects
  return app.projects.filter(
    (p) =>
      p.name.toLowerCase().includes(q) ||
      p.slug.toLowerCase().includes(q) ||
      p.description.toLowerCase().includes(q) ||
      app.hostName(p.hostId).toLowerCase().includes(q),
  )
})

/** Aggregate counts displayed in the header. */
const totals = computed(() => ({
  services: app.projects.reduce((sum, p) => sum + p.services.length, 0),
  envFiles: app.projects.reduce((sum, p) => sum + p.envFiles.length, 0),
}))

/**
 * Localized header summary combining project, service and env file counts.
 *
 * @returns {string} Summary line shown under the view title.
 */
const summaryText = computed(() => {
  const projectCount = app.projects.length
  const serviceCount = totals.value.services
  const envCount = totals.value.envFiles
  const projectsLabel =
    projectCount === 1
      ? t('projects.view.projectOne', { n: projectCount })
      : t('projects.view.projectMany', { n: projectCount })
  const servicesLabel =
    serviceCount === 1
      ? t('projects.view.serviceOne', { n: serviceCount })
      : t('projects.view.serviceMany', { n: serviceCount })
  const envFilesLabel =
    envCount === 1 ? t('projects.view.envFileOne', { n: envCount }) : t('projects.view.envFileMany', { n: envCount })
  return t('projects.view.summary', {
    projects: projectsLabel,
    services: servicesLabel,
    envFiles: envFilesLabel,
  })
})

/**
 * Loads projects and hosts from the backend.
 *
 * @returns {Promise<void>} Resolves when loaded.
 */
async function load(): Promise<void> {
  loading.value = true
  try {
    await Promise.all([app.loadProjects(), app.hosts.length ? Promise.resolve() : app.loadHosts()])
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    loading.value = false
  }
}

/**
 * Opens the create-project modal.
 *
 * @returns {void}
 */
function openCreate(): void {
  editing.value = null
  formOpen.value = true
}

/**
 * Opens the edit-project modal.
 *
 * @param {Project} project - Project to edit.
 * @returns {void}
 */
function openEdit(project: Project): void {
  editing.value = project
  formOpen.value = true
}

/**
 * Navigates to a project's deployment workspace.
 *
 * @param {string} id - Project identifier.
 * @returns {Promise<void>} Resolves after navigation.
 */
async function openProject(id: string): Promise<void> {
  await router.push(`/projects/${id}`)
}

/**
 * Handles a saved project from the modal.
 *
 * @param {Project} project - Created or updated project.
 * @returns {Promise<void>} Resolves when lists are refreshed.
 */
async function onSaved(project: Project): Promise<void> {
  await app.loadProjects()
  if (!editing.value) {
    await router.push(`/projects/${project.id}`)
  }
}

/**
 * Confirms and deletes a project, closing its workspace tab if open.
 *
 * @param {Project} project - Project to delete.
 * @returns {Promise<void>} Resolves when deleted.
 */
async function remove(project: Project): Promise<void> {
  const ok = await ui.confirm({
    title: t('projects.view.deleteConfirmTitle', { name: project.name }),
    message: t('projects.view.deleteConfirmMessage'),
    confirmLabel: t('projects.view.deleteConfirmLabel'),
    requireText: project.name,
  })
  if (!ok) return
  try {
    await api.deleteProject(project.id)
    const path = `/projects/${project.id}`
    if (workspace.tabs.some((tab) => tab.path === path)) {
      await workspace.close(path, router)
    }
    ui.toast(t('projects.view.deletedToast', { name: project.name }), 'success')
    await app.loadProjects()
    void app.loadRecent()
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  }
}

onMounted(async () => {
  await load()
  if (route.query.create === '1') {
    openCreate()
    void router.replace({ path: '/projects' })
  }
})

watch(
  () => route.query.create,
  (value) => {
    if (value !== '1') return
    openCreate()
    void router.replace({ path: '/projects' })
  },
)
</script>

<template>
  <div class="fade-up space-y-4 pb-2">
    <!-- Header -->
    <section class="glass flex flex-wrap items-center gap-4 p-5">
      <div class="accent-grad flex h-12 w-12 flex-none items-center justify-center rounded-2xl text-slate-950">
        <MdiIcon :path="mdiLayersOutline" :size="26" />
      </div>
      <div class="min-w-0 flex-1">
        <h1 class="text-xl font-extrabold tracking-tight text-white">{{ t('projects.view.title') }}</h1>
        <p class="mt-0.5 text-sm text-slate-400">{{ summaryText }}</p>
      </div>
      <button class="btn" type="button" @click="load">
        <MdiIcon :path="mdiRefresh" :size="16" :class="{ spin: loading }" />
        {{ t('common.actions.refresh') }}
      </button>
      <button class="btn btn-primary" type="button" @click="openCreate">
        <MdiIcon :path="mdiPlus" :size="17" />
        {{ t('common.shell.newProject') }}
      </button>
    </section>

    <!-- Search -->
    <section v-if="app.projects.length > 0" class="glass-soft flex items-center gap-3 px-3.5 py-2.5">
      <MdiIcon :path="mdiMagnify" :size="18" class="flex-none text-slate-500" />
      <input v-model="query" class="min-w-0 flex-1 border-0 bg-transparent text-sm text-slate-100 outline-none placeholder:text-slate-500" :placeholder="t('projects.view.searchPlaceholder')" />
      <span class="flex-none text-[11.5px] font-semibold text-slate-500">{{ t('projects.view.shown', { count: filtered.length }) }}</span>
    </section>

    <!-- Loading -->
    <section v-if="loading && app.projects.length === 0" class="glass flex items-center justify-center gap-2 py-16 text-sm text-slate-400">
      <MdiIcon :path="mdiRefresh" :size="18" class="spin" />
      {{ t('projects.view.loading') }}
    </section>

    <!-- Empty state -->
    <section v-else-if="app.projects.length === 0" class="glass flex flex-col items-center justify-center gap-4 px-6 py-16 text-center">
      <div class="glass-soft flex h-16 w-16 items-center justify-center text-slate-400">
        <MdiIcon :path="mdiRocketLaunchOutline" :size="34" />
      </div>
      <div>
        <h2 class="text-lg font-bold text-white">{{ t('projects.view.emptyTitle') }}</h2>
        <p class="mx-auto mt-1 max-w-md text-sm leading-relaxed text-slate-400">
          {{ t('projects.view.emptyBody') }}
        </p>
      </div>
      <button class="btn btn-primary" type="button" :disabled="app.hosts.length === 0" @click="openCreate">
        <MdiIcon :path="mdiPlus" :size="17" />
        {{ t('projects.view.createFirst') }}
      </button>
      <p v-if="app.hosts.length === 0" class="text-xs text-amber-300">
        {{ t('projects.view.addHostFirst') }}
      </p>
    </section>

    <!-- Grid -->
    <section v-else-if="filtered.length === 0" class="glass-soft flex flex-col items-center gap-2 py-12 text-center">
      <MdiIcon :path="mdiMagnify" :size="28" class="text-slate-500" />
      <p class="text-sm font-semibold text-slate-300">{{ t('projects.view.noMatch', { query }) }}</p>
    </section>

    <section v-else class="grid grid-cols-1 gap-4 xl:grid-cols-2">
      <article
        v-for="project in filtered"
        :key="project.id"
        class="glass glass-hover group flex cursor-pointer flex-col gap-4 p-5"
        @click="openProject(project.id)"
      >
        <div class="flex items-start gap-3.5">
          <div
            class="accent-grad flex h-12 w-12 flex-none items-center justify-center rounded-2xl text-slate-950"
            style="box-shadow: 0 10px 26px -12px var(--accent)"
          >
            <MdiIcon :path="mdiRocketLaunchOutline" :size="24" />
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <h2 class="truncate text-base font-bold text-white">{{ project.name }}</h2>
              <span class="pill pill-accent pill-sm">{{ project.slug }}</span>
              <StatusPill
                v-if="project.lastDeployment"
                :state="project.lastDeployment.status"
                :label="project.lastDeployment.status"
              />
              <span v-else class="pill pill-sm">{{ t('projects.view.neverDeployed') }}</span>
            </div>
            <p class="mt-1 line-clamp-1 text-[12.5px] text-slate-400">
              {{ project.description || t('projects.view.noDescription') }}
            </p>
            <p class="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11.5px] text-slate-500">
              <span class="inline-flex items-center gap-1">
                <MdiIcon :path="mdiServerNetwork" :size="13" />
                {{ app.hostName(project.hostId) }}
              </span>
              <span
                v-if="app.summaries[project.hostId]"
                class="inline-flex items-center gap-1"
                :class="app.summaries[project.hostId].online ? 'text-emerald-400/90' : 'text-rose-400/90'"
              >
                · {{ t(app.summaries[project.hostId].online ? 'projects.view.online' : 'projects.view.offline') }}
              </span>
              <span class="mono truncate">· {{ project.workDir }}</span>
            </p>
          </div>
          <div class="flex flex-none items-center gap-1.5">
            <button class="btn btn-ghost btn-icon btn-sm" type="button" :title="t('projects.view.editTitle')" @click.stop="openEdit(project)">
              <MdiIcon :path="mdiPencil" :size="16" />
            </button>
            <button
              class="btn btn-ghost btn-danger-ghost btn-icon btn-sm"
              type="button"
              :title="t('projects.view.deleteTitle')"
              @click.stop="remove(project)"
            >
              <MdiIcon :path="mdiTrashCanOutline" :size="16" />
            </button>
          </div>
        </div>

        <div class="flex flex-wrap items-center gap-1.5">
          <span v-for="svc in project.services.slice(0, 6)" :key="svc.name" class="chip chip-tag">
            <MdiIcon :path="mdiCubeOutline" :size="12" />
            {{ svc.name }}
          </span>
          <span v-if="project.services.length > 6" class="chip chip-tag">+{{ project.services.length - 6 }}</span>
          <span v-if="project.services.length === 0" class="chip chip-tag text-slate-500">{{ t('projects.view.noServices') }}</span>
        </div>

        <div class="flex items-center gap-2 border-t border-white/[0.06] pt-3 text-[11.5px] text-slate-400">
          <template v-if="project.lastDeployment">
            <span class="font-semibold text-slate-300">{{ actionLabel(project.lastDeployment.action) }}</span>
            <span>· {{ timeAgo(project.lastDeployment.startedAt) }}</span>
            <span>· {{ formatDuration(project.lastDeployment.durationMs) }}</span>
          </template>
          <span v-else>{{ t('projects.view.readyFirstDeploy') }}</span>
          <span class="ms-auto inline-flex items-center gap-1 font-semibold text-slate-500 transition group-hover:accent-text">
            {{ t('projects.view.openWorkspace') }}
          </span>
        </div>
      </article>
    </section>

    <ProjectFormModal :open="formOpen" :project="editing" @close="formOpen = false" @saved="onSaved" />
  </div>
</template>

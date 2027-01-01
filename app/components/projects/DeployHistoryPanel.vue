<script setup lang="ts">
/**
 * @file Deployment history panel for a project.
 *
 * Lists recorded deployments newest first with action, target service, status,
 * duration and error summary. Selecting a row loads its captured log into the
 * shared log modal. Reloads whenever the parent bumps `refreshKey`.
 *
 * @module components/projects/DeployHistoryPanel
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T08:00:00Z
 *
 * @changelog
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized DeployHistoryPanel strings to Arabic and added RTL-safe layout classes
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created deployment history panel with status rows, duration and captured log viewer
 */
import { onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiConsole, mdiHistory, mdiRefresh } from '@mdi/js'
import LogModal from '@/components/ui/LogModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import StatusPill from '@/components/ui/StatusPill.vue'
import { showStaticLog, useOperation } from '@/composables/useOperation'
import * as api from '@/lib/api'
import { actionLabel, formatDate, formatDuration, shortId } from '@/lib/format'
import type { DeploymentSummary } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

const props = withDefaults(defineProps<{ projectId: string; refreshKey?: number; limit?: number }>(), {
  refreshKey: 0,
  limit: 100,
})

const { t } = useI18n()
const ui = useUiStore()
const logOp = useOperation()

/** Deployment history rows. */
const rows = ref<DeploymentSummary[]>([])
/** Whether the list is loading. */
const loading = ref(true)
/** Load error text. */
const error = ref('')
/** Deployment id currently loading its log. */
const loadingLog = ref('')

/**
 * Loads deployment history from the backend.
 *
 * @param {boolean} silent - Keep current rows while refreshing.
 * @returns {Promise<void>} Resolves when loaded.
 */
async function load(silent = false): Promise<void> {
  if (!silent) loading.value = true
  error.value = ''
  try {
    rows.value = await api.listDeployments(props.projectId, props.limit)
  } catch (e: unknown) {
    error.value = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}

/**
 * Loads a deployment's full log and shows it in the modal.
 *
 * @param {DeploymentSummary} row - Deployment summary row.
 * @returns {Promise<void>} Resolves when the modal opens.
 */
async function viewLog(row: DeploymentSummary): Promise<void> {
  loadingLog.value = row.id
  try {
    const full = await api.getDeploymentLog(row.id)
    showStaticLog(
      logOp,
      `${actionLabel(row.action)}${row.service ? ` · ${row.service}` : ''}`,
      `${formatDate(row.startedAt)} · ${row.status} · ${formatDuration(row.durationMs)}`,
      full.log || t('projects.history.noLog'),
    )
  } catch (e: unknown) {
    ui.toast(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e), 'error')
  } finally {
    loadingLog.value = ''
  }
}

onMounted(() => {
  void load()
})

watch(
  () => props.refreshKey,
  () => {
    void load(true)
  },
)
</script>

<template>
  <div class="space-y-3">
    <div class="glass-soft flex flex-wrap items-center gap-2 p-3">
      <div class="flex h-9 w-9 flex-none items-center justify-center rounded-xl bg-violet-400/10 text-violet-300">
        <MdiIcon :path="mdiHistory" :size="20" />
      </div>
      <div class="min-w-0 flex-1">
        <p class="text-sm font-bold text-white">{{ t('projects.history.title') }}</p>
        <p class="text-[11.5px] text-slate-400">{{
          rows.length === 1
            ? t('projects.history.recordedOne', { n: rows.length })
            : t('projects.history.recordedMany', { n: rows.length })
        }}</p>
      </div>
      <button class="btn btn-sm" type="button" @click="load(true)">
        <MdiIcon :path="mdiRefresh" :size="15" />
        {{ t('common.actions.refresh') }}
      </button>
    </div>

    <div v-if="error" class="rounded-2xl border border-rose-400/25 bg-rose-400/10 px-4 py-3 text-sm text-rose-200">
      {{ error }}
    </div>

    <div v-if="loading" class="glass-soft flex items-center justify-center gap-2 py-12 text-sm text-slate-400">
      <MdiIcon :path="mdiRefresh" :size="18" class="spin" />
      {{ t('projects.history.loading') }}
    </div>

    <div v-else-if="rows.length === 0" class="glass-soft flex flex-col items-center gap-2 py-12 text-center">
      <MdiIcon :path="mdiHistory" :size="30" class="text-slate-500" />
      <p class="text-sm font-semibold text-slate-300">{{ t('projects.history.emptyTitle') }}</p>
      <p class="text-xs text-slate-500">{{ t('projects.history.emptyBody') }}</p>
    </div>

    <div v-else class="space-y-2">
      <article v-for="row in rows" :key="row.id" class="data-row">
        <div class="flex h-9 w-9 flex-none items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-slate-300">
          <MdiIcon :path="mdiHistory" :size="18" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <span class="text-[13px] font-bold text-white">{{ actionLabel(row.action) }}</span>
            <span v-if="row.service" class="pill pill-accent pill-sm">{{ row.service }}</span>
            <StatusPill :state="row.status" />
          </div>
          <p class="mono mt-1 flex flex-wrap items-center gap-x-3 text-[11.5px] text-slate-500">
            <span>{{ formatDate(row.startedAt) }}</span>
            <span>{{ formatDuration(row.durationMs) }}</span>
            <span class="hidden sm:inline">{{ shortId(row.id, 8) }}</span>
          </p>
          <p v-if="row.error" class="mt-1 truncate text-[11.5px] text-rose-300" :title="row.error">{{ row.error }}</p>
        </div>
        <button
          class="btn btn-sm flex-none"
          type="button"
          :disabled="loadingLog === row.id"
          @click="viewLog(row)"
        >
          <MdiIcon :path="mdiConsole" :size="15" />
          {{ loadingLog === row.id ? t('projects.history.loadingLog') : t('projects.history.viewLog') }}
        </button>
      </article>
    </div>

    <LogModal
      :open="logOp.open.value"
      :title="logOp.title.value"
      :subtitle="logOp.subtitle.value"
      :chunks="logOp.chunks.value"
      :running="false"
      @close="logOp.close"
    />
  </div>
</template>

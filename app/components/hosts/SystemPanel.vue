<script setup lang="ts">
/**
 * @file Host system panel: disk usage with pie charts, daemon information and prune tools.
 *
 * Presents `docker system df` usage rows enriched with an aggregate disk
 * footprint donut and per-resource mini pie charts split between in-use and
 * reclaimable space. Also shows key fields from `docker info` and destructive
 * maintenance buttons for pruning containers, images, volumes, networks, build
 * cache or everything unused. Each prune requires confirmation and shows
 * Docker's reclaimed-space report.
 *
 * @module components/hosts/SystemPanel
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T08:00:00Z
 *
 * @changelog
 *   - 2027-01-01T08:00:00Z | by AI Agent | Localized host system panel strings to Arabic and added RTL-safe layout classes
 *   - 2027-01-01T10:21:19Z | by AI Agent | Replaced hardcoded chart ring and label colors with theme-aware CSS variables for light mode
 *   - 2026-12-30T21:19:20Z | by Eng.Adel Agent | Added aggregate disk-usage donut and per-resource in-use vs reclaimable mini pie charts with Docker size parsing helpers
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Created system panel with disk usage, daemon info and confirmed prune tools
 */
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { mdiBroom, mdiDatabaseOutline, mdiHarddisk, mdiRefresh } from '@mdi/js'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import * as api from '@/lib/api'
import { infoText } from '@/lib/format'
import type { DiskRow, HostStats } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ hostId: string }>()
const emit = defineEmits<{ (e: 'refreshed'): void }>()

/** Palette used for the aggregate disk-usage donut slices. */
const DISK_COLORS = ['#38bdf8', '#a78bfa', '#fbbf24', '#f472b6', '#34d399', '#fb7185']

/** Parsed chart values for one Docker disk-usage row. */
interface DiskRowChart {
  /** Total footprint in bytes. */
  totalBytes: number
  /** Reclaimable space in bytes. */
  reclaimableBytes: number
  /** In-use space in bytes. */
  inUseBytes: number
  /** Share of the row footprint that is in use (0-100). */
  inUsePercent: number
  /** Share of the row footprint that is reclaimable (0-100). */
  reclaimablePercent: number
  /** Compact label rendered inside the row donut. */
  centerLabel: string
  /** Tooltip and accessibility description. */
  tooltip: string
}

/** Disk usage row enriched with chart data and display-safe strings. */
interface DiskViewRow {
  /** Stable row key. */
  key: string
  /** Resource type as reported by Docker. */
  type: string
  /** Total object count text. */
  totalCount: string
  /** Active object count text. */
  active: string
  /** Human readable size text. */
  sizeText: string
  /** Human readable reclaimable text. */
  reclaimableText: string
  /** Chart values derived from the row. */
  chart: DiskRowChart
}

/** Slice of the aggregate Docker disk-usage donut. */
interface DiskSlice {
  /** Unique slice key. */
  key: string
  /** Human readable resource label. */
  label: string
  /** Slice footprint in bytes. */
  bytes: number
  /** Formatted slice footprint. */
  sizeText: string
  /** Share of the total footprint (0-100). */
  percent: number
  /** Offset along the donut ring (0-100). */
  offset: number
  /** Slice color. */
  color: string
}

const ui = useUiStore()
const { t } = useI18n()

/** Latest host statistics snapshot. */
const stats = ref<HostStats | null>(null)
/** Whether the stats request is running. */
const loading = ref(true)
/** Error text from loading or pruning. */
const error = ref('')
/** Prune kind currently running. */
const pruning = ref('')
/** Output of the last prune operation. */
const pruneOutput = ref('')
/** Prune kind label for the output panel title. */
const pruneTitle = ref('')

/**
 * Available prune actions with translated labels, targets and explanations.
 *
 * @returns {Array<{ kind: string, label: string, target: string, hint: string }>} Prune actions.
 */
const pruneActions = computed(() => [
  {
    kind: 'containers',
    label: t('hosts.system.prune.actions.containers.label'),
    target: t('hosts.system.prune.actions.containers.target'),
    hint: t('hosts.system.prune.actions.containers.hint'),
  },
  {
    kind: 'images',
    label: t('hosts.system.prune.actions.images.label'),
    target: t('hosts.system.prune.actions.images.target'),
    hint: t('hosts.system.prune.actions.images.hint'),
  },
  {
    kind: 'volumes',
    label: t('hosts.system.prune.actions.volumes.label'),
    target: t('hosts.system.prune.actions.volumes.target'),
    hint: t('hosts.system.prune.actions.volumes.hint'),
  },
  {
    kind: 'networks',
    label: t('hosts.system.prune.actions.networks.label'),
    target: t('hosts.system.prune.actions.networks.target'),
    hint: t('hosts.system.prune.actions.networks.hint'),
  },
  {
    kind: 'builder',
    label: t('hosts.system.prune.actions.builder.label'),
    target: t('hosts.system.prune.actions.builder.target'),
    hint: t('hosts.system.prune.actions.builder.hint'),
  },
  {
    kind: 'all',
    label: t('hosts.system.prune.actions.all.label'),
    target: t('hosts.system.prune.actions.all.target'),
    hint: t('hosts.system.prune.actions.all.hint'),
  },
])

/** Disk usage rows normalized for the table. */
const diskRows = computed<DiskRow[]>(() => {
  const disk = stats.value?.disk
  return Array.isArray(disk) ? (disk as DiskRow[]) : []
})

/**
 * Converts a Docker human-readable size string to bytes.
 *
 * Docker prints decimal units (kB, MB, GB, TB) while some stats output uses
 * binary units (KiB, MiB, GiB), so both families are supported.
 *
 * @private
 * @param {string} text - Size text such as `113.2GB`.
 * @returns {number} Size in bytes, or 0 when the text cannot be parsed.
 */
function parseSizeBytes(text: string): number {
  const match = /^\s*([\d.,]+)\s*([A-Za-z]*)/.exec(text || '')
  if (!match) return 0
  const value = Number(match[1].replace(/,/g, ''))
  if (!Number.isFinite(value)) return 0
  const unit = (match[2] || 'b').toLowerCase()
  const table: Record<string, number> = {
    b: 1,
    k: 1000,
    kb: 1000,
    m: 1e6,
    mb: 1e6,
    g: 1e9,
    gb: 1e9,
    t: 1e12,
    tb: 1e12,
    p: 1e15,
    pb: 1e15,
    kib: 1024,
    mib: 1024 ** 2,
    gib: 1024 ** 3,
    tib: 1024 ** 4,
    pib: 1024 ** 5,
  }
  return value * (table[unit] ?? 1)
}

/**
 * Reads the reclaimable bytes and optional percentage reported by Docker.
 *
 * @private
 * @param {string} text - Reclaimable text such as `49.85GB (44%)`.
 * @returns {{ bytes: number, percent: number | null }} Parsed reclaimable data.
 */
function parseReclaimable(text: string): { bytes: number; percent: number | null } {
  const value = text || ''
  const sizeMatch = /^\s*([\d.,]+)\s*([A-Za-z]*)/.exec(value)
  const bytes = sizeMatch ? parseSizeBytes(sizeMatch[0]) : 0
  const pctMatch = /\((\d+(?:\.\d+)?)%\)/.exec(value)
  const percent = pctMatch ? Number(pctMatch[1]) : null
  return { bytes, percent: percent !== null && Number.isFinite(percent) ? percent : null }
}

/**
 * Formats a byte count using Docker's decimal units.
 *
 * @private
 * @param {number} bytes - Size in bytes.
 * @param {number} [decimals] - Fixed decimal count; omitted picks Docker-like precision.
 * @returns {string} Size such as `113.2GB` or `0B`.
 */
function formatDockerBytes(bytes: number, decimals?: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0B'
  const units = ['B', 'kB', 'MB', 'GB', 'TB', 'PB']
  let value = bytes
  let idx = 0
  while (value >= 1000 && idx < units.length - 1) {
    value /= 1000
    idx += 1
  }
  const digits = decimals ?? (idx === 0 ? 0 : value >= 100 ? 1 : value >= 10 ? 2 : 3)
  const fixed = value.toFixed(digits)
  const trimmed = digits > 0 ? fixed.replace(/\.?0+$/, '') : fixed
  return `${trimmed || '0'}${units[idx]}`
}

/**
 * Formats a very compact byte label that fits inside the summary donut.
 *
 * @private
 * @param {number} bytes - Size in bytes.
 * @returns {string} Compact size such as `236GB`, or a dash when empty.
 */
function compactBytesLabel(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '—'
  const units = ['B', 'kB', 'MB', 'GB', 'TB', 'PB']
  let value = bytes
  let idx = 0
  while (value >= 1000 && idx < units.length - 1) {
    value /= 1000
    idx += 1
  }
  if (idx === 0) return `${Math.round(value)}B`
  const digits = value >= 100 ? 0 : value >= 10 ? 1 : 2
  return `${value.toFixed(digits).replace(/\.0+$/, '')}${units[idx]}`
}

/**
 * Formats a grid-friendly percentage label for a donut center.
 *
 * @private
 * @param {number} percent - Percentage in the 0-100 range.
 * @returns {string} Compact label such as `56%` or `<1%`.
 */
function percentLabel(percent: number): string {
  if (percent <= 0) return '0%'
  if (percent >= 99.95) return '100%'
  if (percent < 1) return '<1%'
  return `${Math.round(percent)}%`
}

/** Disk rows merged with parsed chart values (in-use vs reclaimable split). */
const diskViewRows = computed<DiskViewRow[]>(() =>
  diskRows.value.map((row, index) => {
    const type = String(row.Type ?? '')
    const sizeText = String(row.Size ?? '')
    const reclaimableText = String(row.Reclaimable ?? '')
    const totalBytes = parseSizeBytes(sizeText)
    const reclaim = parseReclaimable(reclaimableText)
    let reclaimableBytes = Math.min(reclaim.bytes, totalBytes)
    let reclaimablePercent = 0

    if (totalBytes > 0) {
      if (reclaim.percent !== null) {
        // Docker's reported percentage is authoritative when present.
        reclaimablePercent = Math.min(100, Math.max(0, reclaim.percent))
        reclaimableBytes = totalBytes * (reclaimablePercent / 100)
      } else {
        reclaimablePercent = Math.min(100, (reclaimableBytes / totalBytes) * 100)
      }
    } else {
      reclaimableBytes = 0
    }

    const inUsePercent = totalBytes > 0 ? Math.max(0, 100 - reclaimablePercent) : 0
    const inUseBytes = Math.max(0, totalBytes - reclaimableBytes)
    const diskLabel = type || t('hosts.system.disk.usageLabel')
    const tooltip =
      totalBytes > 0
        ? t('hosts.system.disk.tooltipUse', {
            type: diskLabel,
            inUse: percentLabel(inUsePercent),
            inUseSize: formatDockerBytes(inUseBytes),
            reclaimable: percentLabel(reclaimablePercent),
            reclaimableSize: formatDockerBytes(reclaimableBytes),
          })
        : t('hosts.system.disk.tooltipNoSize', { type: diskLabel })

    return {
      key: type || `row-${index}`,
      type,
      totalCount: String(row.TotalCount ?? '0'),
      active: String(row.Active ?? '0'),
      sizeText,
      reclaimableText,
      chart: {
        totalBytes,
        reclaimableBytes,
        inUseBytes,
        inUsePercent,
        reclaimablePercent,
        centerLabel: totalBytes > 0 ? percentLabel(inUsePercent) : '—',
        tooltip,
      },
    }
  }),
)

/** Aggregate disk-usage donut slices, one per resource type with a reported size. */
const diskSlices = computed<DiskSlice[]>(() => {
  const rows = diskViewRows.value.filter((row) => row.chart.totalBytes > 0)
  const total = rows.reduce((sum, row) => sum + row.chart.totalBytes, 0)
  let offset = 0
  return rows.map((row, index) => {
    const percent = total > 0 ? (row.chart.totalBytes / total) * 100 : 0
    const slice: DiskSlice = {
      key: row.key,
      label: row.type || t('hosts.system.disk.other'),
      bytes: row.chart.totalBytes,
      sizeText: formatDockerBytes(row.chart.totalBytes),
      percent,
      offset,
      color: DISK_COLORS[index % DISK_COLORS.length],
    }
    offset += percent
    return slice
  })
})

/** Aggregate disk footprint figures shown above the row list. */
const diskSummary = computed(() => {
  const total = diskViewRows.value.reduce((sum, row) => sum + row.chart.totalBytes, 0)
  const reclaimable = diskViewRows.value.reduce((sum, row) => sum + row.chart.reclaimableBytes, 0)
  const reclaimPercent = total > 0 ? Math.min(100, (reclaimable / total) * 100) : 0
  return {
    total,
    reclaimable,
    totalText: formatDockerBytes(total),
    reclaimableText: formatDockerBytes(reclaimable),
    reclaimLabel: total > 0 ? percentLabel(reclaimPercent) : '—',
    centerLabel: compactBytesLabel(total),
  }
})

/** Selected daemon info pairs for the info grid. */
const infoPairs = computed<Array<{ label: string; value: string }>>(() => {
  const info = stats.value?.info ?? {}
  const keys: Array<[string, string]> = [
    ['ServerVersion', t('hosts.system.daemon.fields.serverVersion')],
    ['OperatingSystem', t('hosts.system.daemon.fields.operatingSystem')],
    ['OSType', t('hosts.system.daemon.fields.osType')],
    ['Architecture', t('hosts.system.daemon.fields.architecture')],
    ['KernelVersion', t('hosts.system.daemon.fields.kernel')],
    ['NCPU', t('hosts.system.daemon.fields.cpuCores')],
    ['MemTotal', t('hosts.system.daemon.fields.memory')],
    ['Driver', t('hosts.system.daemon.fields.storageDriver')],
    ['CgroupVersion', t('hosts.system.daemon.fields.cgroupVersion')],
    ['DockerRootDir', t('hosts.system.daemon.fields.dockerRoot')],
  ]
  return keys.map(([key, label]) => ({ label, value: infoText(info, key) }))
})

/**
 * Loads host statistics and disk usage.
 *
 * @returns {Promise<void>} Resolves when loaded.
 */
async function load(): Promise<void> {
  loading.value = true
  error.value = ''
  try {
    stats.value = await api.hostStats(props.hostId)
  } catch (e: unknown) {
    error.value = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}

/**
 * Confirms and runs a prune action.
 *
 * @param {{ kind: string; label: string; target: string; hint: string }} action - Prune action descriptor.
 * @returns {Promise<void>} Resolves when the prune completes.
 */
async function prune(action: { kind: string; label: string; target: string; hint: string }): Promise<void> {
  const ok = await ui.confirm({
    title: t('hosts.system.prune.confirmTitle', { target: action.target }),
    message: `${action.hint}\n\n${t('hosts.system.prune.cannotUndo')}`,
    confirmLabel: t('hosts.system.prune.confirmLabel', { target: action.target }),
  })
  if (!ok) return
  pruning.value = action.kind
  try {
    const output = await api.pruneSystem(props.hostId, action.kind)
    pruneTitle.value = t('hosts.system.prune.successTitle', { target: action.target })
    pruneOutput.value = output || t('hosts.system.prune.noOutput')
    ui.toast(t('hosts.system.prune.finished', { target: action.target }), 'success')
    await load()
    emit('refreshed')
  } catch (e: unknown) {
    const message = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
    pruneTitle.value = t('hosts.system.prune.failedTitle', { target: action.target })
    pruneOutput.value = message
    ui.toast(message, 'error')
  } finally {
    pruning.value = ''
  }
}

onMounted(load)
</script>

<template>
  <div class="space-y-3">
    <div class="glass-soft flex flex-wrap items-center gap-2 p-3">
      <div class="min-w-0 flex-1">
        <p class="text-sm font-bold text-white">{{ t('hosts.system.title') }}</p>
        <p class="text-[11.5px] text-slate-400">{{ t('hosts.system.subtitle') }}</p>
      </div>
      <button class="btn btn-sm" type="button" @click="load">
        <MdiIcon :path="mdiRefresh" :size="15" :class="{ spin: loading }" />
        {{ t('common.actions.refresh') }}
      </button>
    </div>

    <div v-if="error" class="rounded-2xl border border-rose-400/25 bg-rose-400/10 px-4 py-3 text-sm text-rose-200">
      {{ error }}
    </div>

    <div class="grid grid-cols-1 gap-3 xl:grid-cols-2">
      <!-- Disk usage -->
      <section class="glass-soft p-4">
        <header class="mb-3 flex flex-wrap items-center gap-2.5">
          <div class="flex h-9 w-9 flex-none items-center justify-center rounded-xl bg-sky-400/10 text-sky-300">
            <MdiIcon :path="mdiHarddisk" :size="20" />
          </div>
          <div class="min-w-0 flex-1">
            <h2 class="text-sm font-bold text-white">{{ t('hosts.system.disk.title') }}</h2>
            <p class="text-[11.5px] text-slate-400">{{ t('hosts.system.disk.subtitle') }}</p>
          </div>
          <div v-if="diskSlices.length > 0" class="flex items-center gap-3 text-[10.5px] text-slate-400">
            <span class="flex items-center gap-1.5">
              <span class="h-2 w-2 rounded-full bg-sky-400" />
              {{ t('hosts.system.disk.inUse') }}
            </span>
            <span class="flex items-center gap-1.5">
              <span class="h-2 w-2 rounded-full bg-emerald-400" />
              {{ t('hosts.system.disk.reclaimable') }}
            </span>
          </div>
        </header>
        <div v-if="loading && !stats" class="flex items-center justify-center gap-2 py-8 text-xs text-slate-400">
          <MdiIcon :path="mdiRefresh" :size="16" class="spin" />
          {{ t('hosts.system.disk.loading') }}
        </div>
        <div v-else-if="diskViewRows.length === 0" class="glass-inset px-3 py-6 text-center text-xs text-slate-400">
          {{ t('hosts.system.disk.empty') }}
        </div>
        <div v-else class="space-y-2.5">
          <!-- Aggregate disk footprint donut -->
          <div v-if="diskSlices.length > 0" class="glass-inset flex items-center gap-3.5 p-3">
            <div class="relative h-16 w-16 flex-none">
              <svg
                viewBox="0 0 64 64"
                class="h-16 w-16"
                role="img"
                :aria-label="t('hosts.system.disk.footprint', { total: diskSummary.totalText })"
              >
                <title>{{ t('hosts.system.disk.footprint', { total: diskSummary.totalText }) }}</title>
                <circle cx="32" cy="32" r="25" fill="none" style="stroke: var(--chart-track)" stroke-width="8" />
                <g transform="rotate(-90 32 32)">
                  <circle
                    v-for="slice in diskSlices"
                    :key="slice.key"
                    cx="32"
                    cy="32"
                    r="25"
                    fill="none"
                    :stroke="slice.color"
                    stroke-width="8"
                    pathLength="100"
                    :stroke-dasharray="`${slice.percent} ${100 - slice.percent}`"
                    :stroke-dashoffset="-slice.offset"
                  />
                </g>
              </svg>
              <div class="pointer-events-none absolute inset-0 flex items-center justify-center">
                <span class="text-[10px] font-extrabold tracking-tight text-white">{{ diskSummary.centerLabel }}</span>
              </div>
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-baseline gap-x-2">
                <p class="text-base font-extrabold tracking-tight text-white">{{ diskSummary.totalText }}</p>
                <p class="text-[11.5px] text-slate-400">{{ t('hosts.system.disk.totalFootprint') }}</p>
              </div>
              <p class="mt-0.5 text-[11.5px] text-slate-400">
                <span class="font-semibold text-emerald-300">{{ diskSummary.reclaimableText }}</span>
                {{ t('hosts.system.disk.reclaimableSuffix', { percent: diskSummary.reclaimLabel }) }}
              </p>
              <div class="mt-2 flex flex-wrap gap-x-3 gap-y-1">
                <span
                  v-for="slice in diskSlices"
                  :key="slice.key"
                  class="flex items-center gap-1.5 text-[10.5px] text-slate-400"
                >
                  <span class="h-2 w-2 flex-none rounded-full" :style="{ backgroundColor: slice.color }" />
                  <span>{{ slice.label }}</span>
                  <span class="mono font-semibold text-slate-200">{{ slice.sizeText }}</span>
                </span>
              </div>
            </div>
          </div>

          <!-- Per-resource rows with mini pie charts -->
          <div v-for="row in diskViewRows" :key="row.key" class="data-row data-row-tight">
            <svg class="h-10 w-10 flex-none" viewBox="0 0 42 42" role="img" :aria-label="row.chart.tooltip">
              <title>{{ row.chart.tooltip }}</title>
              <circle cx="21" cy="21" r="15.5" fill="none" style="stroke: var(--chart-track)" stroke-width="5" />
              <g transform="rotate(-90 21 21)">
                <circle
                  v-if="row.chart.inUsePercent > 0"
                  cx="21"
                  cy="21"
                  r="15.5"
                  fill="none"
                  stroke="#38bdf8"
                  stroke-width="5"
                  pathLength="100"
                  :stroke-dasharray="`${row.chart.inUsePercent} ${100 - row.chart.inUsePercent}`"
                />
                <circle
                  v-if="row.chart.reclaimablePercent > 0"
                  cx="21"
                  cy="21"
                  r="15.5"
                  fill="none"
                  stroke="#34d399"
                  stroke-width="5"
                  pathLength="100"
                  :stroke-dasharray="`${row.chart.reclaimablePercent} ${100 - row.chart.reclaimablePercent}`"
                  :stroke-dashoffset="-row.chart.inUsePercent"
                />
              </g>
              <text
                x="21"
                y="21"
                text-anchor="middle"
                dominant-baseline="central"
                font-size="8.5"
                font-weight="700"
                style="fill: var(--chart-text)"
              >
                {{ row.chart.centerLabel }}
              </text>
            </svg>
            <span class="w-[110px] flex-none text-[13px] font-semibold capitalize text-white">
              {{ row.type || '—' }}
            </span>
            <span class="min-w-0 flex-1 text-[11.5px] text-slate-400">
              {{ t('hosts.system.disk.rowCounts', { total: row.totalCount, active: row.active }) }}
            </span>
            <span class="pill pill-sm">{{ row.sizeText || '—' }}</span>
            <span class="pill pill-success pill-sm">{{ t('hosts.system.disk.rowFree', { size: row.reclaimableText || '0B' }) }}</span>
          </div>
        </div>
      </section>

      <!-- Daemon info -->
      <section class="glass-soft p-4">
        <header class="mb-3 flex items-center gap-2.5">
          <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-violet-400/10 text-violet-300">
            <MdiIcon :path="mdiDatabaseOutline" :size="20" />
          </div>
          <h2 class="text-sm font-bold text-white">{{ t('hosts.system.daemon.title') }}</h2>
        </header>
        <div v-if="loading && !stats" class="flex items-center justify-center gap-2 py-8 text-xs text-slate-400">
          <MdiIcon :path="mdiRefresh" :size="16" class="spin" />
          {{ t('hosts.system.daemon.loading') }}
        </div>
        <dl v-else class="grid grid-cols-1 gap-x-4 gap-y-2 sm:grid-cols-2">
          <div v-for="pair in infoPairs" :key="pair.label" class="glass-inset px-3 py-2">
            <dt class="text-[10px] font-bold uppercase tracking-wider text-slate-500">{{ pair.label }}</dt>
            <dd class="mono mt-0.5 truncate text-[12px] font-semibold text-slate-200" :title="pair.value">
              {{ pair.value }}
            </dd>
          </div>
        </dl>
      </section>
    </div>

    <!-- Prune tools -->
    <section class="glass-soft p-4">
      <header class="mb-3 flex items-center gap-2.5">
        <div class="flex h-9 w-9 items-center justify-center rounded-xl bg-amber-400/10 text-amber-300">
          <MdiIcon :path="mdiBroom" :size="20" />
        </div>
        <div>
          <h2 class="text-sm font-bold text-white">{{ t('hosts.system.prune.title') }}</h2>
          <p class="text-[11.5px] text-slate-400">{{ t('hosts.system.prune.subtitle') }}</p>
        </div>
      </header>
      <div class="grid grid-cols-2 gap-2 md:grid-cols-3">
        <button
          v-for="action in pruneActions"
          :key="action.kind"
          class="glass-inset flex flex-col items-start gap-1 px-3.5 py-3 text-start transition hover:border-amber-400/30 hover:bg-amber-400/[0.06]"
          type="button"
          :disabled="pruning !== ''"
          @click="prune(action)"
        >
          <span class="flex items-center gap-2 text-[13px] font-bold text-white">
            <MdiIcon
              :path="mdiBroom"
              :size="15"
              :class="pruning === action.kind ? 'spin text-amber-300' : 'text-amber-300/80'"
            />
            {{ action.label }}
          </span>
          <span class="text-[11px] leading-snug text-slate-400">{{ action.hint }}</span>
        </button>
      </div>
    </section>

    <!-- Prune output -->
    <section v-if="pruneOutput" class="glass-soft p-4">
      <div class="mb-2 flex items-center justify-between gap-2">
        <h2 class="text-sm font-bold text-white">{{ pruneTitle }}</h2>
        <button class="btn btn-ghost btn-sm" type="button" @click="pruneOutput = ''">
          {{ t('hosts.system.prune.dismiss') }}
        </button>
      </div>
      <pre class="code-surface mono scroll-area max-h-56 overflow-auto whitespace-pre-wrap p-3.5 text-[11.5px] text-slate-300" dir="ltr">{{ pruneOutput }}</pre>
    </section>
  </div>
</template>

/**
 * @file Formatting and row-normalization helpers for the DeployDev UI.
 *
 * Converts Docker CLI rows into stable structures and formats timestamps,
 * durations, byte counts and deployment action labels for display.
 *
 * @module lib/format
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-01T11:15:00Z
 *
 * @changelog
 *   - 2027-01-01T11:15:00Z | by AI Agent | Localized relative time, duration and deployment action labels through the i18n catalog and locale-aware dates
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added formatting helpers and compose ps normalization utilities
 */
import { locale, t } from '@/i18n'
import type { LiveService } from './types'

/**
 * Formats an ISO timestamp as a short local date and time.
 *
 * @param {string|null|undefined} iso - ISO timestamp.
 * @returns {string} Localized date/time or a dash when missing.
 */
export function formatDate(iso?: string | null): string {
  if (!iso) return '—'
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return String(iso)
  return d.toLocaleString(locale.value === 'ar' ? 'ar' : undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
}

/**
 * Formats an ISO timestamp as a relative "time ago" string.
 *
 * @param {string|null|undefined} iso - ISO timestamp.
 * @returns {string} Relative time such as `5m ago`.
 */
export function timeAgo(iso?: string | null): string {
  if (!iso) return '—'
  const d = new Date(iso).getTime()
  if (Number.isNaN(d)) return String(iso)
  const diff = Math.max(0, Date.now() - d)
  const sec = Math.floor(diff / 1000)
  if (sec < 10) return t('common.time.justNow')
  if (sec < 60) return t('common.time.secondsAgo', { n: sec })
  const min = Math.floor(sec / 60)
  if (min < 60) return t('common.time.minutesAgo', { n: min })
  const hr = Math.floor(min / 60)
  if (hr < 24) return t('common.time.hoursAgo', { n: hr })
  const days = Math.floor(hr / 24)
  if (days < 30) return t('common.time.daysAgo', { n: days })
  return formatDate(iso)
}

/**
 * Formats a millisecond duration into a compact human string.
 *
 * @param {number|null|undefined} ms - Duration in milliseconds.
 * @returns {string} Duration such as `1.4s` or `2m 5s`.
 */
export function formatDuration(ms?: number | null): string {
  if (ms === null || ms === undefined) return '—'
  if (ms < 1000) return t('common.duration.ms', { n: ms })
  const sec = ms / 1000
  if (sec < 60) return t('common.duration.seconds', { n: sec.toFixed(1) })
  const min = Math.floor(sec / 60)
  const rest = Math.round(sec % 60)
  return t('common.duration.minutesSeconds', { m: min, s: rest })
}

/**
 * Shortens long ids for compact display.
 *
 * @param {string} id - Full identifier.
 * @param {number} length - Number of leading characters to keep.
 * @returns {string} Shortened identifier.
 */
export function shortId(id: string, length = 12): string {
  if (!id) return '—'
  const clean = id.replace(/^sha256:/, '')
  return clean.length > length ? clean.slice(0, length) : clean
}

/**
 * Formats a byte count using binary units.
 *
 * @param {number} bytes - Number of bytes.
 * @returns {string} Human readable size.
 */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B'
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB']
  const idx = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)))
  return `${(bytes / Math.pow(1024, idx)).toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`
}

/**
 * Reads the first non-empty line of a multi-line text.
 *
 * @param {string|null|undefined} text - Source text.
 * @returns {string} First non-empty trimmed line.
 */
export function firstLine(text?: string | null): string {
  if (!text) return ''
  return text.split(/\r?\n/).find((l) => l.trim().length > 0)?.trim() ?? ''
}

/**
 * Converts a textarea's newline separated lines into a clean string array.
 *
 * @param {string} text - Raw textarea contents.
 * @returns {string[]} Non-empty trimmed lines.
 */
export function lines(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.length > 0)
}

/**
 * Splits the comma separated config files string reported by compose.
 *
 * @param {string} configFiles - Raw config files value.
 * @returns {string[]} Trimmed file paths.
 */
export function splitConfigFiles(configFiles: string): string[] {
  return (configFiles || '')
    .split(',')
    .map((s) => s.trim())
    .filter((s) => s.length > 0)
}

/**
 * Renders compose publisher objects or port strings into readable text.
 *
 * @param {unknown} publishers - Publishers array or ports string.
 * @returns {string} Comma separated port mappings.
 */
export function formatPublishers(publishers: unknown): string {
  if (!publishers) return ''
  if (typeof publishers === 'string') return publishers
  if (Array.isArray(publishers)) {
    return publishers
      .map((item) => {
        if (item && typeof item === 'object') {
          const p = item as Record<string, unknown>
          const url = p.URL && p.URL !== '0.0.0.0' && p.URL !== '::' ? `${p.URL}:` : ''
          const published = p.PublishedPort ?? p.publishedPort ?? ''
          const target = p.TargetPort ?? p.targetPort ?? ''
          const proto = p.Protocol ?? p.protocol ?? 'tcp'
          if (published) return `${url}${published}->${target}/${proto}`
          return `${target}/${proto}`
        }
        return String(item)
      })
      .join(', ')
  }
  return ''
}

/**
 * Normalizes raw `docker compose ps --format json` rows.
 *
 * @param {Record<string, unknown>[]} rows - Raw compose ps rows.
 * @returns {LiveService[]} Normalized service rows.
 */
export function normalizeComposeRows(rows: Record<string, unknown>[]): LiveService[] {
  return (rows || []).map((row) => {
    const state = String(row.State ?? row.state ?? row.Status ?? row.status ?? '').toLowerCase()
    const status = String(row.Status ?? row.status ?? row.State ?? row.state ?? '')
    return {
      name: String(row.Name ?? row.name ?? ''),
      service: String(row.Service ?? row.service ?? ''),
      state,
      health: String(row.Health ?? row.health ?? ''),
      image: String(row.Image ?? row.image ?? ''),
      ports: formatPublishers(row.Publishers ?? row.Ports ?? row.ports),
      status: status || state,
    }
  })
}

/**
 * Maps a container state string to a visual status tone.
 *
 * @param {string} state - Container or service state.
 * @returns {'success'|'warn'|'danger'|'muted'} Tone key.
 */
export function stateTone(state: string): 'success' | 'warn' | 'danger' | 'muted' {
  const s = (state || '').toLowerCase()
  if (s.includes('running') || s === 'up' || s === 'healthy') return 'success'
  if (s.includes('paused') || s.includes('restarting') || s.includes('created')) return 'warn'
  if (s.includes('exited') || s.includes('dead') || s.includes('removing') || s.includes('unhealthy')) return 'danger'
  return 'muted'
}

/**
 * Returns a friendly label for an internal compose action key.
 *
 * @param {string} action - Action key from deployment history.
 * @returns {string} Human readable label.
 */
export function actionLabel(action: string): string {
  const map: Record<string, string> = {
    deploy: 'common.history.deploy',
    'deploy-service': 'common.history.deployService',
    pull: 'common.history.pull',
    start: 'common.history.start',
    stop: 'common.history.stop',
    restart: 'common.history.restart',
    recreate: 'common.history.recreate',
    down: 'common.history.down',
    'remove-service': 'common.history.removeService',
    scale: 'common.history.scale',
  }
  const key = map[action]
  return key ? t(key) : action
}

/**
 * Returns a formatted docker info string field safely.
 *
 * @param {Record<string, unknown>} info - Raw docker info object.
 * @param {string} key - Property name.
 * @returns {string} Value rendered as text.
 */
export function infoText(info: Record<string, unknown> | null | undefined, key: string): string {
  const value = info?.[key]
  if (value === null || value === undefined || value === '') return '—'
  if (Array.isArray(value)) return value.join(', ')
  return String(value)
}

/**
 * Generates a simple random operation id for cancelable Tauri streams.
 *
 * @returns {string} Unique operation id.
 */
export function newOpId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID()
  }
  return `op-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`
}

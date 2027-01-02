<script setup lang="ts">
/**
 * @file Project working directory file manager: lazy tree, folder grid/list and file operations.
 *
 * Browses and mutates folders and files under a project's working directory on
 * its target host. Supports upload, download, rename, move, delete, pointer
 * drag within the working directory, OS drops from this PC and native drag-out
 * back to the desktop, plus read-only text previews.
 *
 * @module components/projects/FilesPanel
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2027-01-01T15:30:00Z
 *
 * @changelog
 *   - 2027-01-01T15:30:00Z | by AI Agent | Localized file manager labels, empty states, dialogs and preview text after merging language support
 *   - 2027-01-01T14:10:00Z | by AI Agent | Turned the read-only browser into a full file manager with upload, move, rename, delete and drag-and-drop
 *   - 2026-12-31T06:58:20Z | by AI Agent | Created project working directory browser with lazy tree, grid/list views, filtering, hidden files toggle and read-only file previews
 */
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  mdiAlertCircle,
  mdiCheck,
  mdiChevronDown,
  mdiChevronRight,
  mdiContentCopy,
  mdiDeleteOutline,
  mdiDownload,
  mdiEyeOffOutline,
  mdiEyeOutline,
  mdiFileCodeOutline,
  mdiFileCogOutline,
  mdiFileDelimitedOutline,
  mdiFileDocumentOutline,
  mdiFileImageOutline,
  mdiFileMusicOutline,
  mdiFileOutline,
  mdiFilePdfBox,
  mdiFileTreeOutline,
  mdiFileVideoOutline,
  mdiFolderDownloadOutline,
  mdiFolderMoveOutline,
  mdiFolderOpenOutline,
  mdiFolderOutline,
  mdiFolderPlusOutline,
  mdiFolderUploadOutline,
  mdiLanguageMarkdownOutline,
  mdiLinkVariant,
  mdiMagnify,
  mdiPencilOutline,
  mdiRefresh,
  mdiUpload,
  mdiViewGridOutline,
  mdiViewListOutline,
  mdiZipBoxOutline,
} from '@mdi/js'
import BaseModal from '@/components/ui/BaseModal.vue'
import MdiIcon from '@/components/ui/MdiIcon.vue'
import { useProjectFileManager } from '@/composables/useProjectFileManager'
import * as api from '@/lib/api'
import { formatBytes, timeAgo } from '@/lib/format'
import type { Project, ProjectFileEntry, ProjectFilePreview } from '@/lib/types'
import { useAppStore } from '@/stores/app'
import { useUiStore } from '@/stores/ui'

/** Cached state for one folder inside the project working directory. */
interface FolderState {
  /** Entries returned by the host listing. */
  entries: ProjectFileEntry[]
  /** True while a request for this folder is in flight. */
  loading: boolean
  /** True once a request for this folder has settled. */
  loaded: boolean
  /** False when the folder does not exist on the host. */
  exists: boolean
  /** Last load error message, or an empty string. */
  error: string
  /** Resolved host path that was listed. */
  resolvedPath: string
}

/** Flattened row rendered by the lazy directory tree. */
type TreeRow =
  | {
      key: string
      kind: 'entry'
      depth: number
      entry: ProjectFileEntry
      expanded: boolean
      loading: boolean
    }
  | {
      key: string
      kind: 'status'
      depth: number
      status: 'loading' | 'error' | 'empty'
      text: string
    }

/** Label describing the backend preview size limit. */
const PREVIEW_LIMIT_LABEL = '200 KiB'
/** Image extensions rendered with a picture icon. */
const IMAGE_EXTENSIONS = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'ico', 'bmp', 'avif']
/** Archive extensions rendered with an archive icon. */
const ARCHIVE_EXTENSIONS = ['zip', 'tar', 'gz', 'tgz', 'bz2', 'xz', '7z', 'rar']
/** Audio extensions rendered with a music icon. */
const AUDIO_EXTENSIONS = ['mp3', 'wav', 'ogg', 'flac', 'm4a']
/** Video extensions rendered with a video icon. */
const VIDEO_EXTENSIONS = ['mp4', 'mov', 'webm', 'mkv', 'avi']
/** Configuration extensions rendered with a gear icon. */
const CONFIG_EXTENSIONS = ['env', 'ini', 'conf', 'cfg', 'toml', 'properties', 'lock']
/** Source and data extensions rendered with a code icon. */
const CODE_EXTENSIONS = [
  'js',
  'mjs',
  'cjs',
  'ts',
  'mts',
  'cts',
  'jsx',
  'tsx',
  'vue',
  'json',
  'jsonc',
  'yml',
  'yaml',
  'rs',
  'go',
  'py',
  'rb',
  'php',
  'java',
  'kt',
  'kts',
  'c',
  'h',
  'cpp',
  'hpp',
  'cs',
  'swift',
  'sh',
  'bash',
  'zsh',
  'fish',
  'ps1',
  'psm1',
  'bat',
  'cmd',
  'html',
  'htm',
  'css',
  'scss',
  'sass',
  'less',
  'xml',
  'sql',
  'graphql',
  'gql',
  'proto',
  'tf',
  'hcl',
  'dockerfile',
]
/** Plain text and log extensions rendered with a document icon. */
const TEXT_EXTENSIONS = ['txt', 'log', 'rst', 'nfo']

const props = defineProps<{ project: Project }>()
const app = useAppStore()
const ui = useUiStore()
const { t } = useI18n()

/** Cached listings keyed by folder path relative to the working directory. */
const folders = reactive<Record<string, FolderState>>({})
/** Expanded folder paths in the tree; the root is always expanded. */
const expanded = reactive<Record<string, boolean>>({})
/** Folder path currently shown in the grid/list pane ('' for root). */
const currentPath = ref('')
/** Resolved absolute path of the working directory root. */
const rootResolved = ref('')
/** True once the current project's root listing has settled. */
const initialized = ref(false)
/** Search text filtering the current folder's entries. */
const query = ref('')
/** Whether dotfiles are shown in the tree and grid/list. */
const showHidden = ref(false)
/** Active layout for the current folder: card grid or detail list. */
const viewMode = ref<'grid' | 'list'>('grid')
/** Whether the read-only file preview modal is open. */
const previewOpen = ref(false)
/** Whether the preview request is in flight. */
const previewLoading = ref(false)
/** Preview request error text. */
const previewError = ref('')
/** Loaded preview payload. */
const preview = ref<ProjectFilePreview | null>(null)
/** Entry currently open in the preview modal. */
const previewTarget = ref<ProjectFileEntry | null>(null)
/** True briefly after the preview text was copied. */
const copied = ref(false)
/** Monotonic token invalidating stale folder responses after resets. */
let loadSeq = 0
/** Monotonic token invalidating stale preview responses. */
let previewSeq = 0
/** Timer clearing the copied indicator. */
let copiedTimer: number | undefined

/** Display name for the working directory root row and breadcrumb. */
const rootLabel = computed(() => {
  const clean = rootResolved.value.replace(/[\\/]+$/, '')
  if (clean) {
    const parts = clean.split(/[\\/]/)
    const last = parts[parts.length - 1]
    if (last) return last
  }
  return props.project.slug || t('projects.files.workingDirectory')
})

/** Host label describing where the working directory is read from. */
const targetHostLabel = computed(() => {
  const host = app.hostMap[props.project.hostId] ?? null
  if (!host) return t('projects.files.targetHostFallback')
  return `${host.name} (${host.kind === 'local' ? t('projects.files.localFilesystem') : 'SSH / SFTP'})`
})

/** Cached state for the folder shown in the grid/list pane. */
const currentFolder = computed<FolderState | null>(() => folders[currentPath.value] ?? null)

/** Breadcrumb segments for the folder shown in the grid/list pane. */
const breadcrumbs = computed<{ label: string; path: string }[]>(() => {
  const items = [{ label: rootLabel.value, path: '' }]
  let acc = ''
  for (const part of currentPath.value.split('/').filter(Boolean)) {
    acc = acc ? `${acc}/${part}` : part
    items.push({ label: part, path: acc })
  }
  return items
})

/** Flattened visible rows of the lazy directory tree. */
const visibleTreeRows = computed<TreeRow[]>(() => {
  const rows: TreeRow[] = []
  /**
   * Appends the children of one expanded folder and recurses into expanded subfolders.
   *
   * @param {string} parent - Folder path whose children are rendered.
   * @param {number} depth - Indentation depth for the appended rows.
   * @returns {void}
   */
  const walk = (parent: string, depth: number): void => {
    const folder = folders[parent]
    if (!folder) return
    if (folder.loading) {
      rows.push({ key: `${parent}::loading`, kind: 'status', depth, status: 'loading', text: t('projects.files.tree.loading') })
    }
    if (folder.error) {
      rows.push({ key: `${parent}::error`, kind: 'status', depth, status: 'error', text: folder.error })
    }
    if (!folder.loaded && !folder.error) return
    let visible = 0
    for (const entry of folder.entries) {
      if (!showHidden.value && entry.name.startsWith('.')) continue
      visible += 1
      const isExpanded = entry.isDir && !!expanded[entry.path]
      const child = isExpanded ? folders[entry.path] : undefined
      rows.push({
        key: entry.path,
        kind: 'entry',
        depth,
        entry,
        expanded: isExpanded,
        loading: !!child?.loading,
      })
      if (isExpanded) walk(entry.path, depth + 1)
    }
    if (visible === 0 && folder.loaded && !folder.loading && !folder.error && parent !== '') {
      rows.push({ key: `${parent}::empty`, kind: 'status', depth, status: 'empty', text: t('projects.files.tree.empty') })
    }
  }
  walk('', 1)
  return rows
})

/** Current folder entries after applying hidden-file and search filters. */
const filteredEntries = computed<ProjectFileEntry[]>(() => {
  const list = currentFolder.value?.entries ?? []
  const needle = query.value.trim().toLowerCase()
  return list.filter((entry) => {
    if (!showHidden.value && entry.name.startsWith('.')) return false
    if (!needle) return true
    return entry.name.toLowerCase().includes(needle)
  })
})

/** Hidden entries in the current folder that are filtered out. */
const hiddenCount = computed(() => {
  if (showHidden.value) return 0
  const list = currentFolder.value?.entries ?? []
  return list.filter((entry) => entry.name.startsWith('.')).length
})

/** Counts shown above the grid/list for the filtered entries. */
const visibleSummary = computed(() => {
  const dirs = filteredEntries.value.filter((entry) => entry.isDir).length
  const files = filteredEntries.value.length - dirs
  const folderLabel = t(dirs === 1 ? 'projects.files.folderOne' : 'projects.files.folderMany', { n: dirs })
  const fileLabel = t(files === 1 ? 'projects.files.fileOne' : 'projects.files.fileMany', { n: files })
  return `${folderLabel} · ${fileLabel}`
})

/** Active project as a computed ref for the file manager composable. */
const projectRef = computed(() => props.project)

const managerState = useProjectFileManager({
  project: projectRef,
  currentPath,
  visibleEntries: filteredEntries,
  refresh,
})
const {
  selectedCount,
  singleSelection,
  primarySelection,
  busy: managerBusy,
  dropTarget,
  osDragActive,
  menuOpen,
  menuX,
  menuY,
  newFolderOpen,
  newFolderName,
  renameOpen,
  renameName,
  moveOpen,
  moveDest,
} = managerState
const manager = managerState

/**
 * Converts an unknown thrown value into readable text.
 *
 * @private
 * @param {unknown} error - Error thrown by an API call.
 * @returns {string} Human readable message.
 */
function errorText(error: unknown): string {
  if (typeof error === 'string') return error
  if (error instanceof Error) return error.message
  return String(error)
}

/**
 * Adds an empty folder record when the path has not been requested yet.
 *
 * @param {string} rel - Folder path relative to the working directory ('' for root).
 * @returns {FolderState} Reactive folder record for the path.
 */
function ensureFolder(rel: string): FolderState {
  if (!folders[rel]) {
    folders[rel] = { entries: [], loading: false, loaded: false, exists: true, error: '', resolvedPath: '' }
  }
  return folders[rel]
}

/**
 * Returns the parent folder of a relative path.
 *
 * @param {string} path - Relative file or folder path.
 * @returns {string} Parent folder path, or '' when the path sits at the root.
 */
function parentOf(path: string): string {
  const idx = path.lastIndexOf('/')
  return idx === -1 ? '' : path.slice(0, idx)
}

/**
 * Loads one folder listing into the cache unless a fresh listing already exists.
 *
 * @param {string} rel - Folder path relative to the working directory ('' for root).
 * @param {boolean} [force=false] - Reload even when a cached listing exists.
 * @returns {Promise<boolean>} True when the listing loaded without a stale-response race.
 */
async function loadFolder(rel: string, force = false): Promise<boolean> {
  const folder = ensureFolder(rel)
  if (folder.loading) return false
  if (folder.loaded && !force) return !folder.error
  const seq = loadSeq
  folder.loading = true
  folder.error = ''
  try {
    const listing = await api.listProjectFiles(props.project.id, rel || undefined)
    if (seq !== loadSeq) return false
    folder.entries = listing.entries
    folder.exists = listing.exists
    folder.resolvedPath = listing.resolvedPath
    folder.loaded = true
    if (rel === '') rootResolved.value = listing.resolvedPath
    return true
  } catch (error: unknown) {
    if (seq !== loadSeq) return false
    folder.error = errorText(error)
    folder.loaded = true
    return false
  } finally {
    folder.loading = false
  }
}

/**
 * Resets the browser and loads the project working directory root.
 *
 * Runs on mount and whenever the project, host or working directory changes so
 * stale listings from another project are never shown.
 *
 * @returns {Promise<void>} Resolves after the root listing settles.
 */
async function init(): Promise<void> {
  loadSeq += 1
  const seq = loadSeq
  previewSeq += 1
  for (const key of Object.keys(folders)) delete folders[key]
  for (const key of Object.keys(expanded)) delete expanded[key]
  currentPath.value = ''
  query.value = ''
  rootResolved.value = ''
  initialized.value = false
  previewOpen.value = false
  preview.value = null
  previewTarget.value = null
  previewError.value = ''
  previewLoading.value = false
  copied.value = false
  manager.clearSelection()
  expanded[''] = true
  await loadFolder('', true)
  if (seq === loadSeq) initialized.value = true
}

/**
 * Reloads the root, every expanded folder and the folder currently in view.
 *
 * @returns {Promise<void>} Resolves when all targeted listings settle.
 */
async function refresh(): Promise<void> {
  if (!initialized.value) return
  const targets = new Set<string>([''])
  for (const key of Object.keys(expanded)) {
    if (expanded[key]) targets.add(key)
  }
  targets.add(currentPath.value)
  await Promise.all([...targets].map((rel) => loadFolder(rel, true)))
}

/**
 * Expands or collapses a folder in the tree, loading its children on first expand.
 *
 * @param {ProjectFileEntry} entry - Folder entry from the tree.
 * @returns {void}
 */
function toggleExpand(entry: ProjectFileEntry): void {
  if (!entry.isDir) return
  const next = !expanded[entry.path]
  expanded[entry.path] = next
  if (next) void loadFolder(entry.path)
}

/**
 * Selects a folder for the grid/list pane and reveals it in the tree.
 *
 * @param {string} rel - Folder path relative to the working directory ('' for root).
 * @returns {void}
 */
function openFolder(rel: string): void {
  currentPath.value = rel
  query.value = ''
  manager.clearSelection()
  expanded[''] = true
  let acc = ''
  for (const part of rel.split('/').filter(Boolean)) {
    acc = acc ? `${acc}/${part}` : part
    expanded[acc] = true
    void loadFolder(acc)
  }
  void loadFolder(rel)
}

/**
 * Opens a folder in the grid/list pane or previews a file in the modal.
 *
 * @param {ProjectFileEntry} entry - Entry opened from the grid, list or context menu.
 * @returns {void}
 */
function openEntry(entry: ProjectFileEntry): void {
  if (entry.isDir) {
    openFolder(entry.path)
    return
  }
  void openPreview(entry)
}

/**
 * Handles a click on a tree row: folders navigate, files preview in place.
 *
 * @param {ProjectFileEntry} entry - Entry clicked in the tree.
 * @returns {void}
 */
function handleTreeEntry(entry: ProjectFileEntry): void {
  if (manager.consumeSuppressedClick()) return
  manager.selectOnly(entry)
  if (entry.isDir) {
    openFolder(entry.path)
    return
  }
  const parent = parentOf(entry.path)
  if (parent !== currentPath.value) openFolder(parent)
  void openPreview(entry)
}

/**
 * Selects an entry from a click in the grid or list.
 *
 * @param {ProjectFileEntry} entry - Clicked entry.
 * @param {MouseEvent} event - Click event.
 * @returns {void}
 */
function onEntryClick(entry: ProjectFileEntry, event: MouseEvent): void {
  manager.selectEntry(entry, event)
}

/**
 * Opens the selected context-menu entry.
 *
 * @returns {void}
 */
function openSelected(): void {
  const path = primarySelection.value
  const entry =
    filteredEntries.value.find((item) => item.path === path) ??
    currentFolder.value?.entries.find((item) => item.path === path)
  if (entry) openEntry(entry)
  manager.closeMenu()
}

/**
 * Loads and opens the read-only preview modal for a file entry.
 *
 * @param {ProjectFileEntry} entry - File entry to preview.
 * @returns {Promise<void>} Resolves when the preview request settles.
 */
async function openPreview(entry: ProjectFileEntry): Promise<void> {
  if (entry.isDir) return
  previewSeq += 1
  const request = previewSeq
  previewTarget.value = entry
  preview.value = null
  previewError.value = ''
  previewLoading.value = true
  copied.value = false
  previewOpen.value = true
  try {
    const result = await api.readProjectFile(props.project.id, entry.path)
    if (request !== previewSeq) return
    preview.value = result
  } catch (error: unknown) {
    if (request !== previewSeq) return
    previewError.value = errorText(error)
  } finally {
    if (request === previewSeq) previewLoading.value = false
  }
}

/**
 * Closes the preview modal and invalidates any in-flight preview request.
 *
 * @returns {void}
 */
function closePreview(): void {
  previewSeq += 1
  previewOpen.value = false
  previewLoading.value = false
  previewError.value = ''
  preview.value = null
  previewTarget.value = null
  copied.value = false
}

/**
 * Copies the previewed text to the clipboard and flashes a copied indicator.
 *
 * @returns {Promise<void>} Resolves after the clipboard write attempt.
 */
async function copyPreview(): Promise<void> {
  const content = preview.value?.content ?? ''
  if (!content) return
  try {
    await navigator.clipboard.writeText(content)
    copied.value = true
    if (copiedTimer !== undefined) window.clearTimeout(copiedTimer)
    copiedTimer = window.setTimeout(() => {
      copied.value = false
    }, 1600)
  } catch (error: unknown) {
    ui.toast(t('projects.files.copyError', { error: errorText(error) }), 'error')
  }
}

/**
 * Extracts the lowercase extension from a file name.
 *
 * @param {string} name - File name.
 * @returns {string} Lowercase extension without the dot, or '' when none exists.
 */
function extensionOf(name: string): string {
  const idx = name.lastIndexOf('.')
  if (idx <= 0 || idx === name.length - 1) return ''
  return name.slice(idx + 1).toLowerCase()
}

/**
 * Chooses a Material Design icon path for an entry based on its type and extension.
 *
 * @param {ProjectFileEntry} entry - Folder or file entry.
 * @returns {string} MDI icon path.
 */
function iconFor(entry: ProjectFileEntry): string {
  if (entry.isDir) return mdiFolderOutline
  const lower = entry.name.toLowerCase()
  if (
    lower === 'dockerfile' ||
    lower === 'makefile' ||
    lower.startsWith('docker-compose') ||
    lower === 'compose.yml' ||
    lower === 'compose.yaml'
  ) {
    return mdiFileCogOutline
  }
  const ext = extensionOf(entry.name)
  if (IMAGE_EXTENSIONS.includes(ext)) return mdiFileImageOutline
  if (ARCHIVE_EXTENSIONS.includes(ext)) return mdiZipBoxOutline
  if (ext === 'md' || ext === 'mdx') return mdiLanguageMarkdownOutline
  if (ext === 'pdf') return mdiFilePdfBox
  if (AUDIO_EXTENSIONS.includes(ext)) return mdiFileMusicOutline
  if (VIDEO_EXTENSIONS.includes(ext)) return mdiFileVideoOutline
  if (ext === 'csv' || ext === 'tsv') return mdiFileDelimitedOutline
  if (CONFIG_EXTENSIONS.includes(ext) || lower === '.env' || lower.startsWith('.env.')) return mdiFileCogOutline
  if (CODE_EXTENSIONS.includes(ext)) return mdiFileCodeOutline
  if (TEXT_EXTENSIONS.includes(ext)) return mdiFileDocumentOutline
  return mdiFileOutline
}

/**
 * Picks a Tailwind text color class matching the icon chosen for an entry.
 *
 * @param {ProjectFileEntry} entry - Folder or file entry.
 * @returns {string} Tailwind text color class.
 */
function iconClass(entry: ProjectFileEntry): string {
  if (entry.isDir) return 'accent-text'
  const icon = iconFor(entry)
  if (icon === mdiFileImageOutline || icon === mdiFilePdfBox) return 'text-rose-300'
  if (icon === mdiZipBoxOutline) return 'text-amber-300'
  if (icon === mdiFileCodeOutline) return 'text-sky-300'
  if (icon === mdiFileCogOutline) return 'text-violet-300'
  if (icon === mdiLanguageMarkdownOutline) return 'text-emerald-300'
  if (icon === mdiFileMusicOutline || icon === mdiFileVideoOutline) return 'text-fuchsia-300'
  if (icon === mdiFileDelimitedOutline) return 'text-teal-300'
  return 'text-slate-400'
}

/**
 * Formats an epoch-millisecond timestamp for compact metadata labels.
 *
 * @param {number|null} ms - Unix epoch milliseconds, when known.
 * @returns {string} Relative time label or an em dash.
 */
function formatWhen(ms: number | null): string {
  if (ms === null || ms === undefined) return '—'
  return timeAgo(new Date(ms).toISOString())
}

/**
 * Tailwind classes for a selectable entry, including selection and drop-target state.
 *
 * @param {ProjectFileEntry} entry - Folder or file entry.
 * @returns {string} Combined class names.
 */
function entryClass(entry: ProjectFileEntry): string {
  const selected = manager.isSelected(entry.path)
  const drop = entry.isDir && dropTarget.value === entry.path
  if (drop) return 'accent-ring bg-white/10'
  if (selected) return 'bg-white/10 ring-1 ring-white/20'
  return ''
}

watch(
  () => `${props.project.id}|${props.project.hostId}|${props.project.workDir}`,
  () => {
    void init()
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  loadSeq += 1
  previewSeq += 1
  if (copiedTimer !== undefined) window.clearTimeout(copiedTimer)
})
</script>

<template>
  <div class="relative grid grid-cols-1 gap-3 xl:grid-cols-[300px_minmax(0,1fr)]">
    <div
      v-if="osDragActive"
      class="pointer-events-none absolute inset-0 z-20 flex items-center justify-center rounded-2xl border border-dashed border-white/30 bg-slate-950/55"
    >
      <p class="rounded-xl bg-black/40 px-4 py-2 text-sm font-semibold text-white">
        {{ t('projects.files.dropOverlay', { target: dropTarget === '' || dropTarget === null ? rootLabel : dropTarget }) }}
      </p>
    </div>

    <!-- Directory tree -->
    <aside
      class="glass-soft flex h-[340px] flex-col p-3.5 xl:h-[calc(100vh-310px)] xl:max-h-[760px] xl:min-h-[430px]"
    >
      <div class="flex items-center justify-between gap-2">
        <h2 class="flex items-center gap-2 text-sm font-bold text-white">
          <MdiIcon :path="mdiFileTreeOutline" :size="16" class="accent-text" />
          {{ t('projects.files.title') }}
        </h2>
        <button
          class="btn btn-ghost btn-sm"
          type="button"
          :disabled="!initialized || !!currentFolder?.loading || managerBusy"
          :title="t('projects.files.reloadTitle')"
          @click="refresh"
        >
          <MdiIcon :path="mdiRefresh" :size="13" :class="{ spin: !!currentFolder?.loading }" />
          {{ t('projects.files.sync') }}
        </button>
      </div>
      <p class="mt-1 text-[11.5px] leading-relaxed text-slate-400">
        {{ t('projects.files.introPrefix') }}
        <span class="font-semibold text-slate-200">{{ targetHostLabel }}</span>
        {{ t('projects.files.introManager') }}
      </p>

      <div class="scroll-area -mx-1 mt-3 min-h-0 flex-1 overflow-y-auto px-1">
        <!-- Working directory root -->
        <button
          class="flex w-full cursor-pointer items-center gap-1.5 rounded-lg px-2 py-1.5 text-left text-[12px] transition"
          :class="[
            currentPath === '' ? 'bg-white/10 text-white' : 'text-slate-300 hover:bg-white/[0.05]',
            dropTarget === '' ? 'accent-ring' : '',
          ]"
          type="button"
          data-drop-path=""
          :title="rootResolved || project.workDir"
          @click="openFolder('')"
        >
          <MdiIcon :path="mdiFolderOpenOutline" :size="16" class="accent-text flex-none" />
          <span class="truncate font-semibold">{{ rootLabel }}</span>
        </button>

        <!-- Flattened visible rows -->
        <template v-for="row in visibleTreeRows" :key="row.key">
          <div
            v-if="row.kind === 'status'"
            class="flex items-center gap-1.5 py-1 pr-2 text-[11px]"
            :class="row.status === 'error' ? 'text-rose-300' : 'text-slate-500'"
            :style="{ paddingLeft: `${8 + row.depth * 14}px` }"
          >
            <MdiIcon v-if="row.status === 'loading'" :path="mdiRefresh" :size="11" class="spin flex-none" />
            <span class="truncate" :title="row.text">{{ row.text }}</span>
          </div>

          <div
            v-else
            class="flex items-center gap-0.5 rounded-lg pr-1.5 text-[12px] transition"
            :class="[
              currentPath === row.entry.path || manager.isSelected(row.entry.path)
                ? 'bg-white/10 text-white'
                : 'text-slate-300 hover:bg-white/[0.045]',
              row.entry.isDir && dropTarget === row.entry.path ? 'accent-ring' : '',
            ]"
            :style="{ paddingLeft: `${4 + row.depth * 14}px` }"
            :data-drop-path="row.entry.isDir ? row.entry.path : parentOf(row.entry.path)"
            @pointerdown="manager.onPointerDown(row.entry, $event)"
            @contextmenu="manager.openMenu($event, row.entry)"
          >
            <button
              v-if="row.entry.isDir"
              class="flex h-6 w-5 flex-none cursor-pointer items-center justify-center rounded-md text-slate-500 transition hover:bg-white/10 hover:text-white"
              type="button"
              :title="row.expanded ? t('projects.files.collapseFolder') : t('projects.files.expandFolder')"
              @click.stop="toggleExpand(row.entry)"
            >
              <MdiIcon
                :path="row.loading ? mdiRefresh : row.expanded ? mdiChevronDown : mdiChevronRight"
                :size="14"
                :class="{ spin: row.loading }"
              />
            </button>
            <span v-else class="h-6 w-5 flex-none" />
            <button
              class="flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 py-1.5 text-left"
              type="button"
              :title="row.entry.path"
              @click="handleTreeEntry(row.entry)"
            >
              <MdiIcon
                :path="
                  row.entry.isDir
                    ? row.expanded
                      ? mdiFolderOpenOutline
                      : mdiFolderOutline
                    : iconFor(row.entry)
                "
                :size="15"
                :class="
                  row.entry.isDir
                    ? row.expanded
                      ? 'accent-text'
                      : 'text-slate-400'
                    : iconClass(row.entry)
                "
                class="flex-none"
              />
              <span class="truncate" :class="{ 'font-semibold': row.entry.isDir || currentPath === row.entry.path }">
                {{ row.entry.name }}
              </span>
              <MdiIcon v-if="row.entry.isSymlink" :path="mdiLinkVariant" :size="11" class="ml-auto flex-none text-slate-600" />
            </button>
          </div>
        </template>
      </div>

      <p class="mt-3 flex items-start gap-1.5 border-t border-white/[0.06] pt-2.5 text-[10.5px] leading-relaxed text-slate-500">
        <MdiIcon :path="mdiLinkVariant" :size="12" class="mt-0.5 flex-none" />
        <span class="mono break-all">{{ project.workDir }}</span>
      </p>
    </aside>

    <!-- Folder contents -->
    <section
      class="glass-soft flex min-h-[420px] min-w-0 flex-col p-4 xl:h-[calc(100vh-310px)] xl:max-h-[760px]"
      :data-drop-path="currentPath"
    >
      <!-- Breadcrumbs + refresh -->
      <div class="flex flex-wrap items-center gap-2">
        <nav class="flex min-w-0 flex-1 flex-wrap items-center gap-0.5" :aria-label="t('projects.files.folderPathAria')">
          <template v-for="(crumb, idx) in breadcrumbs" :key="crumb.path">
            <MdiIcon v-if="idx > 0" :path="mdiChevronRight" :size="14" class="flex-none text-slate-600" />
            <button
              class="max-w-[190px] cursor-pointer truncate rounded-lg px-1.5 py-1 text-[12px] font-semibold transition"
              :class="[
                idx === breadcrumbs.length - 1 ? 'bg-white/8 text-white' : 'text-slate-400 hover:bg-white/5 hover:text-slate-100',
                dropTarget === crumb.path ? 'accent-ring' : '',
              ]"
              type="button"
              :data-drop-path="crumb.path"
              :title="crumb.path || rootLabel"
              @click="openFolder(crumb.path)"
            >
              {{ crumb.label }}
            </button>
          </template>
        </nav>
        <button
          class="btn btn-sm"
          type="button"
          :disabled="!!currentFolder?.loading || managerBusy"
          :title="t('projects.files.refreshTitle')"
          @click="refresh"
        >
          <MdiIcon :path="mdiRefresh" :size="14" :class="{ spin: !!currentFolder?.loading }" />
          {{ t('common.actions.refresh') }}
        </button>
      </div>
      <p
        class="mono mt-1.5 truncate px-1.5 text-[10.5px] text-slate-500"
        :title="currentFolder?.resolvedPath || project.workDir"
      >
        {{ currentFolder?.resolvedPath || project.workDir }}
      </p>

      <!-- File manager actions -->
      <div class="mt-3 flex flex-wrap items-center gap-1.5">
        <button class="btn btn-sm" type="button" :disabled="managerBusy" @click="manager.promptNewFolder">
          <MdiIcon :path="mdiFolderPlusOutline" :size="14" />
          {{ t('projects.files.newFolder') }}
        </button>
        <button class="btn btn-sm" type="button" :disabled="managerBusy" @click="manager.uploadFiles">
          <MdiIcon :path="mdiUpload" :size="14" />
          {{ t('projects.files.uploadFiles') }}
        </button>
        <button class="btn btn-sm" type="button" :disabled="managerBusy" @click="manager.uploadFolders">
          <MdiIcon :path="mdiFolderUploadOutline" :size="14" />
          {{ t('projects.files.uploadFolder') }}
        </button>
        <button
          class="btn btn-sm"
          type="button"
          :disabled="managerBusy || selectedCount === 0"
          @click="manager.downloadSelected"
        >
          <MdiIcon :path="mdiDownload" :size="14" />
          {{ t('projects.files.download') }}
        </button>
        <button
          class="btn btn-sm"
          type="button"
          :disabled="managerBusy || !singleSelection"
          @click="manager.promptRename"
        >
          <MdiIcon :path="mdiPencilOutline" :size="14" />
          {{ t('projects.files.rename') }}
        </button>
        <button
          class="btn btn-sm"
          type="button"
          :disabled="managerBusy || selectedCount === 0"
          @click="manager.promptMove"
        >
          <MdiIcon :path="mdiFolderMoveOutline" :size="14" />
          {{ t('projects.files.move') }}
        </button>
        <button
          class="btn btn-danger btn-sm"
          type="button"
          :disabled="managerBusy || selectedCount === 0"
          @click="manager.deleteSelected"
        >
          <MdiIcon :path="mdiDeleteOutline" :size="14" />
          {{ t('common.actions.delete') }}
        </button>
        <span v-if="managerBusy" class="accent-text ml-1 flex items-center gap-1 text-[11px]">
          <MdiIcon :path="mdiRefresh" :size="12" class="spin" />
          {{ t('projects.files.working') }}
        </span>
        <span v-else-if="selectedCount" class="ml-1 text-[11px] text-slate-500">
          {{ t('projects.files.selected', { n: selectedCount }) }}
        </span>
      </div>

      <!-- Filters and view controls -->
      <div class="mt-3 flex flex-wrap items-center gap-2">
        <div class="relative min-w-[180px] flex-1">
          <MdiIcon
            :path="mdiMagnify"
            :size="15"
            class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-slate-500"
          />
          <input
            v-model="query"
            class="input h-8! pl-8! pr-3! text-[12px]!"
            type="search"
            :placeholder="t('projects.files.filterPlaceholder')"
            :aria-label="t('projects.files.filterAria')"
          />
        </div>
        <button
          class="btn btn-sm"
          :class="{ 'accent-ring': showHidden }"
          type="button"
          :title="showHidden ? t('projects.files.hideDotfiles') : t('projects.files.showHidden')"
          @click="showHidden = !showHidden"
        >
          <MdiIcon :path="showHidden ? mdiEyeOutline : mdiEyeOffOutline" :size="14" />
          {{ t('projects.files.hidden') }}
          <span v-if="hiddenCount > 0" class="pill pill-sm">{{ hiddenCount }}</span>
        </button>
        <div class="glass-inset flex items-center gap-0.5 p-0.5" style="border-radius: 11px">
          <button
            class="btn btn-ghost btn-icon btn-sm"
            :class="viewMode === 'grid' ? 'accent-ring bg-white/10! text-white!' : ''"
            type="button"
            :title="t('projects.files.gridView')"
            :aria-label="t('projects.files.gridView')"
            @click="viewMode = 'grid'"
          >
            <MdiIcon :path="mdiViewGridOutline" :size="15" />
          </button>
          <button
            class="btn btn-ghost btn-icon btn-sm"
            :class="viewMode === 'list' ? 'accent-ring bg-white/10! text-white!' : ''"
            type="button"
            :title="t('projects.files.listView')"
            :aria-label="t('projects.files.listView')"
            @click="viewMode = 'list'"
          >
            <MdiIcon :path="mdiViewListOutline" :size="15" />
          </button>
        </div>
      </div>

      <!-- Result summary -->
      <div
        v-if="currentFolder?.loaded && currentFolder.exists"
        class="mt-2.5 flex items-center justify-between gap-2 px-1 text-[11px] text-slate-500"
      >
        <span>{{ visibleSummary }}</span>
        <span v-if="currentFolder.loading" class="accent-text flex items-center gap-1">
          <MdiIcon :path="mdiRefresh" :size="12" class="spin" />
          {{ t('projects.files.refreshing') }}
        </span>
      </div>

      <div
        class="scroll-area mt-3 min-h-0 flex-1 overflow-y-auto pr-1"
        @click.self="manager.clearSelection"
        @contextmenu="manager.openMenu($event)"
      >
        <!-- Initial load or first navigation into a folder -->
        <div
          v-if="!currentFolder || (currentFolder.loading && !currentFolder.loaded)"
          class="flex h-full min-h-[220px] items-center justify-center gap-2 text-sm text-slate-400"
        >
          <MdiIcon :path="mdiRefresh" :size="18" class="spin" />
          {{ t('projects.files.readingFolder') }}
        </div>

        <!-- Load error -->
        <div
          v-else-if="currentFolder.error"
          class="glass-inset flex flex-col items-center gap-2.5 px-5 py-10 text-center"
        >
          <MdiIcon :path="mdiAlertCircle" :size="26" class="text-rose-300" />
          <p class="text-sm font-semibold text-slate-200">{{ t('projects.files.readErrorTitle') }}</p>
          <p class="max-w-lg break-words text-xs leading-relaxed text-slate-400">{{ currentFolder.error }}</p>
          <button
            class="btn btn-sm mt-1"
            type="button"
            :disabled="currentFolder.loading"
            @click="loadFolder(currentPath, true)"
          >
            <MdiIcon :path="mdiRefresh" :size="14" :class="{ spin: currentFolder.loading }" />
            {{ t('projects.files.tryAgain') }}
          </button>
        </div>

        <!-- Working directory not created yet -->
        <div
          v-else-if="!currentFolder.exists && currentPath === ''"
          class="glass-inset flex flex-col items-center gap-2.5 px-5 py-10 text-center"
        >
          <MdiIcon :path="mdiFileTreeOutline" :size="28" class="text-slate-500" />
          <p class="text-sm font-semibold text-slate-200">{{ t('projects.files.notCreatedTitle') }}</p>
          <p class="max-w-lg text-xs leading-relaxed text-slate-400">
            {{ t('projects.files.notCreatedBodyManager') }}
          </p>
          <p class="mono max-w-full break-all rounded-lg bg-black/25 px-2.5 py-1.5 text-[11px] text-slate-400">
            {{ currentFolder.resolvedPath || project.workDir }}
          </p>
          <div class="mt-1 flex flex-wrap justify-center gap-2">
            <button class="btn btn-sm" type="button" :disabled="managerBusy" @click="manager.promptNewFolder">
              <MdiIcon :path="mdiFolderPlusOutline" :size="14" />
              {{ t('projects.files.newFolder') }}
            </button>
            <button class="btn btn-sm" type="button" :disabled="managerBusy" @click="manager.uploadFiles">
              <MdiIcon :path="mdiUpload" :size="14" />
              {{ t('projects.files.uploadFiles') }}
            </button>
            <button
              class="btn btn-sm"
              type="button"
              :disabled="currentFolder.loading"
              @click="loadFolder('', true)"
            >
              <MdiIcon :path="mdiRefresh" :size="14" :class="{ spin: currentFolder.loading }" />
              {{ t('projects.files.checkAgain') }}
            </button>
          </div>
        </div>

        <!-- Subfolder disappeared -->
        <div
          v-else-if="!currentFolder.exists"
          class="glass-inset flex flex-col items-center gap-2.5 px-5 py-10 text-center"
        >
          <MdiIcon :path="mdiFolderOutline" :size="28" class="text-slate-500" />
          <p class="text-sm font-semibold text-slate-200">{{ t('projects.files.missingTitle') }}</p>
          <p class="max-w-lg break-words text-xs leading-relaxed text-slate-400">
            {{ t('projects.files.missingBody') }}
          </p>
          <button class="btn btn-sm mt-1" type="button" @click="openFolder('')">
            <MdiIcon :path="mdiFolderOpenOutline" :size="14" />
            {{ t('projects.files.backToRoot') }}
          </button>
        </div>

        <!-- Retry or refresh leaving an empty folder in flight -->
        <div
          v-else-if="currentFolder.loading && currentFolder.entries.length === 0"
          class="flex h-full min-h-[220px] items-center justify-center gap-2 text-sm text-slate-400"
        >
          <MdiIcon :path="mdiRefresh" :size="18" class="spin" />
          {{ t('projects.files.readingFolder') }}
        </div>

        <!-- Empty states -->
        <div
          v-else-if="filteredEntries.length === 0"
          class="glass-inset flex flex-col items-center gap-2.5 px-5 py-10 text-center"
        >
          <template v-if="query.trim()">
            <MdiIcon :path="mdiMagnify" :size="28" class="text-slate-500" />
            <p class="text-sm font-semibold text-slate-200">{{ t('projects.files.noMatch', { query: query.trim() }) }}</p>
            <p class="max-w-md text-xs leading-relaxed text-slate-400">
              {{ t('projects.files.noMatchBody') }}
            </p>
            <button class="btn btn-sm mt-1" type="button" @click="query = ''">{{ t('projects.files.clearFilter') }}</button>
          </template>
          <template v-else-if="hiddenCount > 0">
            <MdiIcon :path="mdiEyeOffOutline" :size="28" class="text-slate-500" />
            <p class="text-sm font-semibold text-slate-200">{{ t('projects.files.onlyHiddenTitle') }}</p>
            <p class="max-w-md text-xs leading-relaxed text-slate-400">
              {{ t(hiddenCount === 1 ? 'projects.files.onlyHiddenOne' : 'projects.files.onlyHiddenMany', { n: hiddenCount }) }}
            </p>
            <button class="btn btn-sm mt-1" type="button" @click="showHidden = true">
              <MdiIcon :path="mdiEyeOutline" :size="14" />
              {{ t('projects.files.showHidden') }}
            </button>
          </template>
          <template v-else>
            <MdiIcon :path="mdiFolderOpenOutline" :size="28" class="text-slate-500" />
            <p class="text-sm font-semibold text-slate-200">{{ t('projects.files.emptyFolderTitle') }}</p>
            <p class="max-w-md text-xs leading-relaxed text-slate-400">
              {{ t('projects.files.emptyFolderBodyManager') }}
            </p>
            <div class="mt-1 flex flex-wrap justify-center gap-2">
              <button class="btn btn-sm" type="button" :disabled="managerBusy" @click="manager.promptNewFolder">
                <MdiIcon :path="mdiFolderPlusOutline" :size="14" />
                {{ t('projects.files.newFolder') }}
              </button>
              <button class="btn btn-sm" type="button" :disabled="managerBusy" @click="manager.uploadFiles">
                <MdiIcon :path="mdiUpload" :size="14" />
                {{ t('projects.files.uploadFiles') }}
              </button>
            </div>
          </template>
        </div>

        <!-- Grid view -->
        <div
          v-else-if="viewMode === 'grid'"
          class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-2"
        >
          <button
            v-for="entry in filteredEntries"
            :key="entry.path"
            class="glass-inset glass-hover group flex min-w-0 cursor-pointer flex-col items-start gap-2 p-3 text-left"
            :class="entryClass(entry)"
            type="button"
            :data-drop-path="entry.isDir ? entry.path : currentPath"
            :title="entry.path"
            @click="onEntryClick(entry, $event)"
            @dblclick="openEntry(entry)"
            @pointerdown="manager.onPointerDown(entry, $event)"
            @contextmenu="manager.openMenu($event, entry)"
          >
            <div class="flex w-full items-start justify-between gap-2">
              <MdiIcon :path="iconFor(entry)" :size="26" :class="iconClass(entry)" />
              <span v-if="entry.isDir" class="pill pill-accent pill-sm">{{ t('projects.files.folderBadge') }}</span>
              <MdiIcon
                v-else-if="entry.isSymlink"
                :path="mdiLinkVariant"
                :size="13"
                class="text-slate-500"
              />
            </div>
            <div class="w-full min-w-0">
              <p class="line-clamp-2 break-all text-[12.5px] font-semibold leading-snug text-slate-100">
                {{ entry.name }}
              </p>
              <p class="mt-1 flex flex-wrap items-center gap-x-1.5 text-[10.5px] text-slate-500">
                <span>{{ entry.isDir ? t('projects.files.folderLabel') : formatBytes(entry.size) }}</span>
                <template v-if="entry.modifiedAt !== null">
                  <span>·</span>
                  <span>{{ formatWhen(entry.modifiedAt) }}</span>
                </template>
              </p>
            </div>
          </button>
        </div>

        <!-- List view -->
        <div v-else class="glass-inset overflow-hidden">
          <div
            class="grid grid-cols-[minmax(0,1fr)_90px_110px] gap-3 border-b border-white/[0.06] px-3 py-2 text-[10px] font-bold uppercase tracking-wider text-slate-500"
          >
            <span>{{ t('projects.files.headers.name') }}</span>
            <span class="text-right">{{ t('projects.files.headers.size') }}</span>
            <span class="text-right">{{ t('projects.files.headers.modified') }}</span>
          </div>
          <button
            v-for="entry in filteredEntries"
            :key="entry.path"
            class="grid w-full cursor-pointer grid-cols-[minmax(0,1fr)_90px_110px] items-center gap-3 border-b border-white/[0.04] px-3 py-2 text-left transition last:border-b-0 hover:bg-white/[0.05]"
            :class="entryClass(entry)"
            type="button"
            :data-drop-path="entry.isDir ? entry.path : currentPath"
            :title="entry.path"
            @click="onEntryClick(entry, $event)"
            @dblclick="openEntry(entry)"
            @pointerdown="manager.onPointerDown(entry, $event)"
            @contextmenu="manager.openMenu($event, entry)"
          >
            <span class="flex min-w-0 items-center gap-2">
              <MdiIcon :path="iconFor(entry)" :size="18" :class="iconClass(entry)" class="flex-none" />
              <span class="truncate text-[12.5px] font-semibold" :class="entry.isDir ? 'text-white' : 'text-slate-200'">
                {{ entry.name }}
              </span>
              <MdiIcon v-if="entry.isSymlink" :path="mdiLinkVariant" :size="12" class="flex-none text-slate-500" />
            </span>
            <span class="mono text-right text-[11px] text-slate-400">
              {{ entry.isDir ? '—' : formatBytes(entry.size) }}
            </span>
            <span class="text-right text-[11px] text-slate-500">{{ formatWhen(entry.modifiedAt) }}</span>
          </button>
        </div>
      </div>
    </section>

    <!-- Context menu -->
    <div
      v-if="menuOpen"
      class="glass fixed z-40 min-w-[180px] p-1.5 shadow-xl"
      :style="{ left: `${menuX}px`, top: `${menuY}px` }"
      @click.stop
    >
      <button
        v-if="singleSelection"
        class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-slate-200 hover:bg-white/10"
        type="button"
        @click="openSelected"
      >
        <MdiIcon :path="mdiFolderOpenOutline" :size="14" />
        {{ t('common.actions.open') }}
      </button>
      <button
        class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-slate-200 hover:bg-white/10"
        type="button"
        @click="manager.promptNewFolder"
      >
        <MdiIcon :path="mdiFolderPlusOutline" :size="14" />
        {{ t('projects.files.newFolder') }}
      </button>
      <button
        class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-slate-200 hover:bg-white/10 disabled:opacity-40"
        type="button"
        :disabled="selectedCount === 0"
        @click="manager.downloadSelected"
      >
        <MdiIcon :path="mdiFolderDownloadOutline" :size="14" />
        {{ t('projects.files.download') }}
      </button>
      <button
        class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-slate-200 hover:bg-white/10 disabled:opacity-40"
        type="button"
        :disabled="!singleSelection"
        @click="manager.promptRename"
      >
        <MdiIcon :path="mdiPencilOutline" :size="14" />
        {{ t('projects.files.rename') }}
      </button>
      <button
        class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-slate-200 hover:bg-white/10 disabled:opacity-40"
        type="button"
        :disabled="selectedCount === 0"
        @click="manager.promptMove"
      >
        <MdiIcon :path="mdiFolderMoveOutline" :size="14" />
        {{ t('projects.files.move') }}
      </button>
      <button
        class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12px] text-rose-200 hover:bg-white/10 disabled:opacity-40"
        type="button"
        :disabled="selectedCount === 0"
        @click="manager.deleteSelected"
      >
        <MdiIcon :path="mdiDeleteOutline" :size="14" />
        {{ t('common.actions.delete') }}
      </button>
    </div>

    <!-- New folder -->
    <BaseModal
      :open="newFolderOpen"
      :title="t('projects.files.newFolder')"
      :subtitle="currentPath || rootLabel"
      :icon="mdiFolderPlusOutline"
      width="max-w-md"
      @close="newFolderOpen = false"
    >
      <label class="label">{{ t('projects.files.folderName') }}</label>
      <input
        v-model="newFolderName"
        class="input"
        type="text"
        @keydown.enter="manager.createFolder"
      />
      <template #footer>
        <button class="btn btn-sm" type="button" @click="newFolderOpen = false">{{ t('common.actions.cancel') }}</button>
        <button class="btn btn-primary btn-sm" type="button" :disabled="managerBusy" @click="manager.createFolder">
          {{ t('common.actions.create') }}
        </button>
      </template>
    </BaseModal>

    <!-- Rename -->
    <BaseModal
      :open="renameOpen"
      :title="t('projects.files.rename')"
      :subtitle="primarySelection"
      :icon="mdiPencilOutline"
      width="max-w-md"
      @close="renameOpen = false"
    >
      <label class="label">{{ t('projects.files.newName') }}</label>
      <input
        v-model="renameName"
        class="input"
        type="text"
        @keydown.enter="manager.renameSelected"
      />
      <template #footer>
        <button class="btn btn-sm" type="button" @click="renameOpen = false">{{ t('common.actions.cancel') }}</button>
        <button class="btn btn-primary btn-sm" type="button" :disabled="managerBusy" @click="manager.renameSelected">
          {{ t('projects.files.rename') }}
        </button>
      </template>
    </BaseModal>

    <!-- Move -->
    <BaseModal
      :open="moveOpen"
      :title="t('projects.files.move')"
      :subtitle="t('projects.files.selected', { n: selectedCount })"
      :icon="mdiFolderMoveOutline"
      width="max-w-md"
      @close="moveOpen = false"
    >
      <label class="label">{{ t('projects.files.destinationFolder') }}</label>
      <input
        v-model="moveDest"
        class="input mono"
        type="text"
        :placeholder="t('projects.files.movePlaceholder')"
        @keydown.enter="manager.moveSelected()"
      />
      <p class="field-hint">{{ t('projects.files.moveHint') }}</p>
      <div class="mt-2 flex flex-wrap gap-1.5">
        <button class="btn btn-sm" type="button" @click="moveDest = ''">{{ t('projects.files.root') }}</button>
        <button
          v-if="currentPath"
          class="btn btn-sm"
          type="button"
          @click="moveDest = parentOf(currentPath)"
        >
          {{ t('projects.files.parentFolder') }}
        </button>
        <button class="btn btn-sm" type="button" @click="moveDest = currentPath">{{ t('projects.files.currentFolder') }}</button>
      </div>
      <template #footer>
        <button class="btn btn-sm" type="button" @click="moveOpen = false">{{ t('common.actions.cancel') }}</button>
        <button class="btn btn-primary btn-sm" type="button" :disabled="managerBusy" @click="manager.moveSelected()">
          {{ t('projects.files.move') }}
        </button>
      </template>
    </BaseModal>

    <!-- Read-only file preview -->
    <BaseModal
      :open="previewOpen"
      :title="previewTarget?.name || t('projects.files.previewTitle')"
      :subtitle="previewTarget?.path || ''"
      :icon="previewTarget ? iconFor(previewTarget) : mdiFileOutline"
      width="max-w-4xl"
      @close="closePreview"
    >
      <div
        v-if="previewLoading"
        class="flex items-center justify-center gap-2 py-12 text-sm text-slate-400"
      >
        <MdiIcon :path="mdiRefresh" :size="18" class="spin" />
        {{ t('projects.files.readingFile') }}
      </div>

      <div
        v-else-if="previewError"
        class="glass-inset flex flex-col items-center gap-2.5 px-5 py-8 text-center"
      >
        <MdiIcon :path="mdiAlertCircle" :size="24" class="text-rose-300" />
        <p class="text-sm font-semibold text-slate-200">{{ t('projects.files.readFileError') }}</p>
        <p class="max-w-lg break-words text-xs leading-relaxed text-slate-400">{{ previewError }}</p>
        <button
          class="btn btn-sm mt-1"
          type="button"
          @click="previewTarget && openPreview(previewTarget)"
        >
          <MdiIcon :path="mdiRefresh" :size="14" />
          {{ t('projects.files.tryAgain') }}
        </button>
      </div>

      <template v-else-if="preview">
        <div
          v-if="preview.binary"
          class="glass-inset flex flex-col items-center gap-2 px-5 py-10 text-center"
        >
          <MdiIcon :path="mdiFileOutline" :size="30" class="text-slate-500" />
          <p class="text-sm font-semibold text-slate-200">{{ t('projects.files.binaryTitle') }}</p>
          <p class="max-w-md text-xs leading-relaxed text-slate-400">
            {{ t('projects.files.binaryBody', { size: formatBytes(preview.size) }) }}
          </p>
        </div>
        <template v-else>
          <div
            v-if="preview.truncated"
            class="mb-3 flex items-start gap-2.5 rounded-2xl border border-amber-400/25 bg-amber-400/10 px-3.5 py-2.5 text-[12px] text-amber-200"
          >
            <MdiIcon :path="mdiAlertCircle" :size="15" class="mt-0.5 flex-none" />
            <p class="min-w-0 break-words">
              {{ t('projects.files.truncated', { limit: PREVIEW_LIMIT_LABEL, size: formatBytes(preview.size) }) }}
            </p>
          </div>
          <pre
            v-if="preview.content"
            class="code-surface scroll-area max-h-[55vh] overflow-auto whitespace-pre p-4 text-[12px] leading-relaxed text-slate-200"
          >{{ preview.content }}</pre>
          <p v-else class="py-8 text-center text-sm text-slate-400">{{ t('projects.files.emptyFile') }}</p>
        </template>
      </template>

      <template #footer>
        <span class="mr-auto text-[11px] text-slate-500">
          {{ t('projects.files.readOnlyPreview') }}<template v-if="preview"> · {{ formatBytes(preview.size) }}</template>
        </span>
        <button
          v-if="preview && !preview.binary && preview.content"
          class="btn btn-sm"
          type="button"
          @click="copyPreview"
        >
          <MdiIcon :path="copied ? mdiCheck : mdiContentCopy" :size="14" />
          {{ copied ? t('projects.files.copied') : t('projects.files.copyText') }}
        </button>
        <button class="btn btn-sm" type="button" @click="closePreview">{{ t('common.actions.close') }}</button>
      </template>
    </BaseModal>
  </div>
</template>


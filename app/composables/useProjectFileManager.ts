/**
 * @file Project working directory file manager interactions.
 *
 * Owns selection, create/rename/move/delete/upload/download actions, overwrite
 * retries, pointer-based internal drag moves, OS file drops from this PC and
 * native drag-out of working directory entries back to the desktop.
 *
 * @module composables/useProjectFileManager
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T15:25:00Z
 *
 * @changelog
 *   - 2027-01-01T15:25:00Z | by AI Agent | Localized file manager dialogs, confirmations and toasts after merging language support
 *   - 2027-01-01T17:22:00+03:00 | by AI Agent | Started native drag-out when a captured pointer reaches the window edge
 *   - 2027-01-01T17:14:36+03:00 | by AI Agent | Captured the pointer during internal drags so leaving the window still starts native drag-out
 *   - 2027-01-01T14:12:00Z | by AI Agent | Added single-entry selection and drag-click suppression helpers for tree navigation
 *   - 2027-01-01T14:05:00Z | by AI Agent | Created project file manager composable for mutations, selection, pointer drag, OS drop and native drag-out
 */
import { computed, onBeforeUnmount, onMounted, ref, type ComputedRef, type Ref } from 'vue'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { startDrag } from '@crabnebula/tauri-plugin-drag'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import type { UnlistenFn } from '@tauri-apps/api/event'
import * as api from '@/lib/api'
import { t } from '@/i18n'
import type { Project, ProjectFileEntry, ProjectFileMutationResult } from '@/lib/types'
import { useUiStore } from '@/stores/ui'

/** Pixel distance before a pointer press becomes a drag. */
const DRAG_THRESHOLD = 6

/** Options supplied by the Files panel that owns listing state. */
export interface ProjectFileManagerOptions {
  /** Active project whose working directory is managed. */
  project: Ref<Project> | ComputedRef<Project> | { value: Project }
  /** Folder currently shown in the grid/list pane. */
  currentPath: Ref<string>
  /** Visible entries in the current folder after filters. */
  visibleEntries: ComputedRef<ProjectFileEntry[]>
  /** Reloads listings after a mutation. */
  refresh: () => Promise<void>
}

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
 * Returns the parent folder of a relative path.
 *
 * @private
 * @param {string} path - Relative file or folder path.
 * @returns {string} Parent folder path, or '' when the path sits at the root.
 */
function parentOf(path: string): string {
  const idx = path.lastIndexOf('/')
  return idx === -1 ? '' : path.slice(0, idx)
}

/**
 * Returns the final name of a relative path.
 *
 * @private
 * @param {string} path - Relative file or folder path.
 * @returns {string} Entry name.
 */
function nameOf(path: string): string {
  const idx = path.lastIndexOf('/')
  return idx === -1 ? path : path.slice(idx + 1)
}

/**
 * Detects a destination name conflict returned by the backend.
 *
 * @private
 * @param {unknown} error - Error thrown by a mutation.
 * @returns {boolean} True when the UI should offer overwrite.
 */
function isConflict(error: unknown): boolean {
  return /already exists/i.test(errorText(error))
}

/**
 * True when a relative path is the compose file or an env file used by deploy.
 *
 * @private
 * @param {Project} project - Active project.
 * @param {string} path - Relative path being mutated.
 * @returns {boolean} True when the change can affect the next deploy.
 */
function isSensitivePath(project: Project, path: string): boolean {
  const name = nameOf(path).toLowerCase()
  const compose = (project.composeFilename || 'docker-compose.yml').toLowerCase()
  return (
    name === compose ||
    name === 'compose.yml' ||
    name === 'compose.yaml' ||
    name === 'docker-compose.yml' ||
    name === 'docker-compose.yaml' ||
    name === '.env' ||
    name.startsWith('.env.')
  )
}

/**
 * Reads a drop-target folder path from the element under a pointer.
 *
 * @private
 * @param {number} clientX - Viewport X coordinate.
 * @param {number} clientY - Viewport Y coordinate.
 * @returns {string|null} Folder relative path, or null when no target is under the point.
 */
function dropPathFromPoint(clientX: number, clientY: number): string | null {
  const node = document.elementFromPoint(clientX, clientY)
  if (!(node instanceof Element)) return null
  const host = node.closest('[data-drop-path]')
  if (!host) return null
  return host.getAttribute('data-drop-path')
}

/**
 * Manages working-directory file operations for the project Files tab.
 *
 * @param {ProjectFileManagerOptions} options - Project, current folder, visible entries and refresh callback.
 * @returns {object} Reactive manager state and action helpers.
 */
export function useProjectFileManager(options: ProjectFileManagerOptions) {
  const ui = useUiStore()

  /** Selected relative paths in the current view. */
  const selected = ref<string[]>([])
  /** Path used as the anchor for Shift-click range selection. */
  const lastSelected = ref('')
  /** True while a mutation or transfer is running. */
  const busy = ref(false)
  /** Folder path currently highlighted as an internal or OS drop target. */
  const dropTarget = ref<string | null>(null)
  /** True while OS files or folders are hovering the window. */
  const osDragActive = ref(false)
  /** Paths currently being pointer-dragged inside the app. */
  const dragging = ref<string[]>([])
  /** True after the pointer moved far enough to start a drag. */
  const dragActive = ref(false)
  /** True when the native OS drag-out has taken over the gesture. */
  const nativeDragStarted = ref(false)
  /** Context menu visibility. */
  const menuOpen = ref(false)
  /** Context menu viewport coordinates. */
  const menuX = ref(0)
  const menuY = ref(0)
  /** Whether the new-folder modal is open. */
  const newFolderOpen = ref(false)
  /** Name typed in the new-folder modal. */
  const newFolderName = ref(t('projects.files.defaultNewFolder'))
  /** Whether the rename modal is open. */
  const renameOpen = ref(false)
  /** Name typed in the rename modal. */
  const renameName = ref('')
  /** Path currently being renamed. */
  const renameTarget = ref('')
  /** Whether the move modal is open. */
  const moveOpen = ref(false)
  /** Destination folder typed or chosen in the move modal. */
  const moveDest = ref('')

  /** Pointer origin used to detect drag start. */
  let dragStartX = 0
  let dragStartY = 0
  /** Element that currently owns pointer capture for an in-progress drag. */
  let captureEl: HTMLElement | null = null
  /** Pointer id captured for the in-progress drag. */
  let capturePointerId: number | null = null
  /** Paths captured when the pointer press began. */
  let dragPaths: string[] = []
  /** True after a drag completed so the following click is ignored. */
  let suppressClick = false
  /** Unlisten handle for native OS drag-drop events. */
  let unlistenOsDrop: UnlistenFn | null = null
  /** Cached local paths prepared for native drag-out. */
  let stagedDrag: { localPaths: string[]; iconPath: string } | null = null
  /** Token invalidating stale drag-out staging. */
  let stageSeq = 0

  /** Currently selected entries that still exist in the visible list or tree selection. */
  const selectedCount = computed(() => selected.value.length)
  /** True when exactly one path is selected. */
  const singleSelection = computed(() => selected.value.length === 1)
  /** First selected path, when any. */
  const primarySelection = computed(() => selected.value[0] ?? '')

  /**
   * Returns whether a relative path is currently selected.
   *
   * @param {string} path - Relative file or folder path.
   * @returns {boolean} True when selected.
   */
  function isSelected(path: string): boolean {
    return selected.value.includes(path)
  }

  /**
   * Replaces the current selection.
   *
   * @param {string[]} paths - Relative paths to select.
   * @returns {void}
   */
  function setSelected(paths: string[]): void {
    selected.value = [...new Set(paths)]
    lastSelected.value = selected.value[selected.value.length - 1] ?? ''
  }

  /**
   * Clears the current selection and context menu.
   *
   * @returns {void}
   */
  function clearSelection(): void {
    selected.value = []
    lastSelected.value = ''
    closeMenu()
  }

  /**
   * Selects a single entry without changing the current folder.
   *
   * @param {ProjectFileEntry} entry - Folder or file to select.
   * @returns {void}
   */
  function selectOnly(entry: ProjectFileEntry): void {
    setSelected([entry.path])
  }

  /**
   * Consumes the click-suppression flag set after a completed drag.
   *
   * @returns {boolean} True when the current click should be ignored.
   */
  function consumeSuppressedClick(): boolean {
    if (!suppressClick) return false
    suppressClick = false
    return true
  }

  /**
   * Handles click selection, including Ctrl/Cmd toggle and Shift ranges.
   *
   * @param {ProjectFileEntry} entry - Clicked folder or file.
   * @param {MouseEvent} event - Click event carrying modifier keys.
   * @returns {void}
   */
  function selectEntry(entry: ProjectFileEntry, event: MouseEvent): void {
    if (suppressClick) {
      suppressClick = false
      return
    }
    const path = entry.path
    if (event.shiftKey && lastSelected.value) {
      const paths = options.visibleEntries.value.map((item) => item.path)
      const start = paths.indexOf(lastSelected.value)
      const end = paths.indexOf(path)
      if (start !== -1 && end !== -1) {
        const [from, to] = start < end ? [start, end] : [end, start]
        setSelected(paths.slice(from, to + 1))
        return
      }
    }
    if (event.ctrlKey || event.metaKey) {
      if (isSelected(path)) {
        selected.value = selected.value.filter((item) => item !== path)
      } else {
        selected.value = [...selected.value, path]
      }
      lastSelected.value = path
      return
    }
    setSelected([path])
  }

  /**
   * Selects every visible entry in the current folder.
   *
   * @returns {void}
   */
  function selectAllVisible(): void {
    setSelected(options.visibleEntries.value.map((entry) => entry.path))
  }

  /**
   * Closes the context menu.
   *
   * @returns {void}
   */
  function closeMenu(): void {
    menuOpen.value = false
  }

  /**
   * Opens the context menu for an entry, selecting it when needed.
   *
   * @param {MouseEvent} event - Contextmenu event.
   * @param {ProjectFileEntry} [entry] - Entry under the pointer; omitted for empty pane clicks.
   * @returns {void}
   */
  function openMenu(event: MouseEvent, entry?: ProjectFileEntry): void {
    event.preventDefault()
    if (entry && !isSelected(entry.path)) setSelected([entry.path])
    menuX.value = event.clientX
    menuY.value = event.clientY
    menuOpen.value = true
  }

  /**
   * Warns when a mutation touches compose or env files used by deploy.
   *
   * @private
   * @param {string[]} paths - Relative paths about to change.
   * @returns {Promise<boolean>} True when the user continues.
   */
  async function confirmSensitive(paths: string[]): Promise<boolean> {
    const project = options.project.value
    const hits = paths.filter((path) => isSensitivePath(project, path))
    if (hits.length === 0) return true
    return ui.confirm({
      title: t('projects.files.sensitiveTitle'),
      message: t('projects.files.sensitiveMessage', { names: hits.map(nameOf).join(', ') }),
      confirmLabel: t('projects.files.continue'),
      danger: false,
    })
  }

  /**
   * Runs a mutation, retrying with overwrite after a name conflict.
   *
   * @private
   * @param {(overwrite: boolean) => Promise<ProjectFileMutationResult>} run - Mutation callback.
   * @param {string} conflictTitle - Confirm dialog title shown on conflict.
   * @returns {Promise<ProjectFileMutationResult|null>} Result, or null when cancelled.
   */
  async function runMutation(
    run: (overwrite: boolean) => Promise<ProjectFileMutationResult>,
    conflictTitle: string,
  ): Promise<ProjectFileMutationResult | null> {
    try {
      return await run(false)
    } catch (error: unknown) {
      if (!isConflict(error)) throw error
      const ok = await ui.confirm({
        title: conflictTitle,
        message: t('projects.files.conflictMessage', { error: errorText(error) }),
        confirmLabel: t('projects.files.replace'),
      })
      if (!ok) return null
      return run(true)
    }
  }

  /**
   * Executes a manager action with busy state, toasts and a listing refresh.
   *
   * @private
   * @param {() => Promise<ProjectFileMutationResult|null>} action - Action body.
   * @returns {Promise<void>} Resolves when the action settles.
   */
  async function withBusy(action: () => Promise<ProjectFileMutationResult | null>): Promise<void> {
    if (busy.value) return
    busy.value = true
    closeMenu()
    try {
      const result = await action()
      if (!result) return
      ui.toast(result.message, 'success')
      selected.value = result.paths
      await options.refresh()
    } catch (error: unknown) {
      ui.toast(errorText(error), 'error')
    } finally {
      busy.value = false
    }
  }

  /**
   * Opens the new-folder modal for the current directory.
   *
   * @returns {void}
   */
  function promptNewFolder(): void {
    newFolderName.value = t('projects.files.defaultNewFolder')
    newFolderOpen.value = true
    closeMenu()
  }

  /**
   * Creates the folder named in the new-folder modal.
   *
   * @returns {Promise<void>} Resolves when the folder is created or the action fails.
   */
  async function createFolder(): Promise<void> {
    const name = newFolderName.value.trim()
    if (!name) {
      ui.toast(t('projects.files.enterFolderName'), 'error')
      return
    }
    newFolderOpen.value = false
    await withBusy(() => api.createProjectFolder(options.project.value.id, options.currentPath.value, name))
  }

  /**
   * Opens the rename modal for the current single selection.
   *
   * @returns {void}
   */
  function promptRename(): void {
    if (!singleSelection.value) return
    renameTarget.value = primarySelection.value
    renameName.value = nameOf(renameTarget.value)
    renameOpen.value = true
    closeMenu()
  }

  /**
   * Renames the entry chosen in the rename modal.
   *
   * @returns {Promise<void>} Resolves when the rename finishes or is cancelled.
   */
  async function renameSelected(): Promise<void> {
    const path = renameTarget.value
    const name = renameName.value.trim()
    if (!path || !name) {
      ui.toast(t('projects.files.enterNewName'), 'error')
      return
    }
    renameOpen.value = false
    if (!(await confirmSensitive([path]))) return
    await withBusy(() =>
      runMutation(
        (overwrite) => api.renameProjectEntry(options.project.value.id, path, name, overwrite),
        t('projects.files.replaceNamed', { name }),
      ),
    )
  }

  /**
   * Opens the move modal for the current selection.
   *
   * @returns {void}
   */
  function promptMove(): void {
    if (selected.value.length === 0) return
    moveDest.value = options.currentPath.value
    moveOpen.value = true
    closeMenu()
  }

  /**
   * Moves the current selection into a destination folder.
   *
   * @param {string} [dest] - Destination folder; defaults to the move modal value.
   * @returns {Promise<void>} Resolves when the move finishes or is cancelled.
   */
  async function moveSelected(dest?: string): Promise<void> {
    const paths = [...selected.value]
    if (paths.length === 0) return
    const target = (dest ?? moveDest.value).trim()
    moveOpen.value = false
    if (paths.every((path) => parentOf(path) === target)) {
      ui.toast(t('projects.files.alreadyInFolder'), 'info')
      return
    }
    if (!(await confirmSensitive(paths))) return
    await withBusy(() =>
      runMutation(
        (overwrite) => api.moveProjectEntries(options.project.value.id, paths, target, overwrite),
        t('projects.files.replaceItems'),
      ),
    )
  }

  /**
   * Deletes the current selection after confirmation.
   *
   * @returns {Promise<void>} Resolves when deletion finishes or is cancelled.
   */
  async function deleteSelected(): Promise<void> {
    const paths = [...selected.value]
    if (paths.length === 0) return
    closeMenu()
    if (!(await confirmSensitive(paths))) return
    const label = paths.length === 1 ? `“${nameOf(paths[0])}”` : t('projects.files.deleteItems', { n: paths.length })
    const ok = await ui.confirm({
      title: t('projects.files.deleteTitle', { label }),
      message: t('projects.files.deleteMessage'),
      confirmLabel: t('common.actions.delete'),
    })
    if (!ok) return
    await withBusy(() => api.deleteProjectEntries(options.project.value.id, paths))
    selected.value = []
  }

  /**
   * Uploads local PC paths into a working-directory folder.
   *
   * @param {string[]} localPaths - Absolute paths on this PC.
   * @param {string} dest - Destination folder relative path.
   * @returns {Promise<void>} Resolves when the upload finishes or is cancelled.
   */
  async function uploadLocalPaths(localPaths: string[], dest: string): Promise<void> {
    if (localPaths.length === 0) return
    const names = localPaths.map((path) => nameOf(path.replace(/\\/g, '/')))
    if (!(await confirmSensitive(names.map((name) => (dest ? `${dest}/${name}` : name))))) return
    await withBusy(() =>
      runMutation(
        (overwrite) => api.uploadProjectPaths(options.project.value.id, localPaths, dest, overwrite),
        t('projects.files.replaceItems'),
      ),
    )
  }

  /**
   * Opens a file picker and uploads the chosen files into the current folder.
   *
   * @returns {Promise<void>} Resolves when the picker and upload settle.
   */
  async function uploadFiles(): Promise<void> {
    const selectedPaths = await openDialog({
      title: t('projects.files.uploadFilesTitle'),
      multiple: true,
    })
    if (!selectedPaths) return
    const paths = Array.isArray(selectedPaths) ? selectedPaths : [selectedPaths]
    await uploadLocalPaths(paths, options.currentPath.value)
  }

  /**
   * Opens a folder picker and uploads the chosen folders into the current folder.
   *
   * @returns {Promise<void>} Resolves when the picker and upload settle.
   */
  async function uploadFolders(): Promise<void> {
    const selectedPaths = await openDialog({
      title: t('projects.files.uploadFoldersTitle'),
      directory: true,
      multiple: true,
    })
    if (!selectedPaths) return
    const paths = Array.isArray(selectedPaths) ? selectedPaths : [selectedPaths]
    await uploadLocalPaths(paths, options.currentPath.value)
  }

  /**
   * Downloads the current selection to a folder on this PC.
   *
   * @returns {Promise<void>} Resolves when the download finishes or is cancelled.
   */
  async function downloadSelected(): Promise<void> {
    const paths = [...selected.value]
    if (paths.length === 0) {
      ui.toast(t('projects.files.selectToDownload'), 'info')
      return
    }
    closeMenu()
    const dest = await openDialog({
      title: t('projects.files.downloadTitle'),
      directory: true,
      multiple: false,
    })
    if (!dest || Array.isArray(dest)) return
    await withBusy(() =>
      runMutation(
        (overwrite) => api.downloadProjectPaths(options.project.value.id, paths, dest, overwrite),
        t('projects.files.replaceOnPc'),
      ),
    )
  }

  /**
   * Prepares local paths so a later pointer exit can start native drag-out.
   *
   * @private
   * @param {string[]} paths - Relative working-directory paths.
   * @returns {Promise<void>} Resolves when staging finishes or fails.
   */
  async function stageDragOut(paths: string[]): Promise<void> {
    const seq = ++stageSeq
    stagedDrag = null
    try {
      const prepared = await api.prepareProjectDragOut(options.project.value.id, paths)
      if (seq !== stageSeq) return
      stagedDrag = prepared
    } catch {
      if (seq !== stageSeq) return
      stagedDrag = null
    }
  }

  /**
   * Starts native drag-out of the current drag selection onto this PC.
   *
   * @private
   * @returns {Promise<void>} Resolves when the native drag starts or falls back.
   */
  async function beginNativeDragOut(): Promise<void> {
    if (nativeDragStarted.value || dragPaths.length === 0) return
    nativeDragStarted.value = true
    releasePointerCapture()
    try {
      if (!stagedDrag) {
        stagedDrag = await api.prepareProjectDragOut(options.project.value.id, dragPaths)
      }
      await startDrag({
        item: stagedDrag.localPaths,
        icon: stagedDrag.iconPath,
        mode: 'copy',
      })
    } catch (error: unknown) {
      ui.toast(t('projects.files.dragError', { error: errorText(error) }), 'error')
    } finally {
      endPointerDrag()
    }
  }

  /**
   * Releases pointer capture taken at the start of a drag.
   *
   * @private
   * @returns {void}
   */
  function releasePointerCapture(): void {
    if (captureEl && capturePointerId !== null) {
      try {
        if (captureEl.hasPointerCapture(capturePointerId)) {
          captureEl.releasePointerCapture(capturePointerId)
        }
      } catch {
        // Capture may already be gone if the element unmounted.
      }
    }
    captureEl = null
    capturePointerId = null
  }

  /**
   * Clears pointer-drag state.
   *
   * @private
   * @returns {void}
   */
  function endPointerDrag(): void {
    releasePointerCapture()
    dragging.value = []
    dragActive.value = false
    dropTarget.value = osDragActive.value ? dropTarget.value : null
    dragPaths = []
    nativeDragStarted.value = false
  }

  /**
   * Starts tracking a potential pointer drag from an entry.
   *
   * @param {ProjectFileEntry} entry - Entry under the pointer.
   * @param {PointerEvent} event - Pointer press event.
   * @returns {void}
   */
  function onPointerDown(entry: ProjectFileEntry, event: PointerEvent): void {
    if (event.button !== 0 || busy.value) return
    if (!isSelected(entry.path)) setSelected([entry.path])
    dragStartX = event.clientX
    dragStartY = event.clientY
    dragPaths = selected.value.includes(entry.path) ? [...selected.value] : [entry.path]
    dragging.value = [...dragPaths]
    dragActive.value = false
    nativeDragStarted.value = false
    const target = event.currentTarget
    if (target instanceof HTMLElement) {
      try {
        target.setPointerCapture(event.pointerId)
        captureEl = target
        capturePointerId = event.pointerId
      } catch {
        captureEl = null
        capturePointerId = null
      }
    }
    void stageDragOut(dragPaths)
  }

  /**
   * Starts native drag-out when a captured pointer leaves the app window.
   *
   * @private
   * @param {PointerEvent} event - Pointer leave or cancel event.
   * @returns {void}
   */
  function onPointerLeaveWindow(event: PointerEvent): void {
    if (dragPaths.length === 0 || nativeDragStarted.value) return
    if (!dragActive.value) {
      const dx = event.clientX - dragStartX
      const dy = event.clientY - dragStartY
      if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return
      dragActive.value = true
    }
    void beginNativeDragOut()
  }

  /**
   * Starts native drag-out when the mouse leaves the document.
   *
   * @private
   * @param {MouseEvent} event - Mouse leave event.
   * @returns {void}
   */
  function onMouseLeaveWindow(event: MouseEvent): void {
    onPointerLeaveWindow(event as unknown as PointerEvent)
  }

  /**
   * Returns whether the pointer is at or beyond the app window edge.
   *
   * WebView2 may stop delivering coordinates past the window, so a small inset
   * still counts as leaving and starts native drag-out.
   *
   * @private
   * @param {PointerEvent|MouseEvent} event - Pointer or mouse event with viewport and screen coordinates.
   * @returns {boolean} True when the pointer is leaving the window.
   */
  function isPointerOutsideWindow(event: PointerEvent | MouseEvent): boolean {
    const edge = 12
    if (
      event.clientX <= edge ||
      event.clientY <= edge ||
      event.clientX >= window.innerWidth - edge ||
      event.clientY >= window.innerHeight - edge
    ) {
      return true
    }
    return (
      event.screenX <= window.screenX + edge ||
      event.screenY <= window.screenY + edge ||
      event.screenX >= window.screenX + window.outerWidth - edge ||
      event.screenY >= window.screenY + window.outerHeight - edge
    )
  }

  /**
   * Updates internal drag highlighting or starts native drag-out at the window edge.
   *
   * @private
   * @param {PointerEvent} event - Pointer move event.
   * @returns {void}
   */
  function onPointerMove(event: PointerEvent): void {
    if (dragPaths.length === 0 || nativeDragStarted.value) return
    const dx = event.clientX - dragStartX
    const dy = event.clientY - dragStartY
    if (!dragActive.value && Math.hypot(dx, dy) < DRAG_THRESHOLD) return
    dragActive.value = true
    if (isPointerOutsideWindow(event)) {
      void beginNativeDragOut()
      return
    }
    dropTarget.value = dropPathFromPoint(event.clientX, event.clientY)
  }

  /**
   * Completes an internal drop onto a folder, or cancels the drag.
   *
   * @private
   * @param {PointerEvent} event - Pointer release event.
   * @returns {void}
   */
  function onPointerUp(event: PointerEvent): void {
    if (dragPaths.length === 0) return
    const wasDragging = dragActive.value
    const paths = [...dragPaths]
    const target = dropPathFromPoint(event.clientX, event.clientY)
    endPointerDrag()
    stageSeq += 1
    stagedDrag = null
    if (!wasDragging) return
    suppressClick = true
    if (target === null) return
    selected.value = paths
    void moveSelected(target)
  }

  /**
   * Handles native OS drag-drop events from this PC onto the Files tab.
   *
   * @private
   * @param {object} payload - Tauri drag-drop payload.
   * @returns {void}
   */
  function onOsDragDrop(payload: {
    type: string
    paths?: string[]
    position?: { x: number; y: number }
  }): void {
    if (payload.type === 'leave') {
      osDragActive.value = false
      dropTarget.value = null
      return
    }
    const dpr = window.devicePixelRatio || 1
    const x = (payload.position?.x ?? 0) / dpr
    const y = (payload.position?.y ?? 0) / dpr
    if (payload.type === 'enter' || payload.type === 'over') {
      osDragActive.value = true
      dropTarget.value = dropPathFromPoint(x, y) ?? options.currentPath.value
      return
    }
    if (payload.type === 'drop') {
      osDragActive.value = false
      const dest = dropPathFromPoint(x, y) ?? options.currentPath.value
      dropTarget.value = null
      const paths = payload.paths ?? []
      void uploadLocalPaths(paths, dest)
    }
  }

  /**
   * Handles keyboard shortcuts for the file manager.
   *
   * @param {KeyboardEvent} event - Window keydown event.
   * @returns {void}
   */
  function onKeydown(event: KeyboardEvent): void {
    const target = event.target
    if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return
    if (event.key === 'Escape') {
      closeMenu()
      return
    }
    if (event.key === 'Delete') {
      event.preventDefault()
      void deleteSelected()
      return
    }
    if (event.key === 'F2') {
      event.preventDefault()
      promptRename()
      return
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a') {
      event.preventDefault()
      selectAllVisible()
    }
  }

  onMounted(async () => {
    window.addEventListener('pointermove', onPointerMove)
    window.addEventListener('pointerup', onPointerUp)
    window.addEventListener('pointercancel', onPointerLeaveWindow)
    document.documentElement.addEventListener('pointerleave', onPointerLeaveWindow)
    document.addEventListener('mouseleave', onMouseLeaveWindow)
    window.addEventListener('mouseleave', onMouseLeaveWindow)
    window.addEventListener('keydown', onKeydown)
    window.addEventListener('click', closeMenu)
    try {
      unlistenOsDrop = await getCurrentWebview().onDragDropEvent((event) => {
        onOsDragDrop(event.payload)
      })
    } catch {
      unlistenOsDrop = null
    }
  })

  onBeforeUnmount(() => {
    window.removeEventListener('pointermove', onPointerMove)
    window.removeEventListener('pointerup', onPointerUp)
    window.removeEventListener('pointercancel', onPointerLeaveWindow)
    document.documentElement.removeEventListener('pointerleave', onPointerLeaveWindow)
    document.removeEventListener('mouseleave', onMouseLeaveWindow)
    window.removeEventListener('mouseleave', onMouseLeaveWindow)
    window.removeEventListener('keydown', onKeydown)
    window.removeEventListener('click', closeMenu)
    releasePointerCapture()
    unlistenOsDrop?.()
    unlistenOsDrop = null
    stageSeq += 1
  })

  return {
    selected,
    selectedCount,
    singleSelection,
    primarySelection,
    busy,
    dropTarget,
    osDragActive,
    dragging,
    dragActive,
    menuOpen,
    menuX,
    menuY,
    newFolderOpen,
    newFolderName,
    renameOpen,
    renameName,
    moveOpen,
    moveDest,
    isSelected,
    clearSelection,
    selectOnly,
    consumeSuppressedClick,
    selectEntry,
    selectAllVisible,
    openMenu,
    closeMenu,
    promptNewFolder,
    createFolder,
    promptRename,
    renameSelected,
    promptMove,
    moveSelected,
    deleteSelected,
    uploadFiles,
    uploadFolders,
    downloadSelected,
    onPointerDown,
  }
}

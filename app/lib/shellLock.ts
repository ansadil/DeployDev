/**
 * @file Desktop shell lock for selection, native menus and inspection.
 *
 * Disables the browser-style context menu and common DevTools shortcuts so the
 * Tauri window behaves like a native app. Custom in-app context menus still
 * receive the contextmenu event because this lock only calls preventDefault.
 *
 * @module lib/shellLock
 * @author Eng.Adel
 * @since 2027-01-01
 * @lastModified 2027-01-01T14:39:28Z
 *
 * @changelog
 *   - 2027-01-01T14:39:28Z | by AI Agent | Blocked the native context menu and inspect shortcuts so the desktop shell stays closed to browser chrome
 */

/**
 * Returns true when a keyboard event is a common DevTools or inspect shortcut.
 *
 * @private
 * @param {KeyboardEvent} event - Window keydown event.
 * @returns {boolean} True when the shortcut should be suppressed.
 */
function isInspectShortcut(event: KeyboardEvent): boolean {
  const key = event.key.toUpperCase()
  if (key === 'F12') return true
  if (event.ctrlKey && event.shiftKey && (key === 'I' || key === 'J' || key === 'C')) return true
  if (event.metaKey && event.altKey && key === 'I') return true
  return false
}

/**
 * Suppresses the native browser context menu while leaving app handlers intact.
 *
 * @private
 * @param {MouseEvent} event - Document contextmenu event.
 * @returns {void}
 */
function onContextMenu(event: MouseEvent): void {
  event.preventDefault()
}

/**
 * Blocks inspect and DevTools keyboard shortcuts from reaching the webview.
 *
 * @private
 * @param {KeyboardEvent} event - Window keydown event.
 * @returns {void}
 */
function onKeyDown(event: KeyboardEvent): void {
  if (!isInspectShortcut(event)) return
  event.preventDefault()
  event.stopPropagation()
}

/**
 * Installs document-level listeners that hide native menus and inspection.
 *
 * Safe to call once during bootstrap. Custom `@contextmenu` handlers still run
 * because the lock does not stop event propagation.
 *
 * @returns {void}
 */
export function installShellLock(): void {
  document.addEventListener('contextmenu', onContextMenu)
  window.addEventListener('keydown', onKeyDown, true)
}

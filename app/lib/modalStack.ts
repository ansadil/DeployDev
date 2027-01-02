/**
 * @file Stack of open modal dialogs used to route Escape and backdrop dismissal.
 *
 * Nested dialogs such as a confirmation over a networks modal must close from
 * the top down. This module tracks open order so only the topmost dialog
 * handles dismiss gestures and each dialog can raise its stacking order.
 *
 * @module lib/modalStack
 * @author Eng.Adel
 * @since 2027-01-02
 * @lastModified 2027-01-02T12:05:00+03:00
 *
 * @changelog
 *   - 2027-01-02T12:05:00+03:00 | by AI Agent | Added an open-modal stack so confirm dialogs stay above parent modals and close without dismissing them
 */

/** Open modal tokens in mount order, oldest first. */
const stack: number[] = []
/** Monotonic token source for modal instances. */
let sequence = 0

/**
 * Registers an opened modal and returns its stack token.
 *
 * @returns {number} Token used to query order and unregister later.
 */
export function pushModal(): number {
  const id = ++sequence
  stack.push(id)
  return id
}

/**
 * Removes a modal token from the stack when the dialog closes or unmounts.
 *
 * @param {number} id - Token returned by {@link pushModal}.
 * @returns {void}
 */
export function popModal(id: number): void {
  const index = stack.lastIndexOf(id)
  if (index >= 0) stack.splice(index, 1)
}

/**
 * Returns whether the given modal is the topmost open dialog.
 *
 * @param {number} id - Token returned by {@link pushModal}.
 * @returns {boolean} True when this modal should handle Escape and backdrop close.
 */
export function isTopModal(id: number): boolean {
  return stack.length > 0 && stack[stack.length - 1] === id
}

/**
 * Returns the stacking index of a modal, or `-1` when it is not open.
 *
 * @param {number} id - Token returned by {@link pushModal}.
 * @returns {number} Zero-based index from the bottom of the stack.
 */
export function modalIndex(id: number): number {
  return stack.indexOf(id)
}

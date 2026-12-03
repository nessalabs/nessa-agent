import type { PreviewBounds } from "../../host/window"

/** A native sibling view cannot be clipped by CSS. Hide it when the desktop
 * has a modal, popup, or clipped pane over the slot. The address bar stays in
 * the trusted desktop page even when navigation changes the child's origin. */
export function browserViewport(slot: HTMLElement): PreviewBounds | null {
  if (slot.closest("[inert], [hidden], [aria-hidden=true]")) return null
  const rect = slot.getBoundingClientRect()
  let left = Math.max(0, rect.left)
  let top = Math.max(0, rect.top)
  let right = Math.min(innerWidth, rect.right)
  let bottom = Math.min(innerHeight, rect.bottom)
  if (right - left < 2 || bottom - top < 2) return null
  // Intersect the padding box of every clipping or scrolling ancestor. A
  // native child is a window sibling, so the browser cannot perform this clip.
  for (let parent = slot.parentElement; parent; parent = parent.parentElement) {
    const style = getComputedStyle(parent)
    const clipsX = /^(auto|scroll|hidden|clip|overlay)$/.test(
      style.overflowX || style.overflow,
    )
    const clipsY = /^(auto|scroll|hidden|clip|overlay)$/.test(
      style.overflowY || style.overflow,
    )
    if (!clipsX && !clipsY) continue
    const box = parent.getBoundingClientRect()
    if (!parent.offsetWidth || !parent.offsetHeight) return null
    if (clipsX) {
      const scale = box.width / parent.offsetWidth
      const edge = box.left + parent.clientLeft * scale
      left = Math.max(left, edge)
      right = Math.min(right, edge + parent.clientWidth * scale)
    }
    if (clipsY) {
      const scale = box.height / parent.offsetHeight
      const edge = box.top + parent.clientTop * scale
      top = Math.max(top, edge)
      bottom = Math.min(bottom, edge + parent.clientHeight * scale)
    }
    if (right - left < 2 || bottom - top < 2) return null
  }
  const overlays = document.querySelectorAll(
    '[role="dialog"],[role="menu"],[role="listbox"],[data-browser-card]',
  )
  for (const overlay of overlays) {
    // The expanded panel covers inert workspace columns. Their listboxes
    // still have layout rectangles underneath the browser.
    if (overlay.closest("[inert]")) continue
    const box = overlay.getBoundingClientRect()
    if (
      box.width &&
      box.height &&
      box.left < right &&
      box.right > left &&
      box.top < bottom &&
      box.bottom > top &&
      getComputedStyle(overlay).visibility === "visible"
    )
      return null
  }
  if (document.elementFromPoint((left + right) / 2, (top + bottom) / 2) !== slot)
    return null
  const zoom = Number(document.documentElement.dataset.zoom ?? 1)
  return {
    left: left * zoom,
    top: top * zoom,
    width: (right - left) * zoom,
    height: (bottom - top) * zoom,
  }
}

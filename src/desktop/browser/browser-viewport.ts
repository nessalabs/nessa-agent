import type { PreviewBounds } from "../../host/window"

export type BrowserPlace =
  | { readonly kind: "shown"; readonly bounds: PreviewBounds }
  | { readonly kind: "overlay"; readonly over: readonly Element[] }
  | { readonly kind: "none" }

const none: BrowserPlace = { kind: "none" }

/** A native sibling view cannot be clipped by CSS. Hide it when the desktop
 * has a modal, popup, or clipped pane over the slot. The address bar stays in
 * the trusted desktop page even when navigation changes the child's origin. */
export function browserViewport(slot: HTMLElement): PreviewBounds | null {
  const place = browserPlace(slot)
  return place.kind === "shown" ? place.bounds : null
}

function wholeOverlay(overlay: Element, slot: Element): Element {
  const whole = overlay.closest('[data-slot="dialog-overlay"]')
  return whole && !whole.contains(slot) ? whole : overlay
}

export function browserPlace(slot: HTMLElement): BrowserPlace {
  if (slot.closest("[inert], [hidden]")) return none
  const rect = slot.getBoundingClientRect()
  let left = Math.max(0, rect.left)
  let top = Math.max(0, rect.top)
  let right = Math.min(innerWidth, rect.right)
  let bottom = Math.min(innerHeight, rect.bottom)
  if (right - left < 2 || bottom - top < 2) return none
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
    if (!parent.offsetWidth || !parent.offsetHeight) return none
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
    if (right - left < 2 || bottom - top < 2) return none
  }
  const overlays = document.querySelectorAll(
    '[role="dialog"],[role="menu"],[role="listbox"],[data-browser-card],.split-panes-shield',
  )
  const over: Element[] = []
  const within = slot.closest('[role="dialog"]:not([data-popup-window])')
  for (const overlay of overlays) {
    // The expanded panel covers inert workspace columns. Their listboxes
    // still have layout rectangles underneath the browser.
    if (overlay.closest("[inert]") || overlay.contains(slot)) continue
    if (
      within &&
      overlay.compareDocumentPosition(within) & Node.DOCUMENT_POSITION_FOLLOWING
    )
      continue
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
      over.push(wholeOverlay(overlay, slot))
  }
  if (over.length > 0) return { kind: "overlay", over }
  if (slot.closest("[aria-hidden=true]")) return none
  if (document.elementFromPoint((left + right) / 2, (top + bottom) / 2) !== slot)
    return none
  const zoom = Number(document.documentElement.dataset.zoom ?? 1)
  return {
    kind: "shown",
    bounds: {
      left: left * zoom,
      top: top * zoom,
      width: (right - left) * zoom,
      height: (bottom - top) * zoom,
    },
  }
}

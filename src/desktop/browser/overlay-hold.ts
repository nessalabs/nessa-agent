import { useLayoutEffect } from "react"

/**
 * The window's side of the page cover (page-cover.ts). An overlay drawn over a
 * native page would show only where it sticks out past the page, so while a
 * browser surface is still swapping its page for a picture, the overlays it
 * found over that page (`browserPlace`, the one judge of what is an overlay)
 * stay unseen: each carries `data-browser-held`, styled in browser-view.css.
 * Opening an overlay tells the surfaces at once, so the swap starts in the
 * same frame instead of at their next check.
 */

const held = new Map<string, readonly Element[]>()
const marked = new Set<Element>()
const listeners = new Set<() => void>()

function publish() {
  const now = new Set<Element>()
  for (const each of held.values()) for (const overlay of each) now.add(overlay)
  for (const overlay of marked)
    if (!now.has(overlay)) {
      overlay.removeAttribute("data-browser-held")
      marked.delete(overlay)
    }
  for (const overlay of now)
    if (!marked.has(overlay)) {
      overlay.setAttribute("data-browser-held", "")
      marked.add(overlay)
    }
}

/** A surface names the overlays over its page that must stay unseen for now. */
export function holdOverlays(surface: string, overlays: readonly Element[]): void {
  const had = held.get(surface) ?? []
  if (had.length === overlays.length && had.every((each, at) => each === overlays[at]))
    return
  if (overlays.length > 0) held.set(surface, overlays)
  else held.delete(surface)
  publish()
}

/** A surface asks to hear when an overlay opens, moves, or closes. */
export function listenOverlays(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function overlaysChanged(): void {
  for (const listener of [...listeners]) listener()
}

/**
 * Tells the browser surfaces whenever this overlay opens, closes, or moves
 * (`placement` names where it is drawn).
 */
export function useBrowserOverlay(open: boolean, placement = ""): void {
  useLayoutEffect(() => {
    overlaysChanged()
    return () => {
      // The overlay leaves the page after this commit; tell them once it has.
      if (open) queueMicrotask(overlaysChanged)
    }
  }, [open, placement])
}

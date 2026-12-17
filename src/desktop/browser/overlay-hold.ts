import { useLayoutEffect } from "react"

/**
 * The window's side of the page cover (page-cover.ts). An overlay drawn over a
 * native page would show only where it sticks out past the page, so a card or
 * the browser menu stays unseen (`data-browser-holding` on the root, styled in
 * browser-view.css) while any browser surface is still swapping its page for
 * a picture. Opening an overlay tells the surfaces at once, so the swap starts
 * in the same frame instead of at their next check.
 */

const holders = new Set<string>()
const listeners = new Set<() => void>()

function publish() {
  if (typeof document === "undefined") return
  const root = document.documentElement
  if (holders.size > 0) root.dataset.browserHolding = ""
  else delete root.dataset.browserHolding
}

/** A surface says whether an overlay over its page must stay unseen. */
export function holdOverlays(surface: string, holds: boolean): void {
  const had = holders.has(surface)
  if (holds === had) return
  if (holds) holders.add(surface)
  else holders.delete(surface)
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

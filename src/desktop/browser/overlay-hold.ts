import { useLayoutEffect } from "react"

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

export function holdOverlays(surface: string, overlays: readonly Element[]): void {
  const had = held.get(surface) ?? []
  if (had.length === overlays.length && had.every((each, at) => each === overlays[at]))
    return
  if (overlays.length > 0) held.set(surface, overlays)
  else held.delete(surface)
  publish()
}

export function listenOverlays(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function overlaysChanged(): void {
  for (const listener of [...listeners]) listener()
}

export function useBrowserOverlay(open: boolean, placement = ""): void {
  useLayoutEffect(() => {
    overlaysChanged()
    return () => {
      if (open) queueMicrotask(overlaysChanged)
    }
  }, [open, placement])
}

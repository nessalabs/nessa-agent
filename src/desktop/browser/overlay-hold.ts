export interface OverlayHold {
  hold(surface: string, overlays: readonly Element[]): void
  listen(listener: () => void): () => void
  changed(): void
  whenFree(overlay: Element, then: () => void): () => void
}

export function createOverlayHold(): OverlayHold {
  const held = new Map<string, readonly Element[]>()
  const marked = new Set<Element>()
  const listeners = new Set<() => void>()
  const waiting = new Map<() => void, Element>()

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
    for (const [then, overlay] of [...waiting])
      if (!marked.has(overlay) && waiting.delete(then)) then()
  }

  function hold(surface: string, overlays: readonly Element[]): void {
    const had = held.get(surface) ?? []
    if (had.length === overlays.length && had.every((each, at) => each === overlays[at]))
      return
    if (overlays.length > 0) held.set(surface, overlays)
    else held.delete(surface)
    publish()
  }

  function listen(listener: () => void): () => void {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  }

  function changed(): void {
    for (const listener of [...listeners]) listener()
  }

  function whenFree(overlay: Element, then: () => void): () => void {
    if (marked.has(overlay)) waiting.set(then, overlay)
    else then()
    return () => {
      waiting.delete(then)
    }
  }

  return { hold, listen, changed, whenFree }
}

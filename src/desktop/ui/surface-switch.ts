import { useCallback } from "react"
import { flushSync } from "react-dom"
import { reducedMotion } from "../adapters/motion-preference"

export interface SurfacePage {
  startViewTransition?: (update: () => void) => { finished: Promise<unknown> }
}

export function switchSurface(
  change: () => void,
  page: SurfacePage = document as SurfacePage,
  reduced: () => boolean = reducedMotion,
): Promise<void> {
  if (typeof page.startViewTransition !== "function" || reduced()) {
    change()
    return Promise.resolve()
  }
  return page.startViewTransition(change).finished.then(
    () => undefined,
    () => undefined,
  )
}

export function useSwitchSurface(): (update: () => void) => Promise<void> {
  return useCallback((update: () => void) => switchSurface(() => flushSync(update)), [])
}

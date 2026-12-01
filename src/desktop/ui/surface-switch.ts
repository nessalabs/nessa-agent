import { useCallback } from "react"
import { flushSync } from "react-dom"
import { reducedMotion } from "../adapters/motion-preference"

/**
 * The one way the window animates from one live view to another: a theme
 * repainting every colour, a view standing in for another in the same place.
 *
 * Two live surfaces animated on their own clocks — one fading in over another
 * that keeps painting, one sliding while the other jumps — show both at once,
 * labels over labels (CODING_STANDARDS.md, "Covers"). A switch here is one
 * coordinated transition instead: the browser photographs the window, makes
 * the change, photographs it again, and crossfades the two pictures
 * (`::view-transition-*` in `styles.css`). No
 * live layer is ever drawn through another, and nothing under the pictures
 * can be seen.
 *
 * With reduced motion, or a webview that has no view transitions, the change
 * lands at once. `nessa/one-surface` refuses `startViewTransition` anywhere
 * else.
 */
export interface SurfacePage {
  startViewTransition?: (update: () => void) => { finished: Promise<unknown> }
}

/**
 * Makes `change` — which must leave the page as it will be shown, before it
 * returns — as one crossfade from the window as it was. Resolves when the
 * crossfade has ended, or at once when there is none.
 */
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

/**
 * `switchSurface` for a React state change: `update` is committed inside the
 * transition (`flushSync`), so the second picture is the new view.
 */
export function useSwitchSurface(): (update: () => void) => Promise<void> {
  return useCallback((update: () => void) => switchSurface(() => flushSync(update)), [])
}

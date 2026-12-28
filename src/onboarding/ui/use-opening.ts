import * as React from "react"
import { beatLength, nextBeat, type OpeningBeat } from "../model/opening"

const reducedMotionQuery = "(prefers-reduced-motion: reduce)"

function subscribeToReducedMotion(callback: () => void) {
  if (typeof matchMedia === "undefined") return () => {}
  const query = matchMedia(reducedMotionQuery)
  query.addEventListener("change", callback)
  return () => query.removeEventListener("change", callback)
}

export function useReducedMotion(): boolean {
  return React.useSyncExternalStore(
    subscribeToReducedMotion,
    () => typeof matchMedia !== "undefined" && matchMedia(reducedMotionQuery).matches,
    () => false,
  )
}

function subscribeToVisibility(callback: () => void) {
  document.addEventListener("visibilitychange", callback)
  return () => document.removeEventListener("visibilitychange", callback)
}

function useOnScreen(): boolean {
  return React.useSyncExternalStore(
    subscribeToVisibility,
    () => document.visibilityState === "visible",
    () => false,
  )
}

export function useOpening(): OpeningBeat {
  const reduced = useReducedMotion()
  const onScreen = useOnScreen()
  const [beat, setBeat] = React.useState<OpeningBeat>("waiting")

  React.useEffect(() => {
    if (beat === "waiting") {
      if (onScreen) setBeat(reduced ? "open" : "glow")
      return
    }
    if (reduced) {
      setBeat("open")
      return
    }
    const length = beatLength(beat)
    if (length === undefined) return
    const timer = window.setTimeout(() => {
      setBeat(nextBeat)
    }, length)
    return () => window.clearTimeout(timer)
  }, [beat, onScreen, reduced])

  return reduced && beat !== "waiting" ? "open" : beat
}

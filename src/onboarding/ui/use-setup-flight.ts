import * as React from "react"
import { setupTrayPoint } from "../../host"
import { FLIGHT_MS, flightFrames, flightTarget } from "../model/opening"
import { useReducedMotion } from "./use-opening"

const TRAY_ASK_MS = 400

const FLIGHT_DEADLINE_MS = FLIGHT_MS + 600

export function useSetupFlight(
  finished: boolean,
  shell: React.RefObject<HTMLElement | null>,
): { flying: boolean } {
  const reduced = useReducedMotion()
  const [landed, setLanded] = React.useState(false)
  const canAnimate =
    typeof document !== "undefined" && typeof document.body?.animate === "function"
  const flying = finished && !landed && !reduced && canAnimate

  React.useEffect(() => {
    if (!flying) return
    const element = shell.current
    if (!element) {
      setLanded(true)
      return
    }
    let live = true
    let done = false
    let animation: Animation | undefined
    let deadline: ReturnType<typeof setTimeout> | undefined
    const land = () => {
      if (!live || done) return
      done = true
      setLanded(true)
    }
    const fly = (tray: { x: number; y: number } | undefined) => {
      if (!live || done || deadline !== undefined) return
      clearTimeout(asked)
      deadline = setTimeout(land, FLIGHT_DEADLINE_MS)
      const box = element.getBoundingClientRect()
      const target = flightTarget(tray, { width: innerWidth, height: innerHeight })
      try {
        animation = element.animate(flightFrames(box, target), {
          duration: FLIGHT_MS,
          fill: "forwards",
        })
      } catch {
        land()
        return
      }
      animation.finished.then(land, land)
    }
    const asked = setTimeout(() => fly(undefined), TRAY_ASK_MS)
    setupTrayPoint().then(fly, () => fly(undefined))
    return () => {
      live = false
      clearTimeout(asked)
      clearTimeout(deadline)
      if (!done) animation?.cancel()
    }
  }, [flying, shell])

  React.useEffect(() => {
    if (!finished) setLanded(false)
  }, [finished])

  return { flying }
}

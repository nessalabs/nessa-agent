import { useEffect, useRef, useSyncExternalStore } from "react"
import { runPicture, type Aim, type RunningPicture } from "./run-picture"
import { useOnScreen } from "./use-on-screen"
import { openCanvas } from "./webgl-canvas"
import "./moving-picture.css"

const CALM = "(prefers-reduced-motion: reduce)"
const followCalm = (changed: () => void) => {
  const asked = window.matchMedia(CALM)
  asked.addEventListener("change", changed)
  return () => asked.removeEventListener("change", changed)
}
const isCalmNow = () => window.matchMedia(CALM).matches

const nextFrame = (draw: (nowMs: number) => void) => {
  const id = requestAnimationFrame(draw)
  return () => cancelAnimationFrame(id)
}

export function MovingPicture({
  fragment,
  aim: [first, second],
}: {
  fragment: string
  aim: Aim
}) {
  const place = useRef<HTMLSpanElement>(null)
  const running = useRef<RunningPicture>(null)
  const start = useRef<Aim>([first, second])
  const isOnScreen = useOnScreen(place)
  const isCalm = useSyncExternalStore(followCalm, isCalmNow)
  useEffect(() => {
    const host = place.current
    if (!host) return
    let size = { width: host.clientWidth, height: host.clientHeight }
    const picture = runPicture(
      {
        open: (lost) => openCanvas(host, fragment, () => size, lost),
        nextFrame,
      },
      start.current,
    )
    running.current = picture
    const watch = new ResizeObserver(() => {
      size = { width: host.clientWidth, height: host.clientHeight }
      picture.resized()
    })
    watch.observe(host)
    return () => {
      watch.disconnect()
      picture.tell("left")
      running.current = null
    }
  }, [fragment])
  useEffect(() => {
    start.current = [first, second]
    running.current?.aim([first, second])
  }, [first, second])
  useEffect(() => running.current?.tell(isCalm ? "calm" : "lively"), [isCalm, fragment])
  useEffect(
    () => running.current?.tell(isOnScreen ? "seen" : "left"),
    [isOnScreen, fragment],
  )
  return <span ref={place} aria-hidden="true" className="moving-picture" />
}

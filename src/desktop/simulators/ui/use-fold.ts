import { useCallback, useEffect, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import { reducedMotion } from "../../adapters/motion-preference"
import { foldingAt, foldMs, isAsTold } from "../model/fold"

const settledMs = 2_000

export interface Folding {
  readonly degrees: number
  readonly isSettled: boolean
  readonly isPosed: boolean
  readonly hold: () => void
  readonly drag: (degrees: number) => void
  readonly go: (degrees: number) => void
}

export function useFold(
  told: number | undefined,
  usual: number,
  onFold: (degrees: number) => void,
): Folding {
  const [asked, setAsked] = useState<number>()
  const [isMoving, setMoving] = useState(false)
  const [isHeld, setHeld] = useState(false)
  const [pose, setPose] = useState<number>()
  const frame = useRef<number>(undefined)
  const seen = useRef<number>(undefined)
  const degrees = asked ?? told ?? usual
  const latest = useRef({ degrees, onFold })
  latest.current = { degrees, onFold }
  const rest = useCallback(() => {
    if (frame.current !== undefined) cancelAnimationFrame(frame.current)
    frame.current = undefined
    setMoving(false)
  }, [])
  useEffect(() => rest, [rest])
  const put = useCallback((next: number) => {
    setAsked(next)
    latest.current.onFold(Math.round(next))
  }, [])
  const drag = useCallback(
    (next: number) => {
      rest()
      setPose(undefined)
      put(next)
    },
    [put, rest],
  )
  const go = useCallback(
    (to: number) => {
      rest()
      setPose(to)
      if (reducedMotion()) return put(to)
      const from = latest.current.degrees
      let began: number | undefined
      const step = (now: number) => {
        began ??= now
        put(foldingAt(from, to, now - began))
        if (now - began >= foldMs) return rest()
        frame.current = requestAnimationFrame(step)
      }
      setMoving(true)
      frame.current = requestAnimationFrame(step)
    },
    [put, rest],
  )
  useEffect(() => {
    if (!isHeld) return
    const letGo = () => setHeld(false)
    const ends = ["pointerup", "pointercancel", "blur"] as const
    for (const end of ends) window.addEventListener(end, letGo)
    return () => {
      for (const end of ends) window.removeEventListener(end, letGo)
    }
  }, [isHeld])
  const hold = useCallback(() => setHeld(true), [])
  const isWaiting = asked !== undefined && !isMoving
  useEffect(() => {
    if (isWaiting && isAsTold(asked, told)) setAsked(undefined)
  }, [isWaiting, asked, told])
  useVisibilityPoll({
    enabled: isWaiting,
    intervalMs: settledMs,
    refreshOnVisible: false,
    onPoll: () => {
      if (seen.current === asked) setAsked(undefined)
      seen.current = asked
    },
  })
  return {
    degrees,
    isSettled: asked === undefined && !isHeld,
    isPosed: pose !== undefined && isAsTold(pose, told),
    hold,
    drag,
    go,
  }
}

import { useCallback, useEffect, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import { reducedMotion } from "../../adapters/motion-preference"
import { foldingAt, foldMs, isAsTold } from "../model/fold"

const lookMs = 500
const arrivedLooks = 2
const silentLooks = 8

export interface Folding {
  readonly degrees: number
  readonly isSettled: boolean
  readonly moves: number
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
  const [moves, setMoves] = useState(0)
  const frame = useRef<number>(undefined)
  const looks = useRef({ asked: usual, silent: 0, arrived: 0 })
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
      put(next)
    },
    [put, rest],
  )
  const go = useCallback(
    (to: number) => {
      rest()
      setMoves((before) => before + 1)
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
  const hold = useCallback(() => {
    setHeld(true)
    setMoves((before) => before + 1)
  }, [])
  const isWaiting = asked !== undefined && !isMoving
  useVisibilityPoll({
    enabled: isWaiting,
    intervalMs: lookMs,
    refreshOnVisible: false,
    onPoll: () => {
      if (asked === undefined) return
      const before = looks.current
      const isSame = before.asked === asked
      const arrived = isAsTold(asked, told) ? (isSame ? before.arrived : 0) + 1 : 0
      const silent = (isSame ? before.silent : 0) + 1
      looks.current = { asked, silent, arrived }
      if (arrived >= arrivedLooks || silent >= silentLooks) setAsked(undefined)
    },
  })
  useEffect(() => {
    if (!isWaiting) looks.current = { asked: usual, silent: 0, arrived: 0 }
  }, [isWaiting, usual])
  return {
    degrees,
    isSettled: asked === undefined && !isHeld,
    moves,
    hold,
    drag,
    go,
  }
}

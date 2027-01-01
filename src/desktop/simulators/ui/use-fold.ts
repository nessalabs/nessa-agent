import { useCallback, useEffect, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import { reducedMotion } from "../../adapters/motion-preference"
import { isAsTold } from "../model/fold"
import { folds, glidingAt, isJump, slides, type Glide } from "../model/glide"

const lookMs = 500
const arrivedLooks = 2
const silentLooks = 8

export interface Folding {
  readonly degrees: number
  readonly aim: number
  readonly goal: number
  readonly isMoving: boolean
  readonly isSettled: boolean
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
  const [aim, setAim] = useState<number>()
  const [goal, setGoal] = useState<number>()
  const frame = useRef<number>(undefined)
  const frameAt = useRef<number>(undefined)
  const looks = useRef({ asked: usual, silent: 0, arrived: 0 })
  const degrees = asked ?? told ?? usual
  const latest = useRef({ degrees, onFold })
  latest.current = { degrees, onFold }
  const rest = useCallback(() => {
    if (frame.current !== undefined) cancelAnimationFrame(frame.current)
    frame.current = undefined
    frameAt.current = undefined
    setMoving(false)
    setAim(undefined)
    setGoal(undefined)
  }, [])
  useEffect(() => rest, [rest])
  const put = useCallback((next: number) => {
    setAsked(next)
    latest.current.onFold(Math.round(next))
  }, [])
  const glideTo = useCallback(
    (to: number, glide: Glide) => {
      const from = latest.current.degrees
      let began = frameAt.current
      if (frame.current !== undefined) cancelAnimationFrame(frame.current)
      const step = (now: number) => {
        began ??= now
        frameAt.current = now
        put(glidingAt(glide, from, to, now - began))
        if (now - began >= glide.ms) return rest()
        frame.current = requestAnimationFrame(step)
      }
      setMoving(true)
      setGoal(to)
      frame.current = requestAnimationFrame(step)
    },
    [put, rest],
  )
  const drag = useCallback(
    (next: number) => {
      const isNear = !isJump(slides, latest.current.degrees, next)
      if (reducedMotion() || (isNear && frame.current === undefined)) {
        rest()
        return put(next)
      }
      setAim(next)
      glideTo(next, slides)
    },
    [glideTo, put, rest],
  )
  const go = useCallback(
    (to: number) => {
      rest()
      if (reducedMotion()) return put(to)
      glideTo(to, folds)
    },
    [glideTo, put, rest],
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
    aim: aim ?? degrees,
    goal: goal ?? degrees,
    isMoving,
    isSettled: asked === undefined && !isHeld,
    hold,
    drag,
    go,
  }
}

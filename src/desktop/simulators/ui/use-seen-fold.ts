import { useLayoutEffect, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import { reducedMotion } from "../../adapters/motion-preference"
import { foldingAt, foldMs, seenAt, type Side } from "../model/fold"
import type { Folding } from "./use-fold"

const lookMs = 500
const restLooks = 3

export interface SeenFold {
  readonly degrees: number
  readonly isAtRest: boolean
}

export function useSeenFold(
  { degrees, isSettled, isPosed }: Pick<Folding, "degrees" | "isSettled" | "isPosed">,
  lit: Side | undefined,
): SeenFold {
  const [restingAt, setRestingAt] = useState<number>()
  const looks = useRef({ degrees, same: 0 })
  const isAtRest = isSettled && restingAt === degrees
  const [glide, setGlide] = useState<{ from: number; ms: number }>()
  const nearest = lit === undefined || isPosed ? degrees : seenAt(degrees, lit)
  const isTurned = isAtRest && nearest !== degrees
  const to = isTurned ? nearest : degrees
  const seen = glide ? foldingAt(glide.from, to, glide.ms) : to
  const last = useRef(seen)
  const wasTurned = useRef(isTurned)
  useVisibilityPoll({
    enabled: isSettled && !isAtRest,
    intervalMs: lookMs,
    refreshOnVisible: false,
    onPoll: () => {
      const before = looks.current
      const same = before.degrees === degrees ? before.same + 1 : 1
      looks.current = { degrees, same }
      if (same >= restLooks) setRestingAt(degrees)
    },
  })
  useLayoutEffect(() => {
    if (isAtRest) return
    setRestingAt(undefined)
    looks.current = { degrees: looks.current.degrees, same: 0 }
  }, [isAtRest, isSettled])
  useLayoutEffect(() => {
    if (wasTurned.current === isTurned) return
    wasTurned.current = isTurned
    if (reducedMotion()) return
    const from = last.current
    setGlide({ from, ms: 0 })
    let began: number | undefined
    let frame = requestAnimationFrame(function step(now) {
      began ??= now
      const ms = now - began
      setGlide(ms < foldMs ? { from, ms } : undefined)
      if (ms < foldMs) frame = requestAnimationFrame(step)
    })
    return () => cancelAnimationFrame(frame)
  }, [isTurned])
  useLayoutEffect(() => {
    last.current = seen
  })
  return { degrees: seen, isAtRest }
}

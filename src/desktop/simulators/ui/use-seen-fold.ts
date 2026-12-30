import { useLayoutEffect, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import { reducedMotion } from "../../adapters/motion-preference"
import { foldingAt, foldMs, seenAt, type Side } from "../model/fold"
import type { Folding } from "./use-fold"

const lateScreenMs = 1_500

export function useSeenFold(
  { degrees, isSettled }: Pick<Folding, "degrees" | "isSettled">,
  lit: Side | undefined,
): number {
  const [isLate, setLate] = useState(false)
  const [glide, setGlide] = useState<{ from: number; ms: number }>()
  const nearest = lit === undefined ? degrees : seenAt(degrees, lit)
  const isHidden = isSettled && nearest !== degrees
  const isTurned = isHidden && isLate
  const to = isTurned ? nearest : degrees
  const seen = glide ? foldingAt(glide.from, to, glide.ms) : to
  const last = useRef(seen)
  const wasTurned = useRef(isTurned)
  useVisibilityPoll({
    enabled: isHidden && !isLate,
    intervalMs: lateScreenMs,
    refreshOnVisible: false,
    onPoll: () => setLate(true),
  })
  useLayoutEffect(() => {
    if (!isHidden) setLate(false)
  }, [isHidden])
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
  return seen
}

import { useLayoutEffect, useRef, useState } from "react"
import { reducedMotion } from "../../adapters/motion-preference"
import { glidingAt, isJump, type Glide } from "../model/glide"

export function useGlide(to: number, glide: Glide, isFollowed = false): number {
  const [passed, setPassed] = useState<{ from: number; ms: number }>()
  const last = useRef(to)
  const isGliding = useRef(false)
  const isSmall = isFollowed || (!isGliding.current && !isJump(glide, last.current, to))
  const isStill = last.current === to || isSmall || reducedMotion()
  const seen = passed
    ? glidingAt(glide, passed.from, to, passed.ms)
    : isStill
      ? to
      : last.current
  useLayoutEffect(() => {
    if (isFollowed || reducedMotion()) {
      isGliding.current = false
      return setPassed(undefined)
    }
    const from = last.current
    if (!isGliding.current && !isJump(glide, from, to)) return
    isGliding.current = true
    setPassed({ from, ms: 0 })
    let began: number | undefined
    let frame = requestAnimationFrame(function step(now) {
      began ??= now
      const ms = now - began
      isGliding.current = ms < glide.ms && !reducedMotion()
      if (!isGliding.current) last.current = to
      setPassed(isGliding.current ? { from, ms } : undefined)
      if (isGliding.current) frame = requestAnimationFrame(step)
    })
    return () => cancelAnimationFrame(frame)
  }, [to, glide, isFollowed])
  useLayoutEffect(() => {
    last.current = seen
  })
  return seen
}

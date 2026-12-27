import { useEffect, useRef } from "react"
import { reducedMotion } from "../../adapters/motion-preference"
import type { VoicePhase } from "../model/phase"
import { easeRim, rimLook, stillRim, type RimLook } from "../model/rim"

export function VoiceGlow({
  phase,
  microphoneOn,
  levels,
}: {
  phase: VoicePhase
  microphoneOn: boolean
  levels: () => { readonly input: number; readonly output: number }
}) {
  const ref = useRef<HTMLDivElement>(null)
  const now = useRef({ phase, microphoneOn, levels })
  now.current = { phase, microphoneOn, levels }

  useEffect(() => {
    const glow = ref.current
    if (!glow) return
    let frame = 0
    let last = performance.now()
    let shown: RimLook = rimLook("idle", { input: 0, output: 0 }, true)
    const tick = (time: number) => {
      const seconds = Math.min(0.1, (time - last) / 1000)
      last = time
      const { phase, microphoneOn, levels } = now.current
      shown = reducedMotion()
        ? stillRim(phase, microphoneOn)
        : easeRim(shown, rimLook(phase, levels(), microphoneOn), seconds)
      const breath = shown.sweep * (0.5 + 0.5 * Math.sin(time / 600))
      const strength = Math.min(1, shown.glow * 1.4 + shown.level * 0.5 + breath * 0.25)
      glow.style.setProperty("--voice-glow", strength.toFixed(3))
      glow.style.setProperty("--voice-reach", (1 + shown.level * 0.3).toFixed(3))
      glow.style.setProperty("--voice-grey", shown.grey.toFixed(3))
      frame = requestAnimationFrame(tick)
    }
    frame = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(frame)
  }, [])

  return <div ref={ref} className="voice-glow" aria-hidden="true" />
}

import type { VoicePhase } from "./phase"

export interface RimLook {
  readonly glow: number
  readonly level: number
  readonly sweep: number
  readonly spin: number
  readonly hue: number
  readonly grey: number
}

const dark: RimLook = { glow: 0, level: 0, sweep: 0, spin: 0, hue: 0, grey: 1 }

export function rimLook(
  phase: VoicePhase,
  levels: { readonly input: number; readonly output: number },
  microphoneOn: boolean,
): RimLook {
  switch (phase) {
    case "connecting":
      return { glow: 0.08, level: 0.1, sweep: 1, spin: 2.2, hue: 0, grey: 0 }
    case "listening": {
      if (!microphoneOn) return { ...dark, glow: 0.08, level: 0.05 }
      const heard = clamp(levels.input)
      return {
        glow: 0.2 + 0.3 * heard,
        level: Math.max(0.1, heard),
        sweep: 0,
        spin: 0,
        hue: 0,
        grey: 0,
      }
    }
    case "speaking":
      return {
        glow: 0.5,
        level: clamp(levels.output),
        sweep: 0,
        spin: 0,
        hue: 1,
        grey: 0,
      }
    case "working":
      return { glow: 0.16, level: 0.12, sweep: 0.45, spin: 0.9, hue: 0.5, grey: 0 }
    case "paused":
      return { ...dark, glow: 0.06, level: 0.04 }
    case "idle":
    case "failed":
    case "dropped":
      return dark
  }
}

export function easeRim(shown: RimLook, wanted: RimLook, seconds: number): RimLook {
  const slow = Math.min(1, seconds * 6)
  const quick = Math.min(1, seconds * 5)
  const toward = (from: number, to: number, share: number) => from + (to - from) * share
  return {
    glow: toward(shown.glow, wanted.glow, slow),
    level: toward(shown.level, wanted.level, quick),
    sweep: toward(shown.sweep, wanted.sweep, slow),
    spin: wanted.spin,
    hue: toward(shown.hue, wanted.hue, slow),
    grey: toward(shown.grey, wanted.grey, slow),
  }
}

const STILL_LEVEL = 0.2

export function stillRim(phase: VoicePhase, microphoneOn: boolean): RimLook {
  const look = rimLook(phase, { input: STILL_LEVEL, output: STILL_LEVEL }, microphoneOn)
  return {
    ...look,
    glow: Math.max(look.glow, look.sweep > 0 ? 0.2 : 0),
    level: look.glow > 0 ? STILL_LEVEL : 0,
    sweep: 0,
    spin: 0,
  }
}

function clamp(value: number): number {
  return Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0
}

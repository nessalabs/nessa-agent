import curiousSilence from "./curious-silence.mp3"
import celebrationSound from "./sounds/celebration.m4a"
import selectSound from "./sounds/select.m4a"
import toggleOffSound from "./sounds/toggle-off.m4a"
import toggleOnSound from "./sounds/toggle-on.m4a"

export type Cue = "intro" | "choose" | "advance" | "summon" | "dismiss" | "celebrate"

const CUES: Readonly<Record<Cue, { src: string; volume: number }>> = Object.freeze({
  intro: { src: curiousSilence, volume: 0.35 },
  choose: { src: toggleOnSound, volume: 0.32 },
  advance: { src: selectSound, volume: 0.3 },
  summon: { src: toggleOnSound, volume: 0.34 },
  dismiss: { src: toggleOffSound, volume: 0.34 },
  celebrate: { src: celebrationSound, volume: 0.4 },
})

const muted = quietByDefault()

function quietByDefault(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function")
    return true
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches
}

function silenced() {
  return typeof window === "undefined" || muted
}

export interface SoundPlayer {
  playCue(cue: Cue): void
  stopCue(cue: Cue): void
}

export function createSoundPlayer(): SoundPlayer {
  const players = new Map<Cue, HTMLAudioElement>()

  function player(cue: Cue): HTMLAudioElement {
    const existing = players.get(cue)
    if (existing) return existing
    const { src, volume } = CUES[cue]
    const audio = new Audio(src)
    audio.volume = volume
    players.set(cue, audio)
    return audio
  }

  return {
    playCue(cue: Cue): void {
      if (silenced()) return
      const audio = player(cue)
      audio.currentTime = 0
      void audio.play().catch(() => {})
    },
    stopCue(cue: Cue): void {
      players.get(cue)?.pause()
    },
  }
}

export const { playCue, stopCue } = createSoundPlayer()

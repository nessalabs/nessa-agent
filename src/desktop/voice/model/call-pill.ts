import type { VoicePhase } from "./phase"

export type OpenPhase = "connecting" | "listening" | "working" | "speaking" | "paused"

export interface CallPicture {
  readonly phase: OpenPhase | "dictating"
  readonly title: string
  readonly microphoneOn: boolean
  readonly speakerOn: boolean
}

export type CallPress =
  | "end"
  | "mute"
  | "unmute"
  | "speaker-off"
  | "speaker-on"
  | "pause"
  | "resume"
  | "done"
  | "cancel"
  | "open"

export type CallPressed =
  | { readonly kind: "end" }
  | { readonly kind: "microphone"; readonly on: boolean }
  | { readonly kind: "speaker"; readonly on: boolean }
  | { readonly kind: "pause" }
  | { readonly kind: "resume" }
  | { readonly kind: "show" }

function openPhase(phase: VoicePhase): OpenPhase | null {
  switch (phase) {
    case "connecting":
    case "listening":
    case "working":
    case "speaking":
    case "paused":
      return phase
    case "idle":
    case "failed":
    case "dropped":
      return null
  }
}

export function callPicture(
  call: {
    readonly phase: VoicePhase
    readonly microphoneOn: boolean
    readonly speakerOn: boolean
  },
  title: string,
): CallPicture | null {
  const phase = openPhase(call.phase)
  if (phase === null) return null
  return {
    phase,
    title: title.trim() || "Voice call",
    microphoneOn: call.microphoneOn,
    speakerOn: call.speakerOn,
  }
}

export function samePicture(a: CallPicture | null, b: CallPicture | null): boolean {
  if (a === null || b === null) return a === b
  return (
    a.phase === b.phase &&
    a.title === b.title &&
    a.microphoneOn === b.microphoneOn &&
    a.speakerOn === b.speakerOn
  )
}

export function callPressed(press: CallPress): CallPressed | null {
  switch (press) {
    case "end":
      return { kind: "end" }
    case "mute":
      return { kind: "microphone", on: false }
    case "unmute":
      return { kind: "microphone", on: true }
    case "speaker-off":
      return { kind: "speaker", on: false }
    case "speaker-on":
      return { kind: "speaker", on: true }
    case "pause":
      return { kind: "pause" }
    case "resume":
      return { kind: "resume" }
    case "open":
      return { kind: "show" }
    case "done":
    case "cancel":
      return null
  }
}

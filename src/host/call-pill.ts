export const CALL_PILL_PHASES = [
  "connecting",
  "listening",
  "working",
  "speaking",
  "paused",
  "dictating",
] as const

export type CallPillPhase = (typeof CALL_PILL_PHASES)[number]

export interface CallPicture {
  readonly phase: CallPillPhase
  readonly title: string
  readonly microphoneOn: boolean
  readonly speakerOn: boolean
}

export const CALL_PRESSES = [
  "end",
  "mute",
  "unmute",
  "speaker-off",
  "speaker-on",
  "pause",
  "resume",
  "done",
  "cancel",
  "open",
] as const

export type CallPress = (typeof CALL_PRESSES)[number]

export function parseCallPicture(value: unknown): CallPicture | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null
  const { phase, title, microphoneOn, speakerOn } = value as Record<string, unknown>
  if (
    typeof phase !== "string" ||
    !(CALL_PILL_PHASES as readonly string[]).includes(phase) ||
    typeof title !== "string" ||
    typeof microphoneOn !== "boolean" ||
    typeof speakerOn !== "boolean"
  )
    return null
  return { phase: phase as CallPillPhase, title, microphoneOn, speakerOn }
}

export function parseCallPress(value: unknown): CallPress | null {
  return typeof value === "string" && (CALL_PRESSES as readonly string[]).includes(value)
    ? (value as CallPress)
    : null
}

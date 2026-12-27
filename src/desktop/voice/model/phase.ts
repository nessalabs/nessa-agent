export type VoicePhase =
  | "idle"
  | "connecting"
  | "listening"
  | "working"
  | "speaking"
  | "paused"
  | "failed"
  | "dropped"

export const transcriptLinesKept = 200

export function voiceCallOpen(phase: VoicePhase): boolean {
  return (
    phase === "connecting" ||
    phase === "listening" ||
    phase === "working" ||
    phase === "speaking" ||
    phase === "paused"
  )
}

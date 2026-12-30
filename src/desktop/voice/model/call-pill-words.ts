import type { CallPicture } from "./call-pill"

export function pillWords(picture: CallPicture): string {
  if (!picture.microphoneOn && picture.phase === "listening") return "Muted"
  switch (picture.phase) {
    case "connecting":
      return "Connecting"
    case "listening":
    case "dictating":
      return "Listening"
    case "working":
      return "Working"
    case "speaking":
      return "Speaking"
    case "paused":
      return "Paused"
  }
}

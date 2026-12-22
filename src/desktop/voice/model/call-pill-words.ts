import type { CallPicture } from "./call-pill"

/** The pill's one line of words for a picture. */
export function pillWords(picture: CallPicture): string {
  if (!picture.microphoneOn && picture.phase === "listening") return "Muted"
  switch (picture.phase) {
    case "connecting":
      return "Connecting"
    case "listening":
      return "Listening"
    case "working":
      return "Working"
    case "speaking":
      return "Speaking"
    case "paused":
      return "Paused"
  }
}

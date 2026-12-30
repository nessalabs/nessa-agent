export type NotFetched = "unreachable" | "damaged" | "not-written"

export type SpeechModelState =
  | { readonly kind: "missing"; readonly problem: NotFetched | null }
  | { readonly kind: "getting"; readonly received: number; readonly total: number }
  | { readonly kind: "ready" }

export interface ToldModel {
  readonly order: number
  readonly state: SpeechModelState
}

export interface HeardWords {
  readonly settled: string
  readonly open: string
}

export const nothingHeard: HeardWords = { settled: "", open: "" }

export function allWords({ settled, open }: HeardWords): string {
  return [settled, open]
    .map((words) => words.trim())
    .filter(Boolean)
    .join(" ")
}

export type DictationPhase = "idle" | "getting" | "asking" | "listening" | "finishing"

export type DictationProblem =
  | "microphone-busy"
  | "microphone-refused"
  | "microphone-unanswered"
  | "microphone-unreadable"
  | "microphone-stopped"
  | "chat-gone"
  | "model-unreachable"
  | "model-damaged"
  | "model-not-written"
  | "not-heard"

export function modelProblem(problem: NotFetched | null): DictationProblem {
  switch (problem) {
    case "damaged":
      return "model-damaged"
    case "not-written":
      return "model-not-written"
    case "unreachable":
    case null:
      return "model-unreachable"
  }
}

export interface DictationNotice {
  readonly title: string
  readonly body?: string
}

export function dictationNotice(
  problem: DictationProblem,
  kept: boolean,
): DictationNotice {
  const isKept = kept ? "The words so far are in your message." : undefined
  switch (problem) {
    case "microphone-busy":
      return {
        title: "The microphone is in use",
        body: "End the voice call first. If there is none, quit Nessa and open it again.",
      }
    case "microphone-refused":
      return {
        title: "Nessa can’t use the microphone",
        body: "Allow it for Nessa in your system settings, then speak again.",
      }
    case "microphone-stopped":
      return { title: "The microphone stopped", body: isKept }
    case "microphone-unanswered":
      return {
        title: "The microphone didn’t answer",
        body: "If your system asks to let Nessa use it, answer that. Then press the microphone again.",
      }
    case "microphone-unreadable":
      return {
        title: "Nessa can’t hear the microphone",
        body: "Press the microphone again.",
      }
    case "chat-gone":
      return {
        title: "Nessa stopped listening",
        body: "The chat you were speaking to is gone.",
      }
    case "model-unreachable":
      return {
        title: "Couldn’t get speech ready",
        body: "Check your connection, then press the microphone again.",
      }
    case "model-damaged":
      return {
        title: "Couldn’t get speech ready",
        body: "The download was damaged. Press the microphone again.",
      }
    case "model-not-written":
      return {
        title: "Couldn’t get speech ready",
        body: "There may not be enough space on this disk.",
      }
    case "not-heard":
      return { title: "Nessa stopped listening", body: isKept }
  }
}

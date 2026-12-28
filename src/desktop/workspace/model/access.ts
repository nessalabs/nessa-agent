import type { WorkspaceFailureReason } from "./failure"
import { atWork, type Transcript } from "./transcript"

export type AccessMode = "ask" | "auto" | "full"

export interface SessionAccess {
  readonly mode: AccessMode
  readonly modes: readonly AccessMode[]
  readonly changing?: AccessMode
}

export type AccessChoice =
  | {
      readonly mode: AccessMode
      readonly state: "chosen"
      readonly captured?: boolean
    }
  | {
      readonly mode: AccessMode
      readonly state: "changing"
      readonly next?: AccessMode
    }
  | {
      readonly mode: AccessMode
      readonly state: "taken"
    }
  | {
      readonly mode: AccessMode
      readonly state: "pending"
      readonly after?: number
    }
  | {
      readonly mode: AccessMode
      readonly state: "refused"
      readonly reason: WorkspaceFailureReason
      readonly code?: string
    }

export const defaultAccess: AccessMode = "ask"

export function shownAccess(
  source: SessionAccess | undefined,
  choice: AccessChoice | undefined,
  starting: AccessMode = defaultAccess,
): AccessMode {
  if (choice?.state === "changing") return choice.next ?? choice.mode
  if (choice && choice.state !== "refused") return choice.mode
  return source?.mode ?? starting
}

export function settledBy(
  choice: AccessChoice | undefined,
  transcript: Transcript,
): AccessChoice | undefined {
  const source = transcript.access
  if (!choice) return choice
  if (choice.state === "refused") return atWork(transcript) ? choice : undefined
  if (!source) return choice
  if (choice.state === "chosen")
    return choice.captured || source.mode === choice.mode
      ? undefined
      : { mode: choice.mode, state: "pending" }
  if (choice.state === "taken" && source.mode === choice.mode) return undefined
  return choice
}

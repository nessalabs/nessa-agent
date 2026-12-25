import type { NessaPage } from "@nessa/client"

export type WritingStands = "asking" | "writing" | "waiting" | "done" | "stopped"

export interface Writing {
  readonly standing: WritingStands
  readonly sessionId?: string
  readonly said?: string
}

type SeenChat = Awaited<ReturnType<NessaPage["client"]["sessions"]["get"]>>

export const isWriting = (writing: Writing | undefined) =>
  writing?.standing === "asking" ||
  writing?.standing === "writing" ||
  writing?.standing === "waiting"

export function seenIn({
  messages,
  permissions,
  questions,
}: SeenChat): Omit<Writing, "sessionId"> {
  const turn = messages.at(-1)
  if (permissions.length > 0 || questions.length > 0) return { standing: "waiting" }
  if (!turn || turn.retryOwed || turn.status === "queued" || turn.status === "running")
    return { standing: "writing" }
  if (turn.status !== "completed") return { standing: "stopped" }
  const texts = turn.parts.flatMap((part) => (part.kind === "text" ? [part.text] : []))
  return { standing: "done", said: texts.at(-1)?.trim() }
}

import type { NessaPage } from "@nessa/client"

export type WritingStands = "asking" | "writing" | "waiting" | "done" | "stopped"

export interface Writing {
  readonly standing: WritingStands
  readonly sessionId?: string
  readonly said?: string
}

type SeenChat = Awaited<ReturnType<NessaPage["client"]["sessions"]["get"]>>

const MOST_BYTES = 8_192

export const isWriting = (writing: Writing | undefined) =>
  writing?.standing === "asking" ||
  writing?.standing === "writing" ||
  writing?.standing === "waiting"

export const messageOf = (words: string, workflowId: string, name: string) =>
  `${words}\n\nThis is about my Nessa workflow ${JSON.stringify(name)} (workflowId ${workflowId}). Read it, change it and save it with the nessa-workflows tools.`

export const isTooLong = (message: string) =>
  new TextEncoder().encode(message).length > MOST_BYTES

export function chatOf(projectId: string, workflowId: string, deleted: number): string {
  const text = JSON.stringify([projectId, workflowId, deleted])
  const quarters = [0x9e3779b9, 0x85ebca6b, 0xc2b2ae35, 0x27d4eb2f].map((seed) => {
    let mixed = seed
    for (let at = 0; at < text.length; at += 1) {
      mixed = Math.imul(mixed ^ text.charCodeAt(at), 0x5bd1e995)
      mixed ^= mixed >>> 15
    }
    mixed = Math.imul(mixed ^ (mixed >>> 13), 0xcc9e2d51)
    return ((mixed ^ (mixed >>> 16)) >>> 0).toString(16).padStart(8, "0")
  })
  const hex = quarters.join("")
  return [
    hex.slice(0, 8),
    hex.slice(8, 12),
    `8${hex.slice(13, 16)}`,
    `8${hex.slice(17, 20)}`,
    hex.slice(20),
  ].join("-")
}

export function standingIn(
  { messages, permissions, questions }: SeenChat,
  turnId?: string,
): WritingStands {
  const isMine = (turn: SeenChat["messages"][number]) =>
    turn.turnId === turnId || turn.resumedFrom === turnId
  const turn = messages.at(-1)
  if (permissions.length > 0 || questions.length > 0) return "waiting"
  if (!turn || (turnId !== undefined && !messages.some(isMine))) return "writing"
  if (turn.retryOwed || turn.status === "queued" || turn.status === "running")
    return "writing"
  return turn.status === "completed" ? "done" : "stopped"
}

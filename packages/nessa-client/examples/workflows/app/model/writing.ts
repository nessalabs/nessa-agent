import type { NessaPage } from "@nessa/client"

export type WritingStands =
  "asking" | "writing" | "waiting" | "done" | "stopped" | "earlier"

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

function triesOf(messages: SeenChat["messages"], turnId: string) {
  const ids = new Set([turnId])
  return messages.filter((turn) => {
    const isOne = ids.has(turn.turnId) || ids.has(turn.resumedFrom ?? "")
    if (isOne) ids.add(turn.turnId)
    return isOne
  })
}

export const hasArrived = ({ messages, pending }: SeenChat, turnId: string) =>
  triesOf(messages, turnId).length > 0 || pending.some((input) => input.turnId === turnId)

export function standingIn(chat: SeenChat, turnId?: string): WritingStands {
  const { messages, permissions, questions } = chat
  if (permissions.length > 0 || questions.length > 0) return "waiting"
  if (turnId !== undefined && !hasArrived(chat, turnId)) return "writing"
  const goesOn = messages.some(
    ({ status, retryOwed }) => retryOwed || status === "queued" || status === "running",
  )
  if (goesOn || messages.length === 0) return "writing"
  const ended = messages.filter(({ status }) => status !== "injected")
  const mine = turnId === undefined ? undefined : triesOf(ended, turnId).at(-1)
  return (mine ?? ended.at(-1))?.status === "completed" ? "done" : "stopped"
}

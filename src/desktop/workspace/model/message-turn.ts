import type { TurnPlace } from "../../model/chat-address"
import { decodeId, encodeId } from "../../model/id-encoding"
import type { Message } from "./transcript"

const replyEnd = "/reply"

export const inputId = (executionId: string) => encodeId(executionId)
export const replyId = (executionId: string) => `${executionId}${replyEnd}`

export function turnOf(message: Message): TurnPlace | undefined {
  if (message.role !== "user" && message.role !== "agent") return undefined
  if (message.turn === undefined || message.delivery) return undefined
  const reply = message.role === "agent"
  const turnId =
    reply && message.id.endsWith(replyEnd)
      ? message.id.slice(0, -replyEnd.length)
      : decodeId(message.id)
  return turnId ? { turnId, reply } : undefined
}

export function turnIdsOf(message: Message): readonly string[] {
  const place = turnOf(message)
  if (!place) return []
  const retriedAs = "retriedAs" in message ? message.retriedAs : undefined
  return [place.turnId, ...(retriedAs ?? [])]
}

export function latestTurnIds(messages: readonly Message[]): readonly string[] {
  for (let at = messages.length - 1; at >= 0; at--) {
    const message = messages[at]
    if (message && turnOf(message)) return turnIdsOf(message)
  }
  return []
}

export function messageAt<M extends Message>(
  messages: readonly M[],
  { turnId, reply }: TurnPlace,
): M | undefined {
  const ofTurn = messages.filter(
    (message) =>
      (message.role === "user" || message.role === "agent") &&
      (message.id === inputId(turnId) ||
        message.id === replyId(turnId) ||
        message.splitAnswer?.turnId === turnId ||
        message.retriedAs?.includes(turnId)),
  )
  const role = reply ? "agent" : "user"
  return ofTurn.find((message) => message.role === role) ?? ofTurn[0]
}

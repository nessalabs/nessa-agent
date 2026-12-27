import type { TurnPlace } from "../../model/chat-address"
import { encodeId } from "../../model/id-encoding"
import type { Message } from "./transcript"

const replyEnd = "/reply"

export const inputId = (executionId: string) => encodeId(executionId)
export const replyId = (executionId: string) => `${executionId}${replyEnd}`

export function messageAt<M extends Message>(
  messages: readonly M[],
  { turnId, reply }: TurnPlace,
): M | undefined {
  const ofTurn = messages.filter(
    (message) =>
      (message.role === "user" || message.role === "agent") &&
      (message.id === inputId(turnId) ||
        message.id === replyId(turnId) ||
        message.retriedAs?.includes(turnId)),
  )
  const role = reply ? "agent" : "user"
  return ofTurn.find((message) => message.role === role) ?? ofTurn[0]
}

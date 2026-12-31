import {
  MessagesErrorCode,
  MessagesNotSentWhy,
  Refusal,
  type MessagesNotSentDetails,
  type WindowClient,
} from "@nessa/client/internal"
import type { NotSentWhy, SendingEnded, Text } from "../../model/sending"

export type SendsTexts = { readonly messages: Pick<WindowClient["messages"], "send"> }

const whys: Record<MessagesNotSentWhy, NotSentWhy> = {
  [MessagesNotSentWhy.NotOnThisComputer]: "elsewhere",
  [MessagesNotSentWhy.WaitsForTheirYes]: "waiting",
  [MessagesNotSentWhy.NotAllowed]: "refused",
  [MessagesNotSentWhy.Failed]: "failed",
}

function whyNotSent(details: unknown): NotSentWhy {
  const { why } = (details ?? {}) as Partial<MessagesNotSentDetails>
  return why !== undefined && Object.hasOwn(whys, why) ? whys[why] : "failed"
}

export async function sendText(
  { messages }: SendsTexts,
  { sessionId, viewId, version, text }: Text,
): Promise<SendingEnded> {
  try {
    const ended = await messages.send(
      { sessionId, viewId, version, text },
      { requestId: crypto.randomUUID() },
    )
    return ended.outcome === "sent"
      ? { kind: "sent", text: ended.text }
      : { kind: "unknown" }
  } catch (cause) {
    if (!(cause instanceof Refusal)) throw cause
    if (cause.code === MessagesErrorCode.MessagesNotSent) {
      return { kind: "notSent", why: whyNotSent(cause.details) }
    }
    if (cause.code === "not_allowed" || cause.code === "not_supported")
      return { kind: "notSent", why: "elsewhere" }
    if (cause.code === "revision_moved") return { kind: "notSent", why: "changed" }
    if (cause.applied === "no") return { kind: "notSent", why: "failed" }
    throw cause
  }
}

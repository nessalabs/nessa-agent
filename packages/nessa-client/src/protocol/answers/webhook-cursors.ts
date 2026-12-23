import type {
  ConversationWebhookCursorParams,
  ConversationWebhookCursorResult,
  ConversationWebhookResetResult,
} from "../../generated/product.js"

export function webhookCursor(
  answer: ConversationWebhookCursorResult,
  sent: Pick<ConversationWebhookCursorParams, "conversationId" | "includeSourceHead">,
): void {
  const { scope, observedSourceHead: head } = answer
  if (
    (head !== undefined) !== (sent.includeSourceHead === true) ||
    scope.stream !== sent.conversationId ||
    answer.resetRequired !== (answer.requestId !== null)
  )
    throw new TypeError("Invalid registered webhook checkpoint")
  if (
    head &&
    (head.scope.stream !== sent.conversationId ||
      head.scope.receiver !== scope.receiver ||
      head.scope.accessEpoch !== scope.accessEpoch)
  )
    throw new TypeError("Invalid registered webhook source selector")
}

export function webhookReset(
  answer: ConversationWebhookResetResult,
  sent: { readonly conversationId: string; readonly requestId: string },
): void {
  if (
    answer.requestId !== sent.requestId ||
    answer.receiptId === sent.requestId ||
    answer.scope.stream !== sent.conversationId ||
    answer.position !== "0"
  )
    throw new TypeError("Invalid observed-incarnation reset receipt")
}

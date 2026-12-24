import type {
  SessionsGetWebhookCursorParams,
  SessionsGetWebhookCursorResult,
  SessionsResetWebhookCursorResult,
} from "../../generated/product.js"

export function webhookCursor(
  answer: SessionsGetWebhookCursorResult,
  sent: Pick<SessionsGetWebhookCursorParams, "sessionId" | "includeSourceHead">,
): void {
  const { scope, observedSourceHead: head } = answer
  if (
    (head !== undefined) !== (sent.includeSourceHead === true) ||
    scope.stream !== sent.sessionId ||
    answer.resetRequired !== (answer.requestId !== null)
  )
    throw new TypeError("Invalid registered webhook checkpoint")
  if (
    head &&
    (head.scope.stream !== sent.sessionId ||
      head.scope.receiver !== scope.receiver ||
      head.scope.accessEpoch !== scope.accessEpoch)
  )
    throw new TypeError("Invalid registered webhook source selector")
}

export function webhookReset(
  answer: SessionsResetWebhookCursorResult,
  sent: { readonly conversationId: string; readonly requestId: string },
): void {
  if (answer.receiptId === sent.requestId || answer.scope.stream !== sent.conversationId)
    throw new TypeError("Invalid observed-incarnation reset receipt")
}

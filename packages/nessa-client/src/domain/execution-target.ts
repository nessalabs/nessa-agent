import type { SessionView } from "../generated/product.js"

declare const executionTarget: unique symbol

/** A captured conversation and execution, not current authorization. */
export type ExecutionTarget = {
  readonly sessionId: string
  readonly turnId: string
  readonly [executionTarget]: true
}
const issued = new WeakSet<ExecutionTarget>()

/** @internal Only preparation and enclosing views issue execution targets. */
export function issueExecutionTarget(conversationId: string, executionId: string) {
  if (typeof conversationId !== "string" || typeof executionId !== "string")
    throw new TypeError("Execution targets contain primitive string identities")
  const target = Object.freeze({
    sessionId: conversationId,
    turnId: executionId,
  }) as ExecutionTarget
  issued.add(target)
  return target
}

/** Capture execution identities in message/queue order from a whole view. */
export function executionTargets(view: {
  readonly sessionId: SessionView["sessionId"]
  readonly messages: readonly { readonly turnId: string }[]
  readonly pending: readonly { readonly turnId: string }[]
}): readonly ExecutionTarget[] {
  const conversationId = view.sessionId
  return Object.freeze(
    [...new Set([...view.messages, ...view.pending].map((turn) => turn.turnId))].map(
      (executionId) => issueExecutionTarget(conversationId, executionId),
    ),
  )
}

/** Check an issued target before routing a captured local action. */
export function executionTargetConversation(target: ExecutionTarget): string {
  return executionFields(target).sessionId
}

/** @internal Reject copied targets even when TypeScript was bypassed. */
function executionFields(target: ExecutionTarget) {
  if (!issued.has(target))
    throw new TypeError("Use an execution target from a view or prepared submission")
  return { sessionId: target.sessionId, turnId: target.turnId }
}

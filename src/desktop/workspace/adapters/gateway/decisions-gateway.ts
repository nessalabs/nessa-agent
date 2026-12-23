/**
 * The `DecisionSource` over the window's gateway client:
 * `client.conversation.decisions`, which the client has already checked
 * against the schema (`conversationDecisions`), read into the model's words.
 * A session's id is its conversation's (`gateway-source.ts`). A
 * conversation the gateway does not hold, one not started yet or one
 * deleted, has asked nothing: its decisions are none, not a failed read.
 */
import {
  NessaRpcError,
  type ConversationApi,
  type OwnerDecision,
} from "@nessa/client/internal"
import type { DecisionSource } from "../../application/ports"
import type { Decision, DecisionOutcome } from "../../model/decisions"
import { parseQualifiedId } from "../../model/gateway-id"
import { askFrom } from "./gateway-views"

/** What reading decisions asks of the window's gateway client. */
export interface DecisionsClient {
  readonly conversation: Pick<ConversationApi, "decisions" | "pauseAutoPick">
}

export function asDecisionsClient(client: object): DecisionsClient {
  const { conversation } = client as Partial<DecisionsClient>
  if (!conversation?.decisions || !conversation.pauseAutoPick)
    throw new Error("This gateway cannot read a chat's decisions.")
  return { conversation }
}

export function decisionsGateway({
  connected,
}: {
  connected: (gatewayId: string) => Promise<DecisionsClient>
}): DecisionSource {
  const reach = async (sessionId: string) => {
    const { gatewayId, rawId } = parseQualifiedId(sessionId)
    return { conversation: (await connected(gatewayId)).conversation, rawId }
  }
  return {
    async decisions(sessionId) {
      const { conversation, rawId } = await reach(sessionId)
      try {
        const { decisions } = await conversation.decisions(rawId)
        return decisions.map(decisionFrom)
      } catch (error) {
        if (error instanceof NessaRpcError && error.code === "conversation_not_found")
          return []
        throw error
      }
    },
    async pauseAutoPick(sessionId, askId, paused) {
      const { conversation, rawId } = await reach(sessionId)
      return conversation.pauseAutoPick(rawId, askId, paused)
    },
  }
}

export function decisionFrom({
  ask,
  outcome,
  autoPickPaused,
  autoPickDueAtMs,
  canShowAnyway,
}: OwnerDecision): Decision {
  const autoPick: Decision["autoPick"] = autoPickPaused
    ? { state: "paused" }
    : autoPickDueAtMs === undefined
      ? undefined
      : { state: "due", atMs: autoPickDueAtMs }
  return {
    ask: askFrom(ask),
    askedAtMs: ask.askedAtMs,
    outcome: outcomeFrom(outcome),
    ...(autoPick ? { autoPick } : {}),
    ...(canShowAnyway ? { canShowAnyway } : {}),
  }
}

function outcomeFrom(outcome: OwnerDecision["outcome"]): DecisionOutcome {
  if (!outcome) return { state: "waiting" }
  if (outcome.state === "replaced") return { state: "replaced", atMs: outcome.atMs }
  if (outcome.state === "withdrawn") return { state: "withdrawn", atMs: outcome.atMs }
  if (outcome.settledBy === undefined)
    throw new Error("A decided or returned outcome names who settled it.")
  if (outcome.state === "returned")
    return {
      state: "returned",
      reason: outcome.reason ?? "",
      settledBy: outcome.settledBy,
      atMs: outcome.atMs,
    }
  return {
    state: "decided",
    text: outcome.text ?? "",
    ...(outcome.choice === undefined ? {} : { choice: outcome.choice }),
    settledBy: outcome.settledBy,
    atMs: outcome.atMs,
  }
}

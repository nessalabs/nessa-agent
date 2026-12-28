import {
  refusalCode,
  type ClientGroups,
  type OwnerDecision,
} from "@nessa/client/internal"
import type { DecisionSource } from "../../application/ports"
import type { Decision, DecisionOutcome } from "../../model/decisions"
import type { ChatIds } from "../../model/chat-place"
import { askFrom } from "./gateway-views"

export type DecisionsCalls = {
  readonly sessions: Pick<
    ClientGroups["sessions"],
    "listDecisions" | "setDecisionAutoPick"
  >
}

export function decisionsGateway({
  connected,
  chats: { runsOn },
}: {
  connected: (gatewayId: string) => Promise<DecisionsCalls>
  chats: Pick<ChatIds, "runsOn">
}): DecisionSource {
  const reach = async (sessionId: string) => {
    const { gatewayId, rawId } = runsOn(sessionId)
    return { sessions: (await connected(gatewayId)).sessions, sessionId: rawId }
  }
  return {
    async decisions(sessionId) {
      const { sessions, sessionId: conversationId } = await reach(sessionId)
      try {
        const { items: decisions } = await sessions.listDecisions({
          sessionId: conversationId,
        })
        return decisions.map(decisionFrom)
      } catch (error) {
        if (refusalCode(error) === "session_not_found") return []
        throw error
      }
    },
    async pauseAutoPick(sessionId, askId, paused) {
      const { sessions, sessionId: conversationId } = await reach(sessionId)
      return (
        await sessions.setDecisionAutoPick({ sessionId: conversationId, askId, paused })
      ).applied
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

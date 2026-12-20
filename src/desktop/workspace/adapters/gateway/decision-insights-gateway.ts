import { ConversationErrorCode, NessaRpcError, type ConversationApi } from "@nessa/client"
import type { DecisionInsightsSource } from "../../application/ports"
import {
  emptyHelperQueue,
  type DecisionInsights,
  type HelperSettings,
  type ReasonAnswer,
} from "../../model/decision-insights"
import {
  LOCAL_GATEWAY_ID,
  parseQualifiedId,
  qualifyEntityId,
} from "../../model/gateway-id"
import { channelIdFrom, gatewayChannelRef } from "./gateway-views"

function workspaceProjectId(gatewayId: string, projectId: string): string {
  return qualifyEntityId(gatewayId, channelIdFrom(projectId))
}

export interface DecisionInsightsClient {
  readonly conversation: Pick<
    ConversationApi,
    "explainDecision" | "decisionLog" | "decisionOverview"
  >
}

export function asDecisionInsightsClient(client: object): DecisionInsightsClient {
  const { conversation } = client as Partial<DecisionInsightsClient>
  if (
    !conversation?.explainDecision ||
    !conversation.decisionLog ||
    !conversation.decisionOverview
  ) {
    throw new Error("This gateway does not support decision insights.")
  }
  return { conversation }
}

const phase4Defaults: HelperSettings = {
  screen: false,
  sendBack: false,
  answer: false,
  askWhy: true,
  ruleQuestions: false,
}

export function decisionInsightsGateway({
  connected,
  activeWorkspaceId = () => LOCAL_GATEWAY_ID,
  subscribeWorkspace,
}: {
  connected: (gatewayId: string) => Promise<DecisionInsightsClient>
  activeWorkspaceId?: () => string
  subscribeWorkspace?: (listener: () => void) => () => void
}): DecisionInsightsSource {
  const listeners = new Set<() => void>()
  const notify = () => {
    listeners.forEach((listener) => listener())
  }
  let lastWorkspaceId = activeWorkspaceId()
  let unsubscribeWorkspace: (() => void) | undefined
  const onWorkspaceChange = () => {
    const next = activeWorkspaceId()
    if (next === lastWorkspaceId) return
    lastWorkspaceId = next
    notify()
  }

  return {
    workspaceId: () => activeWorkspaceId(),

    async read(projectId: string | null): Promise<DecisionInsights> {
      const target =
        projectId === null
          ? { gatewayId: activeWorkspaceId(), rawId: undefined }
          : parseQualifiedId(projectId)
      const { conversation } = await connected(target.gatewayId)
      const overview = await conversation.decisionOverview(
        target.rawId === undefined ? undefined : gatewayChannelRef(target.rawId),
      )
      return {
        projectId:
          overview.projectId === undefined
            ? null
            : workspaceProjectId(target.gatewayId, overview.projectId),
        days: overview.days,
        totals: overview.totals,
        projects: overview.projects.map((project) => ({
          ...project,
          projectId: workspaceProjectId(target.gatewayId, project.projectId),
        })),
        helper: {
          defaults: phase4Defaults,
          rev: 1,
        },
        notes: [],
        proposals: [],
        guesses: [],
        recent: overview.recent,
        truncated: overview.truncated,
      }
    },

    async rules() {
      return []
    },

    queue() {
      return emptyHelperQueue
    },

    async explain(sessionId, askId, reason): Promise<ReasonAnswer> {
      const { gatewayId, rawId } = parseQualifiedId(sessionId)
      try {
        const { conversation } = await connected(gatewayId)
        await conversation.explainDecision(askId, reason, rawId)
        notify()
        return "saved"
      } catch (error) {
        if (error instanceof NessaRpcError) {
          if (error.code === ConversationErrorCode.ExplainWindowExpired) return "late"
          if (
            error.code === ConversationErrorCode.AskNotSettled ||
            error.code === ConversationErrorCode.ConversationNotFound ||
            error.code === "forbidden" ||
            error.code === ConversationErrorCode.InvalidRequest
          ) {
            return "refused"
          }
        }
        return "unavailable"
      }
    },

    async changeRule() {
      return "refused"
    },

    async setHelper() {
      return "refused"
    },

    async forgetNote() {
      return "refused"
    },

    async changeAnswer() {
      return "refused"
    },

    async showAnyway() {
      return "refused"
    },

    subscribe(listener) {
      listeners.add(listener)
      if (listeners.size === 1 && subscribeWorkspace) {
        lastWorkspaceId = activeWorkspaceId()
        unsubscribeWorkspace = subscribeWorkspace(onWorkspaceChange)
      }
      return () => {
        listeners.delete(listener)
        if (listeners.size === 0) {
          unsubscribeWorkspace?.()
          unsubscribeWorkspace = undefined
        }
      }
    },
  }
}

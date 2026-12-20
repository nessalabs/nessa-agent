import { ConversationErrorCode, NessaRpcError, type ConversationApi } from "@nessa/client"
import type { DecisionInsightsSource, WorkspaceUpdate } from "../../application/ports"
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
  subscribeChanges,
}: {
  connected: (gatewayId: string) => Promise<DecisionInsightsClient>
  activeWorkspaceId?: () => string
  subscribeWorkspace?: (listener: () => void) => () => void
  subscribeChanges?: (listener: (update: WorkspaceUpdate) => void) => () => void
}): DecisionInsightsSource {
  const listeners = new Map<() => void, number>()
  const notify = () => {
    for (const listener of [...listeners.keys()]) {
      if (!listeners.has(listener)) continue
      try {
        listener()
      } catch {
        continue
      }
    }
  }
  let lastWorkspaceId = activeWorkspaceId()
  let readGatewayId: string | undefined
  const seenSessions = new Map<
    string,
    { readonly askId: string | undefined; readonly updatedAt: number }
  >()
  let unsubscribeWorkspace: (() => void) | undefined
  let unsubscribeChanges: (() => void) | undefined
  const matchesWorkspace = (gatewayId: string) =>
    gatewayId === activeWorkspaceId() || gatewayId === readGatewayId
  const onWorkspaceChange = () => {
    const next = activeWorkspaceId()
    if (next === lastWorkspaceId) return
    lastWorkspaceId = next
    readGatewayId = undefined
    seenSessions.clear()
    notify()
  }
  const onWorkspaceUpdate = (update: WorkspaceUpdate) => {
    switch (update.kind) {
      case "session": {
        const gatewayId =
          update.session.gatewayId ?? parseQualifiedId(update.session.id).gatewayId
        if (!matchesWorkspace(gatewayId)) return
        const nextAskId = update.session.ask?.askId
        const nextUpdatedAt = update.session.updatedAt
        const previous = seenSessions.get(update.session.id)
        seenSessions.set(update.session.id, {
          askId: nextAskId,
          updatedAt: nextUpdatedAt,
        })
        if (
          previous !== undefined &&
          previous.askId === nextAskId &&
          previous.updatedAt === nextUpdatedAt
        ) {
          return
        }
        notify()
        return
      }
      case "session-removed": {
        const gatewayId = parseQualifiedId(update.sessionId).gatewayId
        seenSessions.delete(update.sessionId)
        if (!matchesWorkspace(gatewayId)) return
        notify()
        return
      }
      case "resync":
        seenSessions.clear()
        notify()
        return
      case "transcript":
      case "catalog":
      case "runtimes":
        return
    }
  }

  return {
    workspaceId: () => activeWorkspaceId(),

    async read(projectId: string | null): Promise<DecisionInsights> {
      const target =
        projectId === null
          ? { gatewayId: activeWorkspaceId(), rawId: undefined }
          : parseQualifiedId(projectId)
      readGatewayId = target.gatewayId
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
      const wasEmpty = listeners.size === 0
      listeners.set(listener, (listeners.get(listener) ?? 0) + 1)
      if (wasEmpty) {
        lastWorkspaceId = activeWorkspaceId()
        seenSessions.clear()
        if (subscribeWorkspace) {
          unsubscribeWorkspace = subscribeWorkspace(onWorkspaceChange)
        }
        if (subscribeChanges) {
          unsubscribeChanges = subscribeChanges(onWorkspaceUpdate)
        }
      }
      let active = true
      return () => {
        if (!active) return
        active = false
        const count = listeners.get(listener) ?? 0
        if (count <= 1) {
          listeners.delete(listener)
        } else {
          listeners.set(listener, count - 1)
        }
        if (listeners.size === 0) {
          unsubscribeWorkspace?.()
          unsubscribeWorkspace = undefined
          unsubscribeChanges?.()
          unsubscribeChanges = undefined
          readGatewayId = undefined
          seenSessions.clear()
        }
      }
    },
  }
}

import {
  ConversationErrorCode,
  NessaRpcError,
  type ConversationApi,
  type DecisionHelperFlags,
  type ProjectRuleProposal,
  type ProjectRuleRecord,
  type RuleChanged,
  type RuleChangeParams,
} from "@nessa/client"
import type { DecisionInsightsSource, WorkspaceUpdate } from "../../application/ports"
import {
  emptyHelperQueue,
  type DecisionInsights,
  type HelperSettings,
  type ProjectRule,
  type ProjectRulesList,
  type ReasonAnswer,
  type RuleAnswer,
  type RuleProposal,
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

function helperFlagsFromWire(flags: DecisionHelperFlags): HelperSettings {
  return {
    screen: flags.screen,
    sendBack: flags.sendBack,
    answer: flags.answer,
    askWhy: flags.askWhy,
    ruleQuestions: flags.ruleQuestions,
    ...(flags.agent === undefined ? {} : { agent: flags.agent }),
    ...(flags.model === undefined ? {} : { model: flags.model }),
  }
}

function ruleFromWire(rule: ProjectRuleRecord): ProjectRule {
  const from =
    rule.source.askId === undefined
      ? undefined
      : {
          askId: rule.source.askId,
          ...(rule.source.assumption === undefined
            ? {}
            : { assumption: rule.source.assumption }),
        }
  return {
    id: rule.id,
    rev: rule.rev,
    text: rule.text,
    source: rule.source.label,
    ...(from === undefined ? {} : { from }),
  }
}

function proposalFromWire(proposal: ProjectRuleProposal): RuleProposal {
  return {
    id: proposal.id,
    text: proposal.text,
    source: proposal.source.label,
    ...(proposal.ruleId === undefined ? {} : { ruleId: proposal.ruleId }),
    baseRev: proposal.baseRev,
    stale: proposal.stale,
  }
}

export interface DecisionInsightsClient {
  readonly conversation: Pick<
    ConversationApi,
    | "explainDecision"
    | "decisionLog"
    | "decisionOverview"
    | "projectRules"
    | "changeRule"
    | "setDecisionHelper"
    | "decisionHelperQueue"
    | "showDecisionAnyway"
    | "forgetDecisionNote"
  >
  readonly on?: (
    event: "rule.changed",
    handler: (payload: RuleChanged) => void,
  ) => () => void
}

export function asDecisionInsightsClient(client: object): DecisionInsightsClient {
  const candidate = client as Partial<DecisionInsightsClient>
  const { conversation } = candidate
  if (
    !conversation?.explainDecision ||
    !conversation.decisionLog ||
    !conversation.decisionOverview ||
    !conversation.projectRules ||
    !conversation.changeRule ||
    !conversation.setDecisionHelper ||
    !conversation.decisionHelperQueue ||
    !conversation.showDecisionAnyway ||
    !conversation.forgetDecisionNote
  ) {
    throw new Error("This gateway does not support decision insights.")
  }
  const on = typeof candidate.on === "function" ? candidate.on.bind(client) : undefined
  return on ? { conversation, on } : { conversation }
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
  let cachedQueue = emptyHelperQueue
  let queueFetchEpoch = 0
  const queueSignature = (q: typeof emptyHelperQueue) =>
    JSON.stringify([
      q.screening,
      q.returned.map((r) => [r.sessionId, r.askId, r.why]),
      q.answered.map((a) => [a.sessionId, a.askId, a.answer]),
    ])
  const refreshQueue = (gatewayId: string) => {
    const epoch = ++queueFetchEpoch
    void connected(gatewayId)
      .then(({ conversation }) => conversation.decisionHelperQueue())
      .then((result) => {
        if (epoch !== queueFetchEpoch) return
        const nextQueue = {
          screening: result.screening,
          answered: result.answered.map((item) => ({
            sessionId: qualifyEntityId(gatewayId, item.conversationId),
            askId: item.askId,
            question: item.question,
            answer: item.choice,
            why: item.reason,
            projectName: "",
          })),
          returned: result.returned.map((item) => ({
            sessionId: qualifyEntityId(gatewayId, item.conversationId),
            askId: item.askId,
            question: item.question,
            why: item.why,
          })),
        }
        const changed = queueSignature(cachedQueue) !== queueSignature(nextQueue)
        cachedQueue = nextQueue
        if (changed) notify()
      })
      .catch(() => undefined)
  }
  const seenSessions = new Map<
    string,
    {
      readonly askId: string | undefined
      readonly shownAtMs: number | undefined
      readonly screeningDeadlineMs: number | undefined
      readonly updatedAt: number
    }
  >()
  const pushSubs = new Map<
    string,
    { readonly client: DecisionInsightsClient; readonly off: () => void }
  >()
  let pushEpoch = 0
  let unsubscribeWorkspace: (() => void) | undefined
  let unsubscribeChanges: (() => void) | undefined
  const matchesWorkspace = (gatewayId: string) =>
    gatewayId === activeWorkspaceId() || gatewayId === readGatewayId
  const detachPush = () => {
    pushEpoch += 1
    for (const sub of pushSubs.values()) {
      sub.off()
    }
    pushSubs.clear()
  }
  const attachPush = (gatewayId: string) => {
    if (listeners.size === 0) return
    const epoch = pushEpoch
    void connected(gatewayId)
      .then((client) => {
        if (epoch !== pushEpoch || listeners.size === 0 || !client.on) return
        const existing = pushSubs.get(gatewayId)
        if (existing?.client === client) return
        existing?.off()
        const off = client.on("rule.changed", () => {
          if (matchesWorkspace(gatewayId)) {
            refreshQueue(gatewayId)
            notify()
          }
        })
        pushSubs.set(gatewayId, { client, off })
      })
      .catch(() => undefined)
  }
  const onWorkspaceChange = () => {
    const next = activeWorkspaceId()
    if (next === lastWorkspaceId) return
    lastWorkspaceId = next
    readGatewayId = undefined
    cachedQueue = emptyHelperQueue
    seenSessions.clear()
    detachPush()
    attachPush(next)
    refreshQueue(next)
    notify()
  }
  const onWorkspaceUpdate = (update: WorkspaceUpdate) => {
    switch (update.kind) {
      case "session": {
        const gatewayId =
          update.session.gatewayId ?? parseQualifiedId(update.session.id).gatewayId
        if (!matchesWorkspace(gatewayId)) return
        const nextAskId = update.session.ask?.askId
        const nextShownAtMs = update.session.ask?.shownAtMs
        const nextScreeningDeadlineMs = update.session.ask?.screeningDeadlineMs
        const nextUpdatedAt = update.session.updatedAt
        const previous = seenSessions.get(update.session.id)
        seenSessions.set(update.session.id, {
          askId: nextAskId,
          shownAtMs: nextShownAtMs,
          screeningDeadlineMs: nextScreeningDeadlineMs,
          updatedAt: nextUpdatedAt,
        })
        if (
          previous !== undefined &&
          previous.askId === nextAskId &&
          previous.shownAtMs === nextShownAtMs &&
          previous.screeningDeadlineMs === nextScreeningDeadlineMs &&
          previous.updatedAt === nextUpdatedAt
        ) {
          return
        }
        refreshQueue(gatewayId)
        notify()
        return
      }
      case "session-removed": {
        const gatewayId = parseQualifiedId(update.sessionId).gatewayId
        seenSessions.delete(update.sessionId)
        if (!matchesWorkspace(gatewayId)) return
        refreshQueue(gatewayId)
        notify()
        return
      }
      case "resync":
        seenSessions.clear()
        detachPush()
        attachPush(activeWorkspaceId())
        refreshQueue(activeWorkspaceId())
        if (readGatewayId !== undefined && readGatewayId !== activeWorkspaceId()) {
          attachPush(readGatewayId)
        }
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
      attachPush(target.gatewayId)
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
          defaults: helperFlagsFromWire(overview.helper.defaults),
          ...(overview.helper.own === undefined
            ? {}
            : { own: helperFlagsFromWire(overview.helper.own) }),
          rev: overview.helper.rev,
        },
        notes: overview.notes.map((note) => ({
          id: note.id,
          text: note.text,
          source: note.source,
          ...(note.projectId === undefined
            ? {}
            : { projectId: workspaceProjectId(target.gatewayId, note.projectId) }),
          ...(note.ruleId === undefined ? {} : { ruleId: note.ruleId }),
          ...(note.ruleRev === undefined ? {} : { ruleRev: note.ruleRev }),
        })),
        proposals: overview.proposals.map(proposalFromWire),
        guesses: overview.guesses,
        ...(overview.nextQuestion === undefined
          ? {}
          : {
              nextQuestion: {
                sessionId: qualifyEntityId(
                  target.gatewayId,
                  overview.nextQuestion.conversationId,
                ),
                askId: overview.nextQuestion.askId,
                question: overview.nextQuestion.question,
              },
            }),
        recent: overview.recent.map((row) => ({
          askId: row.askId,
          ...(row.conversationId === undefined
            ? {}
            : { sessionId: qualifyEntityId(target.gatewayId, row.conversationId) }),
          question: row.question,
          answer: row.answer,
          by: row.by,
          against: row.against,
          ...(row.taught === undefined ? {} : { taught: row.taught }),
        })),
        truncated: overview.truncated,
      }
    },

    async rules(projectId: string): Promise<ProjectRulesList> {
      const { gatewayId, rawId } = parseQualifiedId(projectId)
      readGatewayId = gatewayId
      attachPush(gatewayId)
      const { conversation } = await connected(gatewayId)
      const result = await conversation.projectRules(gatewayChannelRef(rawId))
      return {
        rules: result.rules
          .filter((rule) => rule.state === "confirmed")
          .map(ruleFromWire),
        truncated: result.truncated,
      }
    },

    queue() {
      return cachedQueue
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

    async changeRule(projectId, change): Promise<RuleAnswer> {
      const { gatewayId, rawId } = parseQualifiedId(projectId)
      const wireProject = gatewayChannelRef(rawId)
      let params: RuleChangeParams
      switch (change.kind) {
        case "confirm":
          params = {
            projectId: wireProject,
            action: "confirm",
            text: change.text,
            source: change.from
              ? {
                  kind:
                    change.from.assumption === undefined
                      ? "decision_ask"
                      : "confirmed_assumption",
                  label:
                    change.from.assumption === undefined
                      ? "From your reason"
                      : "Confirmed assumption",
                  askId: change.from.askId,
                  ...(change.from.assumption === undefined
                    ? {}
                    : { assumption: change.from.assumption }),
                }
              : { kind: "manual", label: "Project rule" },
          }
          break
        case "accept":
          params = {
            projectId: wireProject,
            action: "confirm",
            proposalId: change.proposalId,
            text: change.text,
            ...(change.ruleId === undefined ? {} : { ruleId: change.ruleId }),
            ...(change.baseRev === undefined ? {} : { baseRev: change.baseRev }),
          }
          break
        case "edit":
          params = {
            projectId: wireProject,
            action: "edit",
            ruleId: change.ruleId,
            baseRev: change.baseRev,
            text: change.text,
          }
          break
        case "retire":
          params = {
            projectId: wireProject,
            action: "retire",
            ruleId: change.ruleId,
            baseRev: change.baseRev,
          }
          break
        case "reject":
          params = {
            projectId: wireProject,
            action: "reject",
            proposalId: change.proposalId,
          }
          break
        case "decline":
          params = {
            projectId: wireProject,
            action: "decline",
            ...(change.ruleId === undefined ? {} : { ruleId: change.ruleId }),
            ...(change.baseRev === undefined ? {} : { baseRev: change.baseRev }),
            ...(change.text === undefined ? {} : { text: change.text }),
            ...(change.askId === undefined
              ? {}
              : {
                  source: {
                    kind: "rule_question",
                    label: "Declined rule question",
                    askId: change.askId,
                  },
                }),
          }
          break
      }
      try {
        const { conversation } = await connected(gatewayId)
        await conversation.changeRule(params)
        notify()
        return "done"
      } catch (error) {
        if (error instanceof NessaRpcError) {
          if (error.code === ConversationErrorCode.RuleStale) {
            notify()
            return "stale"
          }
          if (
            error.code === ConversationErrorCode.RuleNotFound ||
            error.code === ConversationErrorCode.RuleLimitReached ||
            error.code === ConversationErrorCode.RuleQuestionNotAllowed ||
            error.code === ConversationErrorCode.StaleRuleBasis ||
            error.code === ConversationErrorCode.ChannelNotFound ||
            error.code === ConversationErrorCode.InvalidRequest ||
            error.code === "forbidden" ||
            error.code === "owner_required"
          ) {
            return "refused"
          }
        }
        return "unavailable"
      }
    },

    async setHelper(projectId, change, baseRev): Promise<RuleAnswer> {
      if (change.kind === "set" && change.key === "answer" && change.on) {
        return "refused"
      }
      const target =
        projectId === null
          ? { gatewayId: activeWorkspaceId(), rawId: undefined }
          : parseQualifiedId(projectId)
      try {
        const { conversation } = await connected(target.gatewayId)
        await conversation.setDecisionHelper({
          ...(target.rawId === undefined
            ? {}
            : { projectId: gatewayChannelRef(target.rawId) }),
          change:
            change.kind === "set"
              ? {
                  kind: "set",
                  key: change.key,
                  value: change.on,
                }
              : change.kind === "setModel"
                ? {
                    kind: "setModel",
                    agent: change.agent,
                    model: change.model,
                  }
                : { kind: change.kind },
          baseRev,
        })
        notify()
        return "done"
      } catch (error) {
        if (error instanceof NessaRpcError) {
          if (error.code === ConversationErrorCode.RuleStale) {
            notify()
            return "stale"
          }
          if (
            error.code === ConversationErrorCode.ChannelNotFound ||
            error.code === ConversationErrorCode.HelperAnswerDisabled ||
            error.code === ConversationErrorCode.AgentUnsupported ||
            error.code === ConversationErrorCode.ModelUnavailable ||
            error.code === ConversationErrorCode.InvalidRequest ||
            error.code === "forbidden"
          ) {
            return "refused"
          }
        }
        return "unavailable"
      }
    },

    async forgetNote(noteId): Promise<RuleAnswer> {
      const gatewayId = readGatewayId ?? activeWorkspaceId()
      try {
        const { conversation } = await connected(gatewayId)
        await conversation.forgetDecisionNote(noteId)
        notify()
        return "done"
      } catch (error) {
        if (error instanceof NessaRpcError) {
          if (
            error.code === ConversationErrorCode.InvalidRequest ||
            error.code === "forbidden"
          ) {
            return "refused"
          }
        }
        return "unavailable"
      }
    },

    async changeAnswer() {
      return "refused"
    },

    async showAnyway(sessionId, askId) {
      const { gatewayId, rawId } = parseQualifiedId(sessionId)
      try {
        const { conversation } = await connected(gatewayId)
        await conversation.showDecisionAnyway(rawId, askId)
        refreshQueue(gatewayId)
        notify()
        return "sent"
      } catch (error) {
        if (error instanceof NessaRpcError) {
          if (
            error.code === ConversationErrorCode.StalePermission ||
            error.code === ConversationErrorCode.AskNotReturned ||
            error.code === ConversationErrorCode.ConversationNotFound
          ) {
            refreshQueue(gatewayId)
            return "gone"
          }
          if (
            error.code === ConversationErrorCode.InvalidRequest ||
            error.code === "forbidden"
          ) {
            return "refused"
          }
        }
        return "unavailable"
      }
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
        attachPush(lastWorkspaceId)
        refreshQueue(lastWorkspaceId)
        if (readGatewayId !== undefined && readGatewayId !== lastWorkspaceId) {
          attachPush(readGatewayId)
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
          detachPush()
          readGatewayId = undefined
          seenSessions.clear()
        }
      }
    },
  }
}

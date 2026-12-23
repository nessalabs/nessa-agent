import {
  ConversationErrorCode,
  NessaRpcError,
  type ConversationApi,
  type DecisionHelperFlags,
  type DecisionHelperQueueResult,
  type DecisionHelperSettingsState,
  type ProjectRuleProposal,
  type ProjectRuleRecord,
  type RuleChanged,
  type RuleChangeParams,
} from "@nessa/client/internal"
import type { DecisionInsightsSource, WorkspaceUpdate } from "../../application/ports"
import {
  emptyHelperQueue,
  joinHelperQueues,
  type DecisionInsights,
  type ForgetAnswer,
  type HelperQueue,
  type HelperSaved,
  type HelperScopeState,
  type HelperSettings,
  type ProjectRule,
  type ProjectRulesList,
  type ReasonAnswer,
  type RuleAnswer,
  type RuleProposal,
  type ShownAnyway,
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
    easyChoices: flags.easyChoices,
    easyAfterSeconds: flags.easyAfterSeconds,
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

function helperFromWire(helper: DecisionHelperSettingsState): HelperScopeState {
  return {
    defaults: helperFlagsFromWire(helper.defaults),
    ...(helper.own === undefined ? {} : { own: helperFlagsFromWire(helper.own) }),
    rev: helper.rev,
  }
}

interface HeldQueue {
  queue: HelperQueue
  reading: boolean
  again: boolean
}

function queueFromWire(
  gatewayId: string,
  result: DecisionHelperQueueResult,
): HelperQueue {
  return {
    screening: result.screening,
    answered: result.answered.map((item) => ({
      sessionId: qualifyEntityId(gatewayId, item.conversationId),
      askId: item.askId,
      question: item.question,
      answer: item.choice,
      why: item.reason,
      atMs: item.atMs,
    })),
    returned: result.returned.map((item) => ({
      sessionId: qualifyEntityId(gatewayId, item.conversationId),
      askId: item.askId,
      question: item.question,
      why: item.why,
      atMs: item.atMs,
    })),
    truncated: result.truncated,
    failed: false,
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
    | "decisionHelperSettings"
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
    !conversation.decisionHelperSettings ||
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

type HelperOf = Pick<DecisionInsightsSource, "helper" | "setHelper">

export interface GatewayDecisionInsights extends DecisionInsightsSource {
  helperOn(gatewayId: () => string): HelperOf
}

export function decisionInsightsGateway({
  connected,
  activeWorkspaceId = () => LOCAL_GATEWAY_ID,
  workspaceGatewayIds = () => [activeWorkspaceId()],
  subscribeWorkspace,
  subscribeChanges,
}: {
  connected: (gatewayId: string) => Promise<DecisionInsightsClient>
  activeWorkspaceId?: () => string
  workspaceGatewayIds?: () => readonly string[]
  subscribeWorkspace?: (listener: () => void) => () => void
  subscribeChanges?: (listener: (update: WorkspaceUpdate) => void) => () => void
}): GatewayDecisionInsights {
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
  const queues = new Map<string, HeldQueue>()
  let shownQueue = emptyHelperQueue
  const showQueues = (): boolean => {
    const next = joinHelperQueues(
      workspaceGatewayIds().flatMap((gatewayId) => queues.get(gatewayId)?.queue ?? []),
    )
    if (JSON.stringify(next) === JSON.stringify(shownQueue)) return false
    shownQueue = next
    return true
  }
  const helperTarget = (projectId: string | null, gatewayOf = activeWorkspaceId) =>
    projectId === null
      ? { gatewayId: gatewayOf(), rawId: undefined }
      : parseQualifiedId(projectId)
  const refreshQueue = (gatewayId: string) => {
    if (!workspaceGatewayIds().includes(gatewayId)) return
    const held = queues.get(gatewayId) ?? {
      queue: emptyHelperQueue,
      reading: false,
      again: false,
    }
    queues.set(gatewayId, held)
    if (held.reading) {
      held.again = true
      return
    }
    held.reading = true
    const settle = (queue: HelperQueue) => {
      held.reading = false
      if (queues.get(gatewayId) !== held) return
      held.queue = queue
      if (held.again) {
        held.again = false
        refreshQueue(gatewayId)
      }
      if (showQueues()) notify()
    }
    void connected(gatewayId)
      .then(({ conversation }) => conversation.decisionHelperQueue())
      .then(
        (result) => settle(queueFromWire(gatewayId, result)),
        (error: unknown) => {
          console.error("Reading the decision helper's queue failed", error)
          settle({ ...held.queue, screening: 0, failed: true })
        },
      )
  }
  const refreshQueues = () => workspaceGatewayIds().forEach(refreshQueue)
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
    workspaceGatewayIds().includes(gatewayId) || gatewayId === readGatewayId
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
      .catch((error: unknown) => {
        console.error("Following a gateway's decision changes failed", error)
      })
  }
  const onWorkspaceChange = () => {
    const next = activeWorkspaceId()
    const gatewayIds = workspaceGatewayIds()
    if (next === lastWorkspaceId) {
      const gone = [...queues.keys()].filter((each) => !gatewayIds.includes(each))
      const found = gatewayIds.filter((each) => !queues.has(each))
      for (const gatewayId of gone) {
        queues.delete(gatewayId)
        pushSubs.get(gatewayId)?.off()
        pushSubs.delete(gatewayId)
      }
      for (const gatewayId of found) {
        attachPush(gatewayId)
        refreshQueue(gatewayId)
      }
      if (showQueues()) notify()
      return
    }
    lastWorkspaceId = next
    readGatewayId = undefined
    queues.clear()
    showQueues()
    seenSessions.clear()
    detachPush()
    gatewayIds.forEach(attachPush)
    refreshQueues()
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
        workspaceGatewayIds().forEach(attachPush)
        refreshQueues()
        if (
          readGatewayId !== undefined &&
          !workspaceGatewayIds().includes(readGatewayId)
        ) {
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

  const helperOn = (gatewayOf: () => string): HelperOf => ({
    async helper(projectId): Promise<HelperScopeState> {
      const target = helperTarget(projectId, gatewayOf)
      const { conversation } = await connected(target.gatewayId)
      return helperFromWire(
        await conversation.decisionHelperSettings(
          target.rawId === undefined ? undefined : gatewayChannelRef(target.rawId),
        ),
      )
    },

    async setHelper(projectId, change, baseRev): Promise<HelperSaved> {
      const target = helperTarget(projectId, gatewayOf)
      try {
        const { conversation } = await connected(target.gatewayId)
        const { helper } = await conversation.setDecisionHelper({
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
              : change,
          baseRev,
        })
        notify()
        return { status: "done", helper: helperFromWire(helper) }
      } catch (error) {
        if (error instanceof NessaRpcError) {
          if (error.code === ConversationErrorCode.RuleStale) {
            notify()
            return { status: "stale" }
          }
          if (
            error.code === ConversationErrorCode.ChannelNotFound ||
            error.code === ConversationErrorCode.AgentUnsupported ||
            error.code === ConversationErrorCode.ModelUnavailable ||
            error.code === ConversationErrorCode.InvalidRequest ||
            error.code === "forbidden"
          ) {
            return { status: "refused" }
          }
        }
        console.error("Saving the decision helper's settings failed", error)
        return { status: "unavailable" }
      }
    },
  })

  return {
    workspaceId: () => activeWorkspaceId(),

    async read(projectId: string | null): Promise<DecisionInsights> {
      const target = helperTarget(projectId)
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
        helper: helperFromWire(overview.helper),
        notes: overview.notes.map((note) => ({
          id: qualifyEntityId(target.gatewayId, note.id),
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
          ...(row.canShowAnyway ? { canShowAnyway: true as const } : {}),
          ...(row.taught === undefined ? {} : { taught: row.taught }),
        })),
        truncated: overview.truncated,
        notesTruncated: overview.notesTruncated,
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
      return shownQueue
    },

    readQueueAgain: refreshQueues,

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

    ...helperOn(activeWorkspaceId),

    helperOn,

    async forgetNote(noteId): Promise<ForgetAnswer> {
      const { gatewayId, rawId } = parseQualifiedId(noteId)
      try {
        const { conversation } = await connected(gatewayId)
        const { deleted } = await conversation.forgetDecisionNote(rawId)
        notify()
        return deleted ? "done" : "gone"
      } catch (error) {
        if (error instanceof NessaRpcError) {
          if (
            error.code === ConversationErrorCode.InvalidRequest ||
            error.code === "forbidden"
          ) {
            return "refused"
          }
        }
        console.error("Deleting a decision helper note failed", error)
        return "unavailable"
      }
    },

    async showAnyway(sessionId, askId): Promise<ShownAnyway> {
      const { gatewayId, rawId } = parseQualifiedId(sessionId)
      try {
        const { conversation } = await connected(gatewayId)
        const { ask } = await conversation.showDecisionAnyway(rawId, askId)
        refreshQueue(gatewayId)
        notify()
        return { answer: "shown", askId: ask.askId }
      } catch (error) {
        if (error instanceof NessaRpcError) {
          if (error.code === ConversationErrorCode.StalePermission)
            return { answer: "another-open" }
          if (error.code === ConversationErrorCode.AskNotReturned) {
            refreshQueue(gatewayId)
            return { answer: "not-returned" }
          }
          if (
            error.code === ConversationErrorCode.ConversationNotFound ||
            error.code === ConversationErrorCode.ConversationDeleted
          ) {
            refreshQueue(gatewayId)
            return { answer: "deleted" }
          }
          if (
            error.code === ConversationErrorCode.InvalidRequest ||
            error.code === "forbidden"
          ) {
            return { answer: "refused" }
          }
        }
        console.error("Showing a returned question again failed", error)
        return { answer: "unavailable" }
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
        workspaceGatewayIds().forEach(attachPush)
        refreshQueues()
        if (
          readGatewayId !== undefined &&
          !workspaceGatewayIds().includes(readGatewayId)
        ) {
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

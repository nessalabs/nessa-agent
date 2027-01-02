import type { ChatIds } from "../../model/chat-place"
import {
  SessionErrorCode,
  refusalCode,
  type ClientFollows,
  type ClientGroups,
  type DecisionHelperFlags,
  type DecisionsGetHelperQueueResult,
  type DecisionHelperSettingsState,
  type ProjectRuleProposal,
  type ProjectRuleRecord,
  type ProjectsChangeRuleParams,
} from "@nessa/client/internal"
import type { DecisionInsightsSource, WorkspaceUpdate } from "../../application/ports"
import {
  allProjectsRules,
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

function ruleFromWire(gatewayId: string, rule: ProjectRuleRecord): ProjectRule {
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
    id: rule.ruleId,
    rev: rule.revision,
    text: rule.text,
    source: rule.source.label,
    ...(from === undefined ? {} : { from }),
    ...(rule.projectId === allProjectsRules
      ? { allProjectsId: workspaceProjectId(gatewayId, allProjectsRules) }
      : {}),
  }
}

function proposalFromWire(proposal: ProjectRuleProposal): RuleProposal {
  return {
    id: proposal.proposalId,
    text: proposal.text,
    source: proposal.source.label,
    ...(proposal.ruleId === undefined ? {} : { ruleId: proposal.ruleId }),
    baseRev: proposal.baseRevision,
    stale: proposal.stale,
  }
}

function helperFromWire(helper: DecisionHelperSettingsState): HelperScopeState {
  return {
    defaults: helperFlagsFromWire(helper.defaults),
    ...(helper.own === undefined ? {} : { own: helperFlagsFromWire(helper.own) }),
    rev: helper.revision,
  }
}

interface HeldQueue {
  queue: HelperQueue
  reading: boolean
  again: boolean
}

function queueFromWire(
  gatewayId: string,
  result: DecisionsGetHelperQueueResult,
  knownAs: ChatIds["knownAs"],
): HelperQueue {
  return {
    screening: result.screening,
    answered: result.answered.map((item) => ({
      sessionId: knownAs(gatewayId, item.sessionId),
      askId: item.askId,
      question: item.question,
      answer: item.choice,
      why: item.reason,
      atMs: item.atMs,
    })),
    returned: result.returned.map((item) => ({
      sessionId: knownAs(gatewayId, item.sessionId),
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
  readonly sessions: Pick<
    ClientGroups["sessions"],
    | "explainDecision"
    | "getDecisionOverview"
    | "getDecisionHelper"
    | "setDecisionHelper"
    | "getDecisionHelperQueue"
    | "showDecisionAnyway"
    | "deleteDecisionHelperNote"
  >
  readonly projects: Pick<ClientGroups["projects"], "listRules" | "changeRule"> & {
    readonly followRules?: ClientFollows["projects"]["followRules"]
  }
}

const projectOf = (rawId: string | undefined) =>
  rawId === undefined ? {} : { projectId: gatewayChannelRef(rawId) }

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
  chats,
}: {
  connected: (gatewayId: string) => Promise<DecisionInsightsClient>
  activeWorkspaceId?: () => string
  workspaceGatewayIds?: () => readonly string[]
  subscribeWorkspace?: (listener: () => void) => () => void
  subscribeChanges?: (listener: (update: WorkspaceUpdate) => void) => () => void
  chats: ChatIds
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
  const rulesTarget = (projectId: string | null) =>
    projectId === null
      ? { gatewayId: activeWorkspaceId(), rawId: allProjectsRules }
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
      .then((calls) => calls.sessions.getDecisionHelperQueue({}))
      .then(
        (result) => settle(queueFromWire(gatewayId, result, chats.knownAs)),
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
  const ruleFollows = new Map<
    string,
    { readonly client: DecisionInsightsClient; readonly stop: () => void }
  >()
  const followAttempts = new Map<string, number>()
  let followEpoch = 0
  let unsubscribeWorkspace: (() => void) | undefined
  let unsubscribeChanges: (() => void) | undefined
  const matchesWorkspace = (gatewayId: string) =>
    workspaceGatewayIds().includes(gatewayId) || gatewayId === readGatewayId
  const bumpFollowAttempt = (gatewayId: string): number => {
    const next = (followAttempts.get(gatewayId) ?? 0) + 1
    followAttempts.set(gatewayId, next)
    return next
  }
  const stopFollow = (gatewayId: string) => {
    bumpFollowAttempt(gatewayId)
    ruleFollows.get(gatewayId)?.stop()
    ruleFollows.delete(gatewayId)
  }
  const detachFollows = () => {
    followEpoch += 1
    for (const gatewayId of followAttempts.keys()) {
      bumpFollowAttempt(gatewayId)
    }
    for (const sub of ruleFollows.values()) {
      sub.stop()
    }
    ruleFollows.clear()
  }
  const startFollow = (
    gatewayId: string,
    followRules: NonNullable<DecisionInsightsClient["projects"]["followRules"]>,
  ): (() => void) => {
    let stopped = false
    let abort: AbortController | undefined = new AbortController()
    const controller = abort
    let hadInitial = false
    const stop = () => {
      if (stopped) return
      stopped = true
      abort?.abort()
      abort = undefined
    }
    void (async () => {
      try {
        const stream = followRules({ signal: controller.signal })
        for await (const { changes } of stream) {
          if (stopped || abort !== controller) break
          const latest = changes.at(-1)
          if (!latest) continue
          const shouldRefresh = hadInitial || latest.revision > 0
          hadInitial = true
          if (shouldRefresh && matchesWorkspace(gatewayId)) {
            refreshQueue(gatewayId)
            notify()
          }
        }
      } catch {
        return
      } finally {
        if (abort === controller) {
          abort = undefined
          if (!stopped && ruleFollows.get(gatewayId)?.stop === stop) {
            ruleFollows.delete(gatewayId)
          }
        }
      }
    })()
    return stop
  }
  const attachFollow = (gatewayId: string) => {
    if (listeners.size === 0 || !matchesWorkspace(gatewayId)) return
    const epoch = followEpoch
    const attempt = bumpFollowAttempt(gatewayId)
    void connected(gatewayId)
      .then((client) => {
        if (
          epoch !== followEpoch ||
          attempt !== followAttempts.get(gatewayId) ||
          listeners.size === 0 ||
          !matchesWorkspace(gatewayId) ||
          !client.projects.followRules
        ) {
          return
        }
        const existing = ruleFollows.get(gatewayId)
        if (existing?.client === client) return
        existing?.stop()
        const stop = startFollow(gatewayId, client.projects.followRules)
        ruleFollows.set(gatewayId, { client, stop })
      })
      .catch((error: unknown) => {
        console.error("Following a gateway's decision changes failed", error)
      })
  }
  const setReadGateway = (gatewayId: string) => {
    const previous = readGatewayId
    readGatewayId = gatewayId
    if (previous !== undefined && previous !== gatewayId && !matchesWorkspace(previous)) {
      stopFollow(previous)
    }
    attachFollow(gatewayId)
  }
  const onWorkspaceChange = () => {
    const next = activeWorkspaceId()
    const gatewayIds = workspaceGatewayIds()
    if (next === lastWorkspaceId) {
      const gone = [...queues.keys()].filter((each) => !gatewayIds.includes(each))
      const found = gatewayIds.filter((each) => !queues.has(each))
      for (const gatewayId of gone) {
        queues.delete(gatewayId)
        if (gatewayId !== readGatewayId) {
          stopFollow(gatewayId)
        }
      }
      for (const gatewayId of found) {
        attachFollow(gatewayId)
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
    detachFollows()
    gatewayIds.forEach(attachFollow)
    refreshQueues()
    notify()
  }
  const noteSession = (
    session: Extract<WorkspaceUpdate, { kind: "session" }>["session"],
  ) => {
    const gatewayId = session.gatewayId ?? chats.runsOn(session.id).gatewayId
    if (!matchesWorkspace(gatewayId)) return undefined
    const nextAskId = session.ask?.askId
    const nextShownAtMs = session.ask?.shownAtMs
    const nextScreeningDeadlineMs = session.ask?.screeningDeadlineMs
    const nextUpdatedAt = session.updatedAt
    const previous = seenSessions.get(session.id)
    seenSessions.set(session.id, {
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
      return undefined
    }
    return gatewayId
  }
  const onWorkspaceUpdate = (update: WorkspaceUpdate) => {
    switch (update.kind) {
      case "session": {
        const gatewayId = noteSession(update.session)
        if (!gatewayId) return
        refreshQueue(gatewayId)
        notify()
        return
      }
      case "sessions": {
        const changed = new Set<string>()
        for (const session of update.sessions) {
          const gatewayId = noteSession(session)
          if (gatewayId) changed.add(gatewayId)
        }
        if (changed.size === 0) return
        for (const gatewayId of changed) refreshQueue(gatewayId)
        notify()
        return
      }
      case "session-removed": {
        const gatewayId = chats.runsOn(update.sessionId).gatewayId
        seenSessions.delete(update.sessionId)
        if (!matchesWorkspace(gatewayId)) return
        refreshQueue(gatewayId)
        notify()
        return
      }
      case "chat-places":
        refreshQueues()
        return
      case "resync":
        seenSessions.clear()
        detachFollows()
        workspaceGatewayIds().forEach(attachFollow)
        refreshQueues()
        if (
          readGatewayId !== undefined &&
          !workspaceGatewayIds().includes(readGatewayId)
        ) {
          attachFollow(readGatewayId)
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
      const calls = await connected(target.gatewayId)
      return helperFromWire(
        await calls.sessions.getDecisionHelper(projectOf(target.rawId)),
      )
    },

    async setHelper(projectId, change, baseRev): Promise<HelperSaved> {
      const target = helperTarget(projectId, gatewayOf)
      try {
        const calls = await connected(target.gatewayId)
        const { helper } = await calls.sessions.setDecisionHelper({
          ...projectOf(target.rawId),
          change:
            change.kind === "set"
              ? {
                  kind: "set",
                  key: change.key,
                  value: change.on,
                }
              : change,
          ifRevision: baseRev,
        })
        notify()
        return { status: "done", helper: helperFromWire(helper) }
      } catch (error) {
        const code = refusalCode(error)
        if (code !== undefined) {
          if (code === SessionErrorCode.RevisionMoved) {
            notify()
            return { status: "stale" }
          }
          if (
            code === SessionErrorCode.ProjectNotFound ||
            code === SessionErrorCode.AgentUnsupported ||
            code === SessionErrorCode.ModelUnavailable ||
            code === SessionErrorCode.InvalidRequest ||
            code === "not_allowed"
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
      setReadGateway(target.gatewayId)
      const calls = await connected(target.gatewayId)
      const overview = await calls.sessions.getDecisionOverview(projectOf(target.rawId))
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
          id: qualifyEntityId(target.gatewayId, note.noteId),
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
                sessionId: chats.knownAs(
                  target.gatewayId,
                  overview.nextQuestion.sessionId,
                ),
                askId: overview.nextQuestion.askId,
                question: overview.nextQuestion.question,
              },
            }),
        recent: overview.recent.map((row) => ({
          askId: row.askId,
          ...(row.sessionId === undefined
            ? {}
            : { sessionId: chats.knownAs(target.gatewayId, row.sessionId) }),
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

    async rules(projectId: string | null): Promise<ProjectRulesList> {
      const { gatewayId, rawId } = rulesTarget(projectId)
      setReadGateway(gatewayId)
      const calls = await connected(gatewayId)
      const result = await calls.projects.listRules({
        projectId: gatewayChannelRef(rawId),
      })
      return {
        rules: result.items
          .filter((rule) => rule.state === "confirmed")
          .map((rule) => ruleFromWire(gatewayId, rule)),
        truncated: result.truncated,
      }
    },

    queue() {
      return shownQueue
    },

    readQueueAgain: refreshQueues,

    async explain(sessionId, askId, reason): Promise<ReasonAnswer> {
      const { gatewayId, rawId } = chats.runsOn(sessionId)
      try {
        const calls = await connected(gatewayId)
        await calls.sessions.explainDecision({
          askId,
          reason: reason.trim(),
          sessionId: rawId,
        })
        notify()
        return "saved"
      } catch (error) {
        const code = refusalCode(error)
        if (code !== undefined) {
          if (code === SessionErrorCode.ExplainWindowExpired) return "late"
          if (
            code === SessionErrorCode.AskNotSettled ||
            code === SessionErrorCode.SessionNotFound ||
            code === "not_allowed" ||
            code === SessionErrorCode.InvalidRequest
          ) {
            return "refused"
          }
        }
        return "unavailable"
      }
    },

    async changeRule(projectId, change): Promise<RuleAnswer> {
      const { gatewayId, rawId } = rulesTarget(projectId)
      const wireProject = gatewayChannelRef(rawId)
      let params: ProjectsChangeRuleParams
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
              : {
                  kind: "manual",
                  label: rawId === allProjectsRules ? "Your rule" : "Project rule",
                },
          }
          break
        case "accept":
          params = {
            projectId: wireProject,
            action: "confirm",
            proposalId: change.proposalId,
            text: change.text,
            ...(change.ruleId === undefined ? {} : { ruleId: change.ruleId }),
            ...(change.baseRev === undefined ? {} : { ifRevision: change.baseRev }),
          }
          break
        case "edit":
          params = {
            projectId: wireProject,
            action: "edit",
            ruleId: change.ruleId,
            ifRevision: change.baseRev,
            text: change.text,
          }
          break
        case "retire":
          params = {
            projectId: wireProject,
            action: "retire",
            ruleId: change.ruleId,
            ifRevision: change.baseRev,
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
            ...(change.baseRev === undefined ? {} : { ifRevision: change.baseRev }),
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
        const calls = await connected(gatewayId)
        await calls.projects.changeRule(
          params.text === undefined ? params : { ...params, text: params.text.trim() },
        )
        notify()
        return "done"
      } catch (error) {
        const code = refusalCode(error)
        if (code !== undefined) {
          if (code === SessionErrorCode.RevisionMoved) {
            notify()
            return "stale"
          }
          if (
            code === SessionErrorCode.RuleNotFound ||
            code === SessionErrorCode.RuleLimitReached ||
            code === SessionErrorCode.RuleQuestionNotAllowed ||
            code === SessionErrorCode.RuleBasisMoved ||
            code === SessionErrorCode.ProjectNotFound ||
            code === SessionErrorCode.InvalidRequest ||
            code === "not_allowed" ||
            code === "owner_required"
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
        const calls = await connected(gatewayId)
        const { deleted } = await calls.sessions.deleteDecisionHelperNote({
          noteId: rawId,
        })
        notify()
        return deleted ? "done" : "gone"
      } catch (error) {
        const code = refusalCode(error)
        if (code !== undefined) {
          if (code === SessionErrorCode.InvalidRequest || code === "not_allowed") {
            return "refused"
          }
        }
        console.error("Deleting a decision helper note failed", error)
        return "unavailable"
      }
    },

    async showAnyway(sessionId, askId): Promise<ShownAnyway> {
      const { gatewayId, rawId } = chats.runsOn(sessionId)
      try {
        const calls = await connected(gatewayId)
        const { ask } = await calls.sessions.showDecisionAnyway({
          sessionId: rawId,
          askId,
        })
        refreshQueue(gatewayId)
        notify()
        return { answer: "shown", askId: ask.askId }
      } catch (error) {
        const code = refusalCode(error)
        if (code !== undefined) {
          if (code === SessionErrorCode.StalePermission) return { answer: "another-open" }
          if (code === SessionErrorCode.AskNotReturned) {
            refreshQueue(gatewayId)
            return { answer: "not-returned" }
          }
          if (
            code === SessionErrorCode.SessionNotFound ||
            code === SessionErrorCode.SessionDeleted
          ) {
            refreshQueue(gatewayId)
            return { answer: "deleted" }
          }
          if (code === SessionErrorCode.InvalidRequest || code === "not_allowed") {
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
        workspaceGatewayIds().forEach(attachFollow)
        refreshQueues()
        if (
          readGatewayId !== undefined &&
          !workspaceGatewayIds().includes(readGatewayId)
        ) {
          attachFollow(readGatewayId)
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
          detachFollows()
          readGatewayId = undefined
          seenSessions.clear()
        }
      }
    },
  }
}

import { SessionErrorCode, refusalCode, type ClientGroups } from "@nessa/client/internal"
import type {
  Answer,
  NextPart,
  ScorecardSource,
} from "../../../scorecard/application/ports"
import type { Refusal } from "../../../scorecard/model/latest"
import type {
  After,
  ChatSpot,
  Part,
  ScorecardOverview,
  ScorecardRule,
  Standing,
  Steer as BaseSteer,
  SteerAsk as BaseSteerAsk,
  SteerPlace,
  SteerSend,
  TestsStand,
  ToolAsk,
  ToolGroup,
  ToolRun,
  ToolRunEnd,
  ToolSection,
} from "../../../scorecard/model/scorecard"
import type { ChatIds } from "../../model/chat-place"
import { parseQualifiedId } from "../../model/gateway-id"
import { gatewayChannelRef } from "./gateway-views"

type SessionsGroup = ClientGroups["sessions"]
type WireOverview = Awaited<ReturnType<SessionsGroup["getScorecardOverview"]>>
type WireToolSection = Awaited<
  ReturnType<SessionsGroup["listScorecardTools"]>
>["items"][number]
type WireToolGroupPart = Awaited<ReturnType<SessionsGroup["listScorecardMoreTools"]>>
type WireToolGroup = WireToolGroupPart["items"][number]
type WireToolRunPart = Awaited<ReturnType<SessionsGroup["listScorecardRuns"]>>
type WireToolRun = WireToolRunPart["items"][number]
type WireRule = Awaited<ReturnType<SessionsGroup["listScorecardRules"]>>["items"][number]
type WireSteerPart = Awaited<ReturnType<SessionsGroup["listScorecardSteers"]>>
type WireSteer = WireSteerPart["items"][number]
type WireSteerAskParam = Parameters<SessionsGroup["listScorecardSteers"]>[0]["ask"]

export type PagedRefusal = Refusal | "moved"

export type SteerOriginKind = WireSteer["origin"]["kind"]

export type SteerOriginFilter = NonNullable<WireSteerAskParam["origin"]>

export interface SteerOrigin {
  readonly kind: SteerOriginKind
  readonly detail: string | null
}

export interface GatewaySteer extends BaseSteer {
  readonly origin: SteerOrigin
}

export interface GatewaySteerAsk extends BaseSteerAsk {
  readonly origin?: SteerOriginFilter
}

export interface ScorecardGatewaySource extends ScorecardSource {
  steers(
    sessionId: string,
    ask: GatewaySteerAsk,
    limit: number,
  ): Promise<Answer<Part<GatewaySteer>>>
  moreSteers(
    sessionId: string,
    ask: GatewaySteerAsk,
    after: After,
  ): Promise<NextPart<GatewaySteer>>
  markSteersEvaluated(
    projectId: string | null,
    steerIds: readonly string[],
    requestId?: string,
  ): Promise<Answer<{ readonly marked: number }>>
}

export type {
  After,
  Answer,
  NextPart,
  Part,
  Refusal,
  ScorecardSource,
  SteerSend,
  ToolAsk,
}

export interface ScorecardCalls {
  readonly sessions: Pick<
    ClientGroups["sessions"],
    | "getScorecardOverview"
    | "listScorecardTools"
    | "listScorecardMoreTools"
    | "listScorecardRuns"
    | "listScorecardMoreRuns"
    | "listScorecardRules"
    | "listScorecardSteers"
    | "listScorecardMoreSteers"
    | "sendScorecardSteers"
  >
  readonly projects?: Pick<ClientGroups["projects"], "markSteersEvaluated">
}

function mapRefusal(error: unknown): Refusal {
  const code = refusalCode(error)
  if (
    code === "not_allowed" ||
    code === "owner_required" ||
    code === SessionErrorCode.CapabilitiesRefused ||
    code === SessionErrorCode.SessionNotFound ||
    code === SessionErrorCode.SessionDeleted
  ) {
    return "denied"
  }
  if (code === "method_not_found" || code === SessionErrorCode.NotSupported) {
    return "not_offered"
  }
  return "unanswered"
}

function mapPagedRefusal(error: unknown): PagedRefusal {
  if (refusalCode(error) === SessionErrorCode.Moved) {
    return "moved"
  }
  return mapRefusal(error)
}

function standingFromWire(wire: WireOverview["standing"]): Standing {
  switch (wire.state) {
    case "working":
      return { state: "working" }
    case "stopped":
      return { state: "stopped" }
    case "ready":
      return {
        state: "ready",
        isPushed: wire.isPushed ?? null,
        stillFailing: wire.stillFailing ?? null,
      }
    case "needs_ok":
      return { state: "needs_ok", tool: wire.tool ?? "Permission" }
    case "needs_answer":
      return { state: "needs_answer", question: wire.question ?? "Question" }
    default:
      return { state: "stuck", failedTimes: wire.failedTimes ?? 3 }
  }
}

function testsFromWire(wire: WireOverview["tests"]): TestsStand | null {
  if (!wire) return null
  if (wire.state === "not_run") return { state: "not_run" }
  return { state: wire.state, command: wire.command ?? "" }
}

function overviewFromWire(wire: WireOverview): ScorecardOverview {
  return {
    standing: standingFromWire(wire.standing),
    tests: testsFromWire(wire.tests),
    changes: wire.changes
      ? { additions: wire.changes.additions, deletions: wire.changes.deletions }
      : null,
    rules: wire.rules ? { corrected: wire.rules.corrected } : null,
    steers: wire.steers ?? null,
    toolCalls: wire.toolCalls ?? null,
    costMicros: wire.costMicros ?? null,
    time: wire.time
      ? {
          totalMs: wire.time.totalMs,
          waitedOnYouMs: wire.time.waitedOnYouMs,
          longestWait: wire.time.longestWait
            ? { ms: wire.time.longestWait.ms, on: wire.time.longestWait.on }
            : null,
        }
      : null,
  }
}

function spotFromWire(spot: { turnId: string; toolCallId?: string }): ChatSpot {
  return spot.toolCallId === undefined
    ? { turnId: spot.turnId }
    : { turnId: spot.turnId, toolCallId: spot.toolCallId }
}

function toolRunEndFromWire(end: WireToolRun["end"]): ToolRunEnd {
  switch (end.state) {
    case "waiting":
      return { state: "waiting" }
    case "running":
      return { state: "running" }
    case "completed":
      return { state: "completed", ms: end.ms ?? null }
    case "failed":
      return { state: "failed", why: end.why ?? null }
    default:
      return { state: "not_run", by: end.by ?? "stop" }
  }
}

function toolRunFromWire(run: WireToolRun): ToolRun {
  return {
    id: run.id,
    turn: run.turn,
    turnText: run.turnText,
    spot: spotFromWire(run.spot),
    end: toolRunEndFromWire(run.end),
  }
}

function toolGroupFromWire(group: WireToolGroup): ToolGroup {
  return {
    key: group.key,
    kind: group.kind,
    target: group.target,
    runs: group.runs,
    failures: group.failures,
    isFailing: group.isFailing,
    latest: toolRunFromWire(group.latest),
  }
}

function partFromWire<W, T>(
  wire: { items: readonly W[]; next?: string; left?: number },
  mapItem: (item: W) => T,
): Part<T> {
  return {
    items: wire.items.map(mapItem),
    more:
      wire.next !== undefined && wire.left !== undefined && wire.left > 0
        ? { left: wire.left, cursor: wire.next }
        : null,
  }
}

function toolSectionFromWire(section: WireToolSection): ToolSection {
  return {
    id: section.id,
    count: section.count,
    groups: partFromWire<WireToolGroup, ToolGroup>(section.groups, toolGroupFromWire),
  }
}

function ruleFromWire(rule: WireRule): ScorecardRule {
  return {
    id: rule.id,
    rev: rule.rev,
    text: rule.text,
    state: rule.state,
    uses: rule.uses.map((u: WireRule["uses"][number]) => ({
      id: u.id,
      turn: u.turn,
      note: u.note,
      spot: spotFromWire(u.spot),
    })),
  }
}

function steerFromWire(steer: WireSteer): GatewaySteer {
  return {
    id: steer.id,
    kind: steer.kind,
    origin: {
      kind: steer.origin.kind,
      detail: steer.origin.detail ?? null,
    },
    words: steer.words ?? null,
    atMs: steer.atMs,
    sentAtMs: steer.sentAtMs ?? null,
    chatTitle: steer.sessionTitle,
    before: steer.before,
    target: steer.target ?? null,
    after: steer.after ?? null,
  }
}

function wirePlace(place: SteerPlace): "session" | "project" | "everywhere" {
  return place === "chat" ? "session" : place
}

function wireSteerAsk(ask: GatewaySteerAsk): WireSteerAskParam {
  return {
    place: wirePlace(ask.place),
    kind: ask.kind,
    ...(ask.place === "chat" || ask.days === null ? {} : { days: ask.days }),
    isUnsentOnly: ask.isUnsentOnly,
    ...(ask.origin === undefined ? {} : { origin: ask.origin }),
  }
}

export function scorecardGateway({
  connected,
  chats,
  activeWorkspaceId = () => "local",
  newId = () => crypto.randomUUID(),
}: {
  connected: (gatewayId: string) => Promise<ScorecardCalls>
  chats: Pick<ChatIds, "runsOn" | "knownAs">
  activeWorkspaceId?: () => string
  newId?: () => string
}): ScorecardGatewaySource {
  const reach = async (sessionId: string) => {
    const { gatewayId, rawId } = chats.runsOn(sessionId)
    const client = await connected(gatewayId)
    return { gatewayId, sessionId: rawId, sessions: client.sessions }
  }

  return {
    async overview(id): Promise<Answer<ScorecardOverview>> {
      try {
        const { sessions, sessionId } = await reach(id)
        const wire = await sessions.getScorecardOverview({ sessionId })
        return { ok: true, value: overviewFromWire(wire) }
      } catch (error) {
        return { ok: false, why: mapRefusal(error) }
      }
    },

    async tools(id, ask, limit): Promise<Answer<readonly ToolSection[]>> {
      try {
        const { sessions, sessionId } = await reach(id)
        const res = await sessions.listScorecardTools({ sessionId, ask, limit })
        return { ok: true, value: res.items.map(toolSectionFromWire) }
      } catch (error) {
        return { ok: false, why: mapRefusal(error) }
      }
    },

    async moreTools(id, ask, section, after): Promise<NextPart<ToolGroup>> {
      try {
        const { sessions, sessionId } = await reach(id)
        const res = await sessions.listScorecardMoreTools({
          sessionId,
          ask,
          section,
          after: after.cursor,
          limit: after.limit,
        })
        return { ok: true, value: partFromWire(res, toolGroupFromWire) }
      } catch (error) {
        return { ok: false, why: mapPagedRefusal(error) }
      }
    },

    async runs(id, groupKey, limit): Promise<Answer<Part<ToolRun>>> {
      try {
        const { sessions, sessionId } = await reach(id)
        const res = await sessions.listScorecardRuns({
          sessionId,
          groupKey,
          limit,
        })
        return { ok: true, value: partFromWire(res, toolRunFromWire) }
      } catch (error) {
        return { ok: false, why: mapRefusal(error) }
      }
    },

    async moreRuns(id, groupKey, after): Promise<NextPart<ToolRun>> {
      try {
        const { sessions, sessionId } = await reach(id)
        const res = await sessions.listScorecardMoreRuns({
          sessionId,
          groupKey,
          after: after.cursor,
          limit: after.limit,
        })
        return { ok: true, value: partFromWire(res, toolRunFromWire) }
      } catch (error) {
        return { ok: false, why: mapPagedRefusal(error) }
      }
    },

    async rules(id): Promise<Answer<readonly ScorecardRule[]>> {
      try {
        const { sessions, sessionId } = await reach(id)
        const res = await sessions.listScorecardRules({ sessionId })
        return { ok: true, value: res.items.map(ruleFromWire) }
      } catch (error) {
        return { ok: false, why: mapRefusal(error) }
      }
    },

    async steers(id, ask, limit): Promise<Answer<Part<GatewaySteer>>> {
      try {
        const { sessions, sessionId } = await reach(id)
        const res = await sessions.listScorecardSteers({
          sessionId,
          ask: wireSteerAsk(ask),
          limit,
        })
        return { ok: true, value: partFromWire(res, steerFromWire) }
      } catch (error) {
        return { ok: false, why: mapRefusal(error) }
      }
    },

    async moreSteers(id, ask, after): Promise<NextPart<GatewaySteer>> {
      try {
        const { sessions, sessionId } = await reach(id)
        const res = await sessions.listScorecardMoreSteers({
          sessionId,
          ask: wireSteerAsk(ask),
          after: after.cursor,
          limit: after.limit,
        })
        return { ok: true, value: partFromWire(res, steerFromWire) }
      } catch (error) {
        return { ok: false, why: mapPagedRefusal(error) }
      }
    },

    async send(id, send): Promise<Answer<{ readonly sessionId: string }>> {
      try {
        const { gatewayId, sessions, sessionId } = await reach(id)
        const res = await sessions.sendScorecardSteers(
          {
            sessionId,
            steerIds: [...send.steerIds],
            prompt: send.prompt,
            agentId: send.agentId,
            place: wirePlace(send.place),
          },
          { requestId: send.requestId },
        )
        return {
          ok: true,
          value: { sessionId: chats.knownAs(gatewayId, res.sessionId) },
        }
      } catch (error) {
        return { ok: false, why: mapRefusal(error) }
      }
    },

    async markSteersEvaluated(
      projectId,
      steerIds,
      requestId = newId(),
    ): Promise<Answer<{ readonly marked: number }>> {
      try {
        const target =
          projectId === null
            ? { gatewayId: activeWorkspaceId(), rawId: undefined }
            : parseQualifiedId(projectId)
        const client = await connected(target.gatewayId)
        if (!client.projects) return { ok: false, why: "not_offered" }
        const res = await client.projects.markSteersEvaluated(
          {
            ...(target.rawId === undefined
              ? {}
              : { projectId: gatewayChannelRef(target.rawId) }),
            steerIds: [...steerIds],
          },
          { requestId },
        )
        return { ok: true, value: { marked: res.marked } }
      } catch (error) {
        return { ok: false, why: mapRefusal(error) }
      }
    },
  }
}

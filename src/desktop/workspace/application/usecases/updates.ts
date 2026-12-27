import type { AgentRuntimeStatus } from "@nessa/client/internal"
import { holdRuntimes, type HeldRuntimes } from "../../model/agent-runtimes"
import type { ModelCatalog } from "../../../model/model-catalog"
import type { StageMismatch, WorkspaceFailureReason } from "../../model/failure"
import {
  byRecency,
  consistentIndex,
  type WorkspaceIndex,
  type SessionSummary,
} from "../../model/workspace-index"
import { paneCount, removePane, singlePane } from "../../../split-panes/model/pane-layout"
import { paneItemKey, sessionItem } from "../../model/pane-item"
import { forgotten, remembered, removedAt } from "../../model/retention"
import type { ChatPlace } from "../../model/chat-place"
import { homeGateway, rooted, rootsOf } from "../../model/project-join"
import { belongsToActiveWorkspace } from "../../model/active-workspace"
import { parseQualifiedId, qualifyEntityId } from "../../model/gateway-id"
import { fromSource, knownToSource, supersedes } from "../../model/revision"
import type { Transcript } from "../../model/transcript"
import type { WorkspaceUpdate } from "../ports"
import {
  channelOf,
  entry,
  forgetSession,
  gatewayRuntimes,
  listedSessions,
  modelForNextTurn,
  paneIds,
  paneShowingSession,
  rehomeDraft,
  isReadable,
  isReadWhereItRuns,
  sessionOf,
  shownIds,
  withPanes,
  without,
  withSession,
  withTranscript,
  type WorkspaceState,
} from "../workspace-state"
import { createDraft } from "./panes"

function removedSince(state: WorkspaceState, session: SessionSummary): boolean {
  const at = removedAt(state.removed, session.id)
  return at !== undefined && at >= session.revision
}

function holdsConversation(state: WorkspaceState, transcript: Transcript): boolean {
  if (!isReadable(state, transcript.sessionId) || !fromSource(transcript)) return false
  const held = entry(state.transcripts, transcript.sessionId)
  if (held) return supersedes(transcript, held)
  const remembered = entry(state.conversationRevisions, transcript.sessionId)
  return remembered === undefined || transcript.revision >= remembered
}

function summaryHeard(state: WorkspaceState, heard: SessionSummary): WorkspaceState {
  const session = rooted(heard, rootsOf(state.channels))
  if (!fromSource(session) || removedSince(state, session)) return state
  const held = sessionOf(state, session.id)
  if (!supersedes(session, held)) return state
  return withSession(
    {
      ...(held && held.gatewayId !== session.gatewayId
        ? movedElsewhere(state, held.id)
        : state),
      removed: forgotten(state.removed, session.id),
      drafts: without(state.drafts, session.id),
      chosenModels: without(state.chosenModels, session.id),
    },
    session,
  )
}

function movedElsewhere(state: WorkspaceState, sessionId: string): WorkspaceState {
  return {
    ...state,
    transcriptFailures: without(state.transcriptFailures, sessionId),
    transcripts: shownIds(state).has(sessionId)
      ? state.transcripts
      : without(state.transcripts, sessionId),
  }
}

function removeSession(
  state: WorkspaceState,
  sessionId: string,
  draftId: string,
): WorkspaceState {
  const session = sessionOf(state, sessionId)
  if (!session) return state
  const removed = forgetSession(state, sessionId)
  const panes = state.panes
  const showing = panes && paneShowingSession(panes, sessionId)
  if (!panes || !showing) return removed
  if (paneCount(panes) > 1) return withPanes(removed, removePane(panes, showing.key))
  const restarted = createDraft(removed, {
    draftId,
    channelId: session.channelId,
    model: modelForNextTurn(state, sessionId) ?? session.model,
    target: showing.key,
  })
  const next = restarted !== removed ? restarted : withPanes(removed, null)
  return { ...next, view: state.view }
}

export function indexLoaded(
  state: WorkspaceState,
  {
    index: given,
    draftId,
    read,
  }: { index: WorkspaceIndex; draftId: string; read: string },
): WorkspaceState {
  const asked = state.reading.find((pending) => pending.read === read)
  if (asked?.outrun) return { ...state, reading: readAnswered(state.reading, read) }
  const index = consistentIndex(given).index
  const inChannel = index.sessions
  const listed = new Set(inChannel.map((session) => session.id))
  const kept = new Set(asked?.heard ?? [])
  const heard = inChannel.reduce(
    summaryHeard,
    draftsFollowHome(
      withAsks(
        refiled({
          ...state,
          sections: index.sections,
          channels: index.channels,
          chatPlaces: byChat(index.chatPlaces ?? []),
        }),
      ),
    ),
  )
  const reconciled = listedSessions(heard)
    .filter(
      (session) =>
        knownToSource(session) && !listed.has(session.id) && !kept.has(session.id),
    )
    .reduce(
      (current, session) =>
        removeSession(
          {
            ...current,
            removed: remembered(current.removed, {
              sessionId: session.id,
              revision: session.revision,
            }),
          },
          session.id,
          draftId,
        ),
      heard,
    )
  const loaded: WorkspaceState = {
    ...reconciled,
    status: "ready",
    failure: null,
    failureStages: null,
    reading: outrunBy(readAnswered(state.reading, read), state.reading, read),
  }
  const orgIds = new Set(state.organizationGatewayIds)
  const gatewayKeys = Object.keys(state.gateways)
  const knownGatewayIds = gatewayKeys.length > 0 ? new Set(gatewayKeys) : undefined
  const activeSections = index.sections.filter((section) =>
    belongsToActiveWorkspace(
      section.gatewayId,
      state.activeGatewayId,
      orgIds,
      knownGatewayIds,
    ),
  )
  const activeChannels = index.channels.filter((channel) =>
    belongsToActiveWorkspace(
      channel.gatewayId,
      state.activeGatewayId,
      orgIds,
      knownGatewayIds,
    ),
  )
  if (state.panes) {
    const view = loaded.view
    return channelOf(loaded, view.channelId)
      ? loaded
      : { ...loaded, view: { channelId: activeChannels[0]?.id ?? "" } }
  }
  const first = activeChannels.find(
    (channel) => channel.sectionId === activeSections[0]?.id,
  )
  const channelId = first?.id ?? activeChannels[0]?.id ?? ""
  const sessions = listedSessions(loaded).filter((session) =>
    belongsToActiveWorkspace(
      session.gatewayId,
      state.activeGatewayId,
      orgIds,
      knownGatewayIds,
    ),
  )
  const opening = sessions
    .filter((session) => session.channelId === channelId)
    .sort(byRecency)[0]
  const expandedChannels = [
    ...new Set([
      channelId,
      ...sessions
        .filter((session) => session.status === "needs-you")
        .map((session) => session.channelId),
    ]),
  ].filter((id) => id !== "")
  const opened: WorkspaceState = {
    ...loaded,
    view: { channelId },
    tree: { ...state.tree, expandedChannels },
  }
  if (opening) return withPanes(opened, singlePane(paneItemKey(sessionItem(opening.id))))
  if (!channelId) return opened
  return createDraft(opened, { draftId, channelId })
}

function refiled(state: WorkspaceState): WorkspaceState {
  const roots = rootsOf(state.channels)
  if (roots.size === 0) return state
  let sessions = state.sessions
  for (const session of Object.values(state.sessions)) {
    const filed = rooted(session, roots)
    if (filed !== session) sessions = { ...sessions, [session.id]: filed }
  }
  return sessions === state.sessions ? state : { ...state, sessions }
}

function withAsks(state: WorkspaceState): WorkspaceState {
  return listedSessions(state).reduce(withSession, state)
}

function byChat(places: readonly ChatPlace[]): Readonly<Record<string, ChatPlace>> {
  return Object.fromEntries(places.map((place) => [place.sessionId, place]))
}

export function chatPlacesHeard(
  state: WorkspaceState,
  { places }: { places: readonly ChatPlace[] },
): WorkspaceState {
  return withAsks({ ...state, chatPlaces: byChat(places) })
}

function draftsFollowHome(state: WorkspaceState): WorkspaceState {
  let next = state
  for (const draft of Object.values(state.drafts)) {
    const project = channelOf(next, draft.channelId)
    if (!project?.places) continue
    const home = homeGateway(project)
    const { gatewayId, rawId } = parseQualifiedId(draft.id)
    if (gatewayId !== home)
      next = rehomeDraft(next, draft.id, qualifyEntityId(home, rawId))
  }
  return next
}

function outrunBy(
  pending: WorkspaceState["reading"],
  asked: WorkspaceState["reading"],
  read: string,
): WorkspaceState["reading"] {
  const at = asked.findIndex((entry) => entry.read === read)
  if (at <= 0) return pending
  const earlier = new Set(asked.slice(0, at).map((entry) => entry.read))
  return pending.map((entry) =>
    earlier.has(entry.read) && !entry.outrun ? { ...entry, outrun: true } : entry,
  )
}

function readAnswered(
  reading: WorkspaceState["reading"],
  read: string,
): WorkspaceState["reading"] {
  return reading.some((asked) => asked.read === read)
    ? reading.filter((asked) => asked.read !== read)
    : reading
}

export function indexRequested(
  state: WorkspaceState,
  { read }: { read: string },
): WorkspaceState {
  const reading = [...state.reading, { read, heard: [], outrun: false }]
  return state.status === "failed"
    ? { ...state, status: "loading", failure: null, failureStages: null, reading }
    : { ...state, reading }
}

export function indexFailed(
  state: WorkspaceState,
  {
    reason,
    stages,
    read,
  }: { reason: WorkspaceFailureReason; stages?: StageMismatch | null; read: string },
): WorkspaceState {
  const reading = readAnswered(state.reading, read)
  if (state.status === "ready")
    return reading === state.reading ? state : { ...state, reading }
  return {
    ...state,
    status: "failed",
    failure: reason,
    failureStages: reason === "wrong-stage" ? (stages ?? null) : null,
    reading,
  }
}

export function updateReceived(
  state: WorkspaceState,
  { update }: { update: Extract<WorkspaceUpdate, { kind: "session" | "transcript" }> },
): WorkspaceState {
  switch (update.kind) {
    case "session": {
      const heard = summaryHeard(state, update.session)
      const id = update.session.id
      if (heard === state || heard.reading.every((asked) => asked.heard.includes(id)))
        return heard
      return {
        ...heard,
        reading: heard.reading.map((asked) =>
          asked.heard.includes(id) ? asked : { ...asked, heard: [...asked.heard, id] },
        ),
      }
    }
    case "transcript":
      return holdsConversation(state, update.transcript)
        ? withTranscript(state, update.transcript)
        : state
  }
}

export function agentsDescribed(state: WorkspaceState): WorkspaceState {
  return { ...state, describedRevision: state.describedRevision + 1 }
}

export function runtimesListed(
  state: WorkspaceState,
  {
    gatewayId,
    runtimes,
  }: { gatewayId: string; runtimes: HeldRuntimes<AgentRuntimeStatus> },
): WorkspaceState {
  const held = gatewayRuntimes(state, gatewayId)
  const next = holdRuntimes(held, runtimes)
  if (next === held) return state
  return { ...state, runtimes: { ...state.runtimes, [gatewayId]: next } }
}

export function catalogListed(
  state: WorkspaceState,
  { gatewayId, catalog }: { gatewayId: string; catalog: ModelCatalog },
): WorkspaceState {
  if (Object.hasOwn(state.catalogs, gatewayId) && state.catalogs[gatewayId] === catalog)
    return state
  return { ...state, catalogs: { ...state.catalogs, [gatewayId]: catalog } }
}

export function sessionRemoved(
  state: WorkspaceState,
  {
    sessionId,
    revision,
    draftId,
  }: { sessionId: string; revision: number; draftId: string },
): WorkspaceState {
  if (!fromSource({ revision })) return state
  const held = sessionOf(state, sessionId)
  if (held && held.revision > revision) return state
  const marked = { ...state, removed: remembered(state.removed, { sessionId, revision }) }
  return removeSession(marked, sessionId, draftId)
}

export function transcriptLoaded(
  state: WorkspaceState,
  { transcript }: { transcript: Transcript },
): WorkspaceState {
  if (!holdsConversation(state, transcript)) return state
  return withTranscript(state, transcript)
}

export function transcriptFailed(
  state: WorkspaceState,
  { sessionId, reason }: { sessionId: string; reason: WorkspaceFailureReason },
): WorkspaceState {
  if (
    !sessionOf(state, sessionId) ||
    isReadWhereItRuns(state, sessionId) ||
    !shownIds(state).has(sessionId)
  )
    return state
  return {
    ...state,
    transcriptFailures: { ...state.transcriptFailures, [sessionId]: reason },
  }
}

export function transcriptRetried(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const transcriptFailures = without(state.transcriptFailures, sessionId)
  return transcriptFailures === state.transcriptFailures
    ? state
    : { ...state, transcriptFailures }
}

export function sessionHeld(
  state: WorkspaceState,
  { sessionId }: { sessionId: string | null },
): WorkspaceState {
  return state.heldSession === sessionId ? state : { ...state, heldSession: sessionId }
}

function sessionsInPanes(state: WorkspaceState): SessionSummary[] {
  return paneIds(state.panes).flatMap((sessionId) => sessionOf(state, sessionId) ?? [])
}

export function shownSessionIds(state: WorkspaceState): string[] {
  return [...shownIds(state)].filter((sessionId) => isReadable(state, sessionId))
}

export function unreadShown(state: WorkspaceState): string[] {
  return sessionsInPanes(state)
    .filter((session) => session.unread)
    .map((session) => session.id)
}

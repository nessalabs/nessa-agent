import type { AgentRuntimeStatus } from "@nessa/client/internal"
import { holdRuntimes, type HeldRuntimes } from "../../model/agent-runtimes"
import type { ModelCatalog } from "../../../model/model-catalog"
import type { StageMismatch, WorkspaceFailureReason } from "../../model/failure"
import {
  byRecency,
  consistentIndex,
  type ModelRef,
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
import type { Draft } from "../../model/session-lifecycle"
import type { Transcript } from "../../model/transcript"
import type { WorkspaceUpdate } from "../ports"
import {
  channelOf,
  entry,
  gatewayRuntimes,
  listedSessions,
  modelForNextTurn,
  paneIds,
  paneShowingSession,
  rehomeDraft,
  isReadable,
  isReadWhereItRuns,
  sessionOf,
  setOwn,
  shownIds,
  withPanes,
  without,
  withSessions,
  withTranscript,
  type WorkspaceState,
} from "../workspace-state"
import { baseFiled } from "./chat-base"
import { chatUnlisted, draftFateUnknown } from "./kept-drafts"
import { createDraft } from "./panes"

function holdsConversation(state: WorkspaceState, transcript: Transcript): boolean {
  if (!isReadable(state, transcript.sessionId) || !fromSource(transcript)) return false
  const held = entry(state.transcripts, transcript.sessionId)
  if (held) return supersedes(transcript, held)
  const remembered = entry(state.conversationRevisions, transcript.sessionId)
  return remembered === undefined || transcript.revision >= remembered
}

function appendHeard(
  reading: WorkspaceState["reading"],
  ids: readonly string[],
): WorkspaceState["reading"] {
  if (ids.length === 1) {
    const id = ids[0]
    if (reading.every((asked) => asked.heard.includes(id))) return reading
    return reading.map((asked) =>
      asked.heard.includes(id) ? asked : { ...asked, heard: [...asked.heard, id] },
    )
  }
  let changed = false
  const next = reading.map((asked) => {
    const seen = new Set(asked.heard)
    const added: string[] = []
    for (const id of ids) {
      if (seen.has(id)) continue
      seen.add(id)
      added.push(id)
    }
    if (added.length === 0) return asked
    changed = true
    return { ...asked, heard: [...asked.heard, ...added] }
  })
  return changed ? next : reading
}

function summariesHeard(
  state: WorkspaceState,
  heardList: readonly SessionSummary[],
  trackReading: boolean,
): WorkspaceState {
  if (heardList.length === 0) return state
  const roots = rootsOf(state.channels)
  let removedMap: Map<string, number> | null = null
  if (state.removed.length > 0 && heardList.length > 1) {
    removedMap = new Map()
    for (const removal of state.removed) {
      if (!removedMap.has(removal.sessionId))
        removedMap.set(removal.sessionId, removal.revision)
    }
  }
  let removed: WorkspaceState["removed"] = state.removed
  let removedChanged = false
  let nextDrafts: Record<string, Draft> | null = null
  let nextChosenModels: Record<string, ModelRef> | null = null
  let nextTranscriptFailures: Record<string, WorkspaceFailureReason> | null = null
  let nextTranscripts: Record<string, Transcript> | null = null
  const recordHeard = trackReading && state.reading.length > 0
  const heardIds: string[] = []
  const acceptedById = new Map<string, SessionSummary>()
  const placed: SessionSummary[] = []

  for (const heard of heardList) {
    const session = rooted(heard, roots)
    if (!fromSource(session)) continue
    const removedRevision =
      removedMap !== null ? removedMap.get(session.id) : removedAt(removed, session.id)
    if (removedRevision !== undefined && removedRevision >= session.revision) continue
    const held = acceptedById.get(session.id) ?? sessionOf(state, session.id)
    if (!supersedes(session, held)) continue

    if (held && held.gatewayId !== session.gatewayId) {
      const failures = nextTranscriptFailures ?? state.transcriptFailures
      if (Object.hasOwn(failures, held.id)) {
        nextTranscriptFailures ??= { ...state.transcriptFailures }
        delete nextTranscriptFailures[held.id]
      }
      const transcripts = nextTranscripts ?? state.transcripts
      if (Object.hasOwn(transcripts, held.id)) {
        const snapshot =
          placed.length > 0 && state.content === "agents"
            ? withSessions(state, placed)
            : state
        if (!shownIds(snapshot).has(held.id)) {
          nextTranscripts ??= { ...state.transcripts }
          delete nextTranscripts[held.id]
        }
      }
    }

    if (removedMap !== null) {
      if (removedMap.delete(session.id)) removedChanged = true
    } else {
      const nextRemoved = forgotten(removed, session.id)
      if (nextRemoved !== removed) {
        removed = nextRemoved
        removedChanged = true
      }
    }

    const drafts = nextDrafts ?? state.drafts
    if (Object.hasOwn(drafts, session.id)) {
      nextDrafts ??= { ...state.drafts }
      delete nextDrafts[session.id]
    }

    const chosenModels = nextChosenModels ?? state.chosenModels
    if (Object.hasOwn(chosenModels, session.id)) {
      nextChosenModels ??= { ...state.chosenModels }
      delete nextChosenModels[session.id]
    }

    acceptedById.set(session.id, session)
    placed.push(session)
    if (recordHeard) heardIds.push(heard.id)
  }

  if (placed.length === 0) return state

  const finalRemoved =
    removedMap !== null && removedChanged
      ? state.removed.filter((removal) => removedMap.has(removal.sessionId))
      : removed

  const nextReading =
    recordHeard && heardIds.length > 0
      ? appendHeard(state.reading, heardIds)
      : state.reading

  const prepared: WorkspaceState =
    removedChanged ||
    nextDrafts !== null ||
    nextChosenModels !== null ||
    nextTranscriptFailures !== null ||
    nextTranscripts !== null ||
    nextReading !== state.reading
      ? {
          ...state,
          ...(removedChanged ? { removed: finalRemoved } : {}),
          ...(nextDrafts !== null ? { drafts: nextDrafts } : {}),
          ...(nextChosenModels !== null ? { chosenModels: nextChosenModels } : {}),
          ...(nextTranscriptFailures !== null
            ? { transcriptFailures: nextTranscriptFailures }
            : {}),
          ...(nextTranscripts !== null ? { transcripts: nextTranscripts } : {}),
          ...(nextReading !== state.reading ? { reading: nextReading } : {}),
        }
      : state

  return withSessions(prepared, placed)
}

function removeSession(
  state: WorkspaceState,
  sessionId: string,
  draftId: string,
): WorkspaceState {
  const session = sessionOf(state, sessionId)
  if (!session) return draftFateUnknown(state, sessionId)
  const removed = chatUnlisted(state, sessionId)
  const panes = state.panes
  const showing = panes && paneShowingSession(panes, sessionId)
  if (!panes || !showing) return removed
  if (paneCount(panes) > 1) return withPanes(removed, removePane(panes, showing.key))
  const restarted = createDraft(removed, {
    draftId,
    channelId: channelOf(removed, session.channelId)?.id,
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
  const heard = summariesHeard(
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
    inChannel,
    false,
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
  let sessions: Record<string, SessionSummary> | null = null
  let baseChoices = state.baseChoices
  for (const session of Object.values(state.sessions)) {
    const filed = rooted(session, roots)
    if (filed !== session) {
      sessions ??= { ...state.sessions }
      setOwn(sessions, session.id, filed)
      baseChoices = baseFiled(baseChoices, session, filed)
    }
  }
  return sessions === null ? state : { ...state, sessions, baseChoices }
}

function withAsks(state: WorkspaceState): WorkspaceState {
  return withSessions(state, listedSessions(state))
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

export function updatesReceived(
  state: WorkspaceState,
  { sessions }: { sessions: readonly SessionSummary[] },
): WorkspaceState {
  return summariesHeard(state, sessions, true)
}

export function updateReceived(
  state: WorkspaceState,
  { update }: { update: Extract<WorkspaceUpdate, { kind: "session" | "transcript" }> },
): WorkspaceState {
  switch (update.kind) {
    case "session":
      return summariesHeard(state, [update.session], true)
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

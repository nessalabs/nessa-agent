import type { AgentRuntimeStatus } from "@nessa/client/internal"
import { holdRuntimes, type HeldRuntimes } from "../../model/agent-runtimes"
/**
 * What the source says: the index, its updates, and the conversations
 * read for the panes that show them. Every one is a replacement with a
 * revision, and the newer revision wins whichever arrived first — an update
 * that overtook a read, a read answered late, an index read while
 * updates were already flowing (`model/revision.ts`).
 */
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
import { listedNow, type ChatPlace } from "../../model/chat-place"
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
  rehomeSession,
  sessionOf,
  shownIds,
  withPanes,
  without,
  withSession,
  withTranscript,
  type WorkspaceState,
} from "../workspace-state"
import { createDraft } from "./panes"

/** Whether the session was removed at or after this revision of it: it stays out. */
function removedSince(state: WorkspaceState, session: SessionSummary): boolean {
  const at = removedAt(state.removed, session.id)
  return at !== undefined && at >= session.revision
}

/**
 * Whether a conversation from the source is one to hold: the source has
 * spoken of its session in a summary, and it is newer than the one held. One
 * rule for an update and for a read's answer, so a conversation never
 * outlives its session, and the newest heard always wins — a session's
 * summary is the one sign that the source has begun it: a conversation that
 * arrives first is read again once the summary does, while a pane shows the
 * session or when one first does (`effects.ts`).
 *
 * Content let go keeps its revision (`conversationRevisions`). A read at
 * that revision or a newer one is accepted; an older one is not. Whether
 * the body stays is retention's decision (`withTranscript`): a session on
 * screen keeps it, and so do the recent unshown ones. Content still held
 * at that revision stays as it is. Summaries are not part of this
 * exception (`supersedes`).
 */
function holdsConversation(state: WorkspaceState, transcript: Transcript): boolean {
  const session = sessionOf(state, transcript.sessionId)
  if (session === undefined || !knownToSource(session) || !fromSource(transcript))
    return false
  const held = entry(state.transcripts, transcript.sessionId)
  if (held) return supersedes(transcript, held)
  const remembered = entry(state.conversationRevisions, transcript.sessionId)
  return remembered === undefined || transcript.revision >= remembered
}

/**
 * A summary from the source, by whichever path it came — the index
 * read or the stream — listed when it is newer than the one held and not
 * outranked by a removal. Listed again after its removal, the removal is
 * history. Once listed, its model comes from the source; draft choices do not
 * override the model of an established conversation (`sessions.test.ts`).
 */
function summaryHeard(state: WorkspaceState, heard: SessionSummary): WorkspaceState {
  // Filed under its project here, by the channels the window holds, not by
  // the source: a summary heard before its twin was known is filed again
  // when the index says (`indexLoaded`), with no new revision needed.
  const session = rooted(heard, rootsOf(state.channels))
  if (!fromSource(session) || removedSince(state, session)) return state
  if (!supersedes(session, sessionOf(state, session.id))) return state
  return withSession(
    {
      ...state,
      removed: forgotten(state.removed, session.id),
      drafts: without(state.drafts, session.id),
      chosenModels: without(state.chosenModels, session.id),
    },
    session,
  )
}

/**
 * Takes a session out of the lists, with everything the window held of it —
 * listed again, it is read afresh. A pane showing it closes; the last pane
 * turns into a new session's home under `draftId` when one can start; with
 * no valid home, it clears. No pane is left showing a session that is gone.
 */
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
  // Nobody asked for a new session here: what the person was looking at stays.
  return { ...next, view: state.view }
}

/**
 * The index has arrived — the source's whole list, and the resync for
 * whatever the stream lost. The first time, the workspace opens on the
 * first channel, showing its newest session — or, with no sessions anywhere,
 * a new session's home under `draftId`. A session already held from an
 * update newer than this read is kept, and one removed since stays out.
 *
 * A session the source spoke of that the index does not list, or lists
 * in a channel it does not list, is gone: it is taken out as any removal is,
 * at the revision held, unless the stream brought it since this read
 * (`read`) was asked — the read may be the older of the two. What the
 * stream brought before this read was asked, even while another read was
 * on its way, this read is the newer word on. A session the source has not
 * spoken of yet (revision 0) is the window's own, and stays.
 *
 * Answers may come in any order. One whose read was outrun — a read asked
 * after it answered first — is older than what the window holds, and is let
 * go unread: applied, it would take out a session the newer answer listed.
 */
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
  // One owner of what an index may say (`consistentIndex`): what contradicts
  // the rest of it is left out, so a session is listed only where it shows.
  const index = consistentIndex(given).index
  const inChannel = index.sessions
  const listed = new Set(inChannel.map((session) => session.id))
  const kept = new Set(asked?.heard ?? [])
  const heard = inChannel.reduce(
    summaryHeard,
    draftsFollowHome(
      refiled({
        ...movedWithTheirChats(state, index.listedAs ?? {}),
        sections: index.sections,
        channels: index.channels,
        chatPlaces: byChat(index.chatPlaces ?? []),
        listedAs: index.listedAs ?? {},
      }),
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

/**
 * Every held session in a channel that is now some project's twin, filed
 * under that project. Where a session is filed is the channels' word, not a
 * replacement of the summary, so its revision stays.
 */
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

function movedWithTheirChats(
  state: WorkspaceState,
  listedAs: Readonly<Record<string, string>>,
): WorkspaceState {
  const isPinMoved = state.outputPins.some(
    ({ sessionId }) => listedNow(listedAs, sessionId) !== sessionId,
  )
  const pinned = isPinMoved
    ? state.outputPins.map((pin) => ({
        ...pin,
        sessionId: listedNow(listedAs, pin.sessionId),
      }))
    : state.outputPins
  return Object.keys(state.sessions).reduce(
    (current, id) => rehomeSession(current, id, listedNow(listedAs, id)),
    isPinMoved ? { ...state, outputPins: pinned } : state,
  )
}

function byChat(places: readonly ChatPlace[]): Readonly<Record<string, ChatPlace>> {
  return Object.fromEntries(places.map((place) => [place.sessionId, place]))
}

export function chatPlacesHeard(
  state: WorkspaceState,
  {
    places,
    listedAs,
  }: {
    places: readonly ChatPlace[]
    listedAs: Readonly<Record<string, string>>
  },
): WorkspaceState {
  return {
    ...movedWithTheirChats(state, listedAs),
    chatPlaces: byChat(places),
    listedAs,
  }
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

/** Every read still on its way that was asked before `read`: outrun by its answer. */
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

/** The read `read` answered, or failed: what the stream brought since it was asked goes with it. */
function readAnswered(
  reading: WorkspaceState["reading"],
  read: string,
): WorkspaceState["reading"] {
  return reading.some((asked) => asked.read === read)
    ? reading.filter((asked) => asked.read !== read)
    : reading
}

/**
 * The index is being read, as `read`: after a failure, nothing to say until
 * it answers; and until it does, what the stream brings is noted against
 * it, so the read does not take out a session it may predate.
 */
export function indexRequested(
  state: WorkspaceState,
  { read }: { read: string },
): WorkspaceState {
  const reading = [...state.reading, { read, heard: [], outrun: false }]
  return state.status === "failed"
    ? { ...state, status: "loading", failure: null, failureStages: null, reading }
    : { ...state, reading }
}

/** The index could not be read. A workspace already open stays open. */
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

/**
 * An update from the source, applied when it is newer than what is held. A
 * summary brought while the index is being read is noted against every read
 * on its way, so none of them can take the session out.
 */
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

/**
 * The source removed a session, at this revision of its summary (the port
 * counts a removal with the summary, not the conversation). The pane showing
 * it closes; the last pane starts over as a new session's home under
 * `draftId` when one can start. A removal older than the summary held says nothing about it
 * now; one of a session not held is remembered, in case an older read lists
 * it.
 */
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

/**
 * A session's conversation, read because a pane shows it. Kept when it is
 * the one to hold; a read that is not replaces nothing, including a failure
 * already shown. An accepted read clears that failure (`withTranscript`).
 */
export function transcriptLoaded(
  state: WorkspaceState,
  { transcript }: { transcript: Transcript },
): WorkspaceState {
  if (!sessionOf(state, transcript.sessionId) || !holdsConversation(state, transcript))
    return state
  return withTranscript(state, transcript)
}

/**
 * A conversation on screen could not be read; the pane, or the overview's
 * row, says why, and it is not read again until someone asks
 * (`transcriptRetried`) or it is shown afresh.
 */
export function transcriptFailed(
  state: WorkspaceState,
  { sessionId, reason }: { sessionId: string; reason: WorkspaceFailureReason },
): WorkspaceState {
  // A read that failed after a conversation arrived another way, or once
  // nothing on screen shows the session, changes nothing: shown again, it is
  // read afresh.
  if (
    !sessionOf(state, sessionId) ||
    entry(state.transcripts, sessionId) ||
    !shownIds(state).has(sessionId)
  )
    return state
  return {
    ...state,
    transcriptFailures: { ...state.transcriptFailures, [sessionId]: reason },
  }
}

/** Asks for a conversation that could not be read to be read again. */
export function transcriptRetried(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const transcriptFailures = without(state.transcriptFailures, sessionId)
  return transcriptFailures === state.transcriptFailures
    ? state
    : { ...state, transcriptFailures }
}

/**
 * Something began using `sessionId` off screen, or with null stopped: a
 * voice call talks to it. Its conversation is then read and kept as a shown
 * one is (`shownIds`). The same state when nothing changes.
 */
export function sessionHeld(
  state: WorkspaceState,
  { sessionId }: { sessionId: string | null },
): WorkspaceState {
  return state.heldSession === sessionId ? state : { ...state, heldSession: sessionId }
}

/** The sessions shown in a pane that are listed, in pane order. */
function sessionsInPanes(state: WorkspaceState): SessionSummary[] {
  return paneIds(state.panes).flatMap((sessionId) => sessionOf(state, sessionId) ?? [])
}

/**
 * The sessions on screen — in a pane, in the open overview, or asked about
 * by the session list's cards, each bounded (`shownIds`) — whose conversations are the source's to give: listed, and
 * spoken of by the source — a session whose first message is still on its
 * way has nothing to read yet. What the window reads, and reads again on a
 * resync (`effects.ts`).
 */
export function shownSessionIds(state: WorkspaceState): string[] {
  return [...shownIds(state)].filter((sessionId) => {
    const session = sessionOf(state, sessionId)
    return session !== undefined && knownToSource(session)
  })
}

/**
 * The sessions shown in a pane and still marked unread: showing one is
 * reading it, whoever opened it and however (`effects.ts` tells the source).
 */
export function unreadShown(state: WorkspaceState): string[] {
  // A pane only: a peek in the overview is not reading the session.
  return sessionsInPanes(state)
    .filter((session) => session.unread)
    .map((session) => session.id)
}

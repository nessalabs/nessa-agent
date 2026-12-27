/**
 * Reads of the workspace for the views, each as narrow as the view that uses
 * it: a pane reads its own placement and session, a row reads its own
 * session, a channel reads its own activity. Derived lists are memoised on
 * the parts of state they come from, so a streamed word — which replaces one
 * transcript — changes no selector but that transcript's.
 *
 * No view selects the workspace as a whole; that would render the whole
 * window for every change.
 */
import { cardOpenOn, workspaceKeysSuspended } from "../../model/chat-details"
import { waitingDecisions } from "../../model/waiting-decisions"
import type { DraftImage } from "../../model/draft-images"
import type { QuotedSelection } from "../../model/quoted-selections"
import { canChange, formHeld, waitingOn } from "../../application/usecases/sharing"
import { createSelector } from "@reduxjs/toolkit"
import { belongsToActiveWorkspace } from "../../model/active-workspace"
import { LOCAL_GATEWAY_ID, readsFrom } from "../../model/gateway-id"
import { knownToSource } from "../../model/revision"
import { placeOfChat, type ChatPlace } from "../../model/chat-place"
import {
  handoverOf,
  mayHandOff,
  takesMessages,
  type Handover,
} from "../../model/handover"
import type { CloudKind } from "../../model/cloud-box"
import {
  type Channel,
  type ModelRef,
  type SessionSummary,
} from "../../model/workspace-index"
import {
  focusedPane,
  layoutShape,
  paneByKey,
  paneCount,
  type PaneKey,
} from "../../../split-panes/model/pane-layout"
import {
  branchSessions,
  channelActivity,
  groupByStatus,
  inView,
  matchesSearch,
  statusCounts,
  type ChannelActivity,
  type SessionView,
} from "../../model/session-groups"
import type { WorkspaceFailureReason } from "../../model/failure"
import type { AccessChoice, AccessMode } from "../../model/access"
import { accessOf } from "../../application/usecases/access"
import {
  agentsGlance,
  type AgentsGlance,
  type AgentsGroup,
  type Held,
} from "../../model/overview/agents-glance"
import type { AgentsFilter } from "../../model/overview/filter"
import type { Draft } from "../../model/session-lifecycle"
import {
  effectiveTerminalStatus,
  isOverviewTerminalAgent,
  type TerminalEntry,
} from "../../model/terminal"
import { atWork, type TurnMessage, type Transcript } from "../../model/transcript"
import {
  channelOf,
  canChooseModel,
  drawnColumns,
  entry,
  gatewayRuntimes,
  modelForNextTurn,
  sessionModels,
  modelsWhere,
  focusedChannel,
  paneIds,
  sessionIn,
  sessionOf,
  paneShowingItem,
  windowWidget,
  contentKind,
  isChatMoving,
  isDefaultChannel,
  answerOf,
  type Answer,
  type ContentKind,
  type Chrome,
  type ComposerDraft,
  type SessionListing,
  type WorkspaceState,
  chatNamed,
  chatGateway,
} from "../../application/workspace-state"
import { canClosePane } from "../../application/usecases/panes"
import { paneItemKey, paneItemOf, terminalItem, widgetItem } from "../../model/pane-item"
import { sameWidget, type WidgetRef } from "../../../widgets/model/widget-ref"

type Root = { workspace: WorkspaceState }

export const selectFailure = (state: Root) => state.workspace.failure
export const selectFailureStages = (state: Root) => state.workspace.failureStages
export const selectGatewaysById = (state: Root) => state.workspace.gateways
export const selectGatewayRuntimes = (state: Root, gatewayId: string) =>
  gatewayRuntimes(state.workspace, gatewayId)
export const selectGateways = createSelector([selectGatewaysById], (gateways) =>
  Object.values(gateways),
)
export const selectReadableGateways = createSelector([selectGateways], (gateways) => [
  LOCAL_GATEWAY_ID,
  ...gateways
    .filter((gateway) => gateway.gatewayId !== LOCAL_GATEWAY_ID && readsFrom(gateway))
    .map((gateway) => gateway.gatewayId),
])
export const selectAwayGateways = createSelector([selectGateways], (gateways) =>
  gateways.filter((gateway) => !readsFrom(gateway)).map(({ gatewayId }) => gatewayId),
)
export const selectGateway = (state: Root, gatewayId: string) =>
  entry(state.workspace.gateways, gatewayId)
export const selectActiveGatewayId = (state: Root) => state.workspace.activeGatewayId
export const selectOrganizationGatewayIds = createSelector(
  [(state: Root) => state.workspace.organizationGatewayIds],
  (ids): ReadonlySet<string> => new Set(ids),
)
const selectKnownGatewayIds = createSelector(
  [selectGatewaysById],
  (gateways): ReadonlySet<string> | undefined => {
    const ids = Object.keys(gateways)
    return ids.length > 0 ? new Set(ids) : undefined
  },
)
export const selectChrome = (state: Root): Chrome => state.workspace.chrome
export const selectChatNamed = createSelector(
  [selectGatewaysById, (state: Root) => state.workspace.chatPlaces],
  (gateways, chatPlaces) => (id: string) => chatNamed({ gateways, chatPlaces }, id),
)
export const selectOpensChat = (state: Root, gatewayId: string, sessionId: string) =>
  !selectAwayGateways(state).includes(gatewayId) ||
  selectSession(state, chatNamed(state.workspace, sessionId)) !== undefined
/** Whether the sidebar is drawn: the person's choice, unless the window folded it for room. */
export const selectSidebarOpen = (state: Root) =>
  drawnColumns(state.workspace.chrome).sidebar
/** Whether the session list is drawn, as `selectSidebarOpen` says of the sidebar. */
export const selectSessionListOpen = (state: Root) =>
  drawnColumns(state.workspace.chrome).sessionList
/** Whether the person has the session list open, drawn or folded for room: Settings shows their choice. */
export const selectSessionListChosen = (state: Root) =>
  state.workspace.chrome.sessionList.open
/** How many columns of panes there are; the side columns are fitted around them. */
export const selectColumnCount = (state: Root) =>
  state.workspace.panes?.columns.length ?? 1
/** Which pane is where, ignoring sizes: motion's shape, painted with the boxes. */
export const selectPaneShape = (state: Root): string => {
  const layout = state.workspace.panes
  return layout ? layoutShape(layout) : ""
}
export const selectView = (state: Root): SessionView => state.workspace.view
/** Whether the Agents overview fills the content region. */
export const selectOverviewOpen = (state: Root) =>
  contentKind(state.workspace.content) === "agents"
/** What fills the content region, by kind (`contentKind`): the page's `data-content`. */
export const selectContentKind = (state: Root): ContentKind =>
  contentKind(state.workspace.content)
/** The widget the window shows over the panes, if it shows one. */
export const selectWindowWidget = (state: Root): WidgetRef | null =>
  windowWidget(state.workspace.content)
/** The session the overview's peek shows, as chosen in its list. */
export const selectOverviewSelected = (state: Root) => state.workspace.overview.selected
/** What the overview lists. */
export const selectOverviewFilter = (state: Root): AgentsFilter =>
  state.workspace.overview.filter
/** The group the overview shows alone, or `null` for every group. */
export const selectOverviewGroup = (state: Root): AgentsGroup | null =>
  state.workspace.overview.group
/** Whether the workspace has read its index and can list sessions. */
export const selectReady = (state: Root) => state.workspace.status === "ready"
/** Whether a session can be shared from this window. */
export const selectShareable = (state: Root) => state.workspace.shareable
/** The share dialog, while it is open; its own slice of state, nothing else. */
export const selectShareDialog = (state: Root) => state.workspace.share
/** Whether channels can be made from this window, and their paths picked. */
export const selectChannelMaking = (state: Root) => state.workspace.channelMaking
/** The "New channel" flow, while it is open. */
export const selectChannelCreation = (state: Root) => state.workspace.channelCreation

/** What is typed into a session's title while it is being renamed, or `null`. */
export const selectRenameDraft = (state: Root, sessionId: string) =>
  state.workspace.renaming?.sessionId === sessionId
    ? state.workspace.renaming.draft
    : null

/** The session whose deletion is being asked, or `null` (it ends with its session). */
export const selectDeleteAsked = (state: Root) => state.workspace.deleteAsked
/** Whether the share dialog's list and form are held: the one rule for it (`formHeld`, D10). */
export const selectShareHeld = (state: Root) => formHeld(state.workspace)
/** Whether the open share dialog could begin a change now (`canChange`, D6). */
export const selectShareCanChange = (state: Root) => {
  const dialog = state.workspace.share
  return dialog !== null && canChange(state.workspace, dialog.opening)
}
/** The change the share dialog waits on, this session's or another's (`waitingOn`, D6). */
export const selectShareWaitingOn = (state: Root) => waitingOn(state.workspace)
export const selectPanes = (state: Root) => state.workspace.panes
export const selectSections = createSelector(
  [
    (state: Root) => state.workspace.sections,
    selectActiveGatewayId,
    selectOrganizationGatewayIds,
    selectKnownGatewayIds,
  ],
  (sections, activeGatewayId, orgIds, knownGatewayIds) =>
    sections.filter((section) =>
      belongsToActiveWorkspace(
        section.gatewayId,
        activeGatewayId,
        orgIds,
        knownGatewayIds,
      ),
    ),
)
export const selectChannels = createSelector(
  [
    (state: Root) => state.workspace.channels,
    selectActiveGatewayId,
    selectOrganizationGatewayIds,
    selectKnownGatewayIds,
  ],
  (channels, activeGatewayId, orgIds, knownGatewayIds) =>
    channels.filter((channel) =>
      belongsToActiveWorkspace(
        channel.gatewayId,
        activeGatewayId,
        orgIds,
        knownGatewayIds,
      ),
    ),
)
export const selectProjects = createSelector([selectChannels], (channels) =>
  channels.filter((channel) => !isDefaultChannel(channel.id)),
)
const selectSessions = (state: Root) => state.workspace.sessions

export const selectChatPlace = (state: Root, sessionId: string): ChatPlace | undefined =>
  placeOfChat(state.workspace.chatPlaces, sessionId)

export const selectHandover = (state: Root, sessionId: string): Handover | undefined =>
  handoverOf(state.workspace.handover.chats, sessionId)

export const selectHasChatSign = (state: Root, sessionId: string): boolean =>
  selectHandover(state, sessionId) !== undefined || selectRunsInTheCloud(state, sessionId)

export const selectHandoverSaid = (state: Root, sessionId: string): string | undefined =>
  entry(state.workspace.handover.said, sessionId)

export const selectHandoverDesk = (state: Root) => state.workspace.handover

export const selectTakesMessages = (state: Root, sessionId: string): boolean =>
  takesMessages(selectHandover(state, sessionId))

export const selectIsOpenHere = (state: Root, sessionId: string): boolean =>
  selectSession(state, sessionId) !== undefined && selectTakesMessages(state, sessionId)

export const selectMayHandOff = (state: Root, sessionId: string): boolean => {
  const session = selectSession(state, sessionId)
  return (
    session !== undefined &&
    mayHandOff({
      isSignedIn: state.workspace.handover.asks.isSignedIn,
      isOwnHere:
        knownToSource(session) &&
        session.access === undefined &&
        chatGateway(state.workspace, sessionId) === LOCAL_GATEWAY_ID,
      isInProject: !isDefaultChannel(session.channelId),
      isMoving:
        isChatMoving(state.workspace, sessionId) ||
        entry(state.workspace.chatMoves, sessionId)?.phase === "moving",
      place: selectChatPlace(state, sessionId),
      handover: selectHandover(state, sessionId),
    })
  )
}

export const selectMovesAway = (state: Root, sessionId: string): boolean => {
  const session = selectSession(state, sessionId)
  if (!state.workspace.chatsMove || !session || session.access !== undefined) return false
  if (selectHandover(state, sessionId)) return false
  return (
    selectChatPlace(state, sessionId) !== undefined ||
    chatGateway(state.workspace, sessionId) === LOCAL_GATEWAY_ID
  )
}

export const selectChatMoving = (state: Root, sessionId: string): boolean => {
  return isChatMoving(state.workspace, sessionId)
}

const cloudItIsListedOn = (state: Root, sessionId: string): CloudKind | undefined =>
  entry(state.workspace.gateways, chatGateway(state.workspace, sessionId))?.cloudBox
    ?.cloud

export const selectCloudOf = (state: Root, sessionId: string): CloudKind | undefined => {
  const boxId = selectChatPlace(state, sessionId)?.boxId
  const box = Object.values(state.workspace.gateways).find(
    ({ cloudBox }) => cloudBox !== undefined && cloudBox.boxId === boxId,
  )
  return box?.cloudBox?.cloud ?? cloudItIsListedOn(state, sessionId)
}

export const selectRunsInTheCloud = (state: Root, sessionId: string): boolean => {
  const place = selectChatPlace(state, sessionId)
  return place
    ? place.work === "there" || place.work === "returning"
    : cloudItIsListedOn(state, sessionId) !== undefined
}

export const selectSession = (
  state: Root,
  sessionId: string,
): SessionSummary | undefined => sessionOf(state.workspace, sessionId)

/**
 * Whether the workspace lists `sessionId`. Unread until the index is read
 * (`status === "ready"`), including while that read failed; then listed or
 * absent. The subagents plugin answers missing only for absent.
 */
export function selectSessionListing(state: Root, sessionId: string): SessionListing {
  if (state.workspace.status !== "ready") return "unread"
  return entry(state.workspace.sessions, sessionId) ? "listed" : "absent"
}
export const selectDraft = (state: Root, sessionId: string): Draft | undefined =>
  entry(state.workspace.drafts, sessionId)
export const selectTranscript = (
  state: Root,
  sessionId: string,
): Transcript | undefined => entry(state.workspace.transcripts, sessionId)
export const selectTurnAsked = (state: Root, sessionId: string) =>
  state.workspace.turnAsked?.sessionId === sessionId ? state.workspace.turnAsked : null

const nothingSent: readonly TurnMessage[] = []

/** What the person sent to a session that its conversation does not hold yet. */
export const selectOutbox = (state: Root, sessionId: string): readonly TurnMessage[] =>
  entry(state.workspace.outbox, sessionId) ?? nothingSent

/** What is typed in a session's composer and not sent. */
export const selectComposerDraft = (
  state: Root,
  sessionId: string,
): ComposerDraft | undefined => entry(state.workspace.composerText, sessionId)

const noImages: readonly DraftImage[] = []

/** The images put on a session's next message and not sent. */
export const selectComposerImages = (
  state: Root,
  sessionId: string,
): readonly DraftImage[] => entry(state.workspace.composerImages, sessionId) ?? noImages

const noQuotes: readonly QuotedSelection[] = []

export const selectComposerQuotes = (
  state: Root,
  sessionId: string,
): readonly QuotedSelection[] =>
  entry(state.workspace.composerQuotes, sessionId) ?? noQuotes

/** The model a session's next message is sent with: chosen in its composer, else its own. */
export const selectNextModel = (state: Root, sessionId: string): ModelRef | undefined =>
  modelForNextTurn(state.workspace, sessionId)

export const selectSessionModels = (state: Root, sessionId: string) =>
  sessionModels(state.workspace, sessionId)

/** Whether a session's agent is at work on a turn its composer can stop (`atWork`). */
export const selectAtWork = (state: Root, sessionId: string): boolean =>
  atWork(selectTranscript(state, sessionId))

export const selectCanChooseModel = (state: Root, sessionId: string): boolean =>
  canChooseModel(state.workspace, sessionId)

/** The access a session's shield shows (`model/access.ts`): the choice while it is newer, else the source's. */
export const selectAccess = (state: Root, sessionId: string): AccessMode =>
  accessOf(state.workspace, sessionId).mode

/**
 * The choice of access the composer has something to say about, as held: one
 * pending until the agent stops, or one the source refused. Absent otherwise.
 */
export const selectAccessNotice = (
  state: Root,
  sessionId: string,
): AccessChoice | undefined => {
  const choice = accessOf(state.workspace, sessionId).choice
  return choice?.state === "pending" || choice?.state === "refused" ? choice : undefined
}

export const selectConfirmedAsk = (state: Root, sessionId: string): boolean =>
  entry(state.workspace.confirmedAsk, sessionId) === true &&
  selectAccess(state, sessionId) === "ask" &&
  entry(state.workspace.transcripts, sessionId)?.access?.mode === "ask"

/** Whether a message the person sent to a session is still on its way. */
export const selectSending = (state: Root, sessionId: string): boolean =>
  selectOutbox(state, sessionId).some((message) => message.delivery?.state === "sending")

/** The person's answer to a session's approval, while it is on its way or after it failed. */
export const selectAnswer = (
  state: Root,
  sessionId: string,
  approvalId: string,
): Answer | undefined => answerOf(state.workspace, sessionId, approvalId)

export const selectTranscriptFailure = (
  state: Root,
  sessionId: string,
): WorkspaceFailureReason | undefined =>
  entry(state.workspace.transcriptFailures, sessionId)
export const selectChannel = (state: Root, channelId: string): Channel | undefined =>
  channelOf(state.workspace, channelId)

const listed = createSelector(
  [
    selectSessions,
    selectActiveGatewayId,
    selectOrganizationGatewayIds,
    selectKnownGatewayIds,
  ],
  (sessions, activeGatewayId, orgIds, knownGatewayIds) =>
    Object.values(sessions).filter((session) =>
      belongsToActiveWorkspace(
        session.gatewayId,
        activeGatewayId,
        orgIds,
        knownGatewayIds,
      ),
    ),
)

/** Every decision waiting on the person, across chats: the Decisions view's queue. */
export const selectWaitingDecisions = createSelector([listed], waitingDecisions)

export const selectWaitingDecisionCount = (
  state: Parameters<typeof selectWaitingDecisions>[0],
) => selectWaitingDecisions(state).length

const channelIdsBySection = createSelector([selectChannels], (channels) => {
  const bySection = new Map<string, string[]>()
  for (const channel of channels) {
    const ids = bySection.get(channel.sectionId)
    if (ids) ids.push(channel.id)
    else bySection.set(channel.sectionId, [channel.id])
  }
  return bySection
})

const noIds: readonly string[] = []

/** A section's channels, as ids, in the index's order. */
export const selectChannelIdsIn = (state: Root, sectionId: string): readonly string[] =>
  channelIdsBySection(state).get(sectionId) ?? noIds

/** The channel of the session in the focused pane. */
export const selectFocusedChannel = (state: Root): string | undefined =>
  focusedChannel(state.workspace)

export const selectPaneCount = (state: Root) =>
  state.workspace.panes ? paneCount(state.workspace.panes) : 0

export const selectFocusedPaneKey = (state: Root): PaneKey | null =>
  state.workspace.panes ? focusedPane(state.workspace.panes).key : null

/**
 * The chat in front: the focused pane's item. It changes only when what the
 * workspace shows in front does.
 */
export const selectInFront = (state: Root): string =>
  state.workspace.panes ? focusedPane(state.workspace.panes).item : ""

/** The session in the focused pane; none while it shows a widget. */
export const selectFocusedSessionId = (state: Root): string | null => {
  const panes = state.workspace.panes
  return (panes && sessionIn(focusedPane(panes))) ?? null
}

const listedTerminals = createSelector(
  [
    (state: Root) => state.workspace.terminals,
    selectActiveGatewayId,
    selectOrganizationGatewayIds,
    selectKnownGatewayIds,
  ],
  (terminals, activeGatewayId, orgIds, knownGatewayIds) =>
    Object.values(terminals).filter((terminal) =>
      belongsToActiveWorkspace(
        terminal.gatewayId,
        activeGatewayId,
        orgIds,
        knownGatewayIds,
      ),
    ),
)

const shellsByChannel = createSelector([listedTerminals], (terminals) => {
  const byChannel = new Map<string, TerminalEntry[]>()
  for (const terminal of terminals) {
    if (terminal.kind !== "shell") continue
    const list = byChannel.get(terminal.channelId)
    if (list) list.push(terminal)
    else byChannel.set(terminal.channelId, [terminal])
  }
  for (const list of byChannel.values()) {
    list.sort((a, b) => b.startedAtMs - a.startedAtMs)
  }
  return byChannel
})

const shellIdsByChannel = createSelector([shellsByChannel], (byChannel) => {
  const ids = new Map<string, readonly string[]>()
  for (const [channelId, list] of byChannel) {
    ids.set(
      channelId,
      list.map((terminal) => terminal.id),
    )
  }
  return ids
})

const noShells: readonly TerminalEntry[] = []

/** The ids of a channel's shells, newest first, as its session list shows them. */
export const selectChannelShells = (state: Root, channelId: string): readonly string[] =>
  shellIdsByChannel(state).get(channelId) ?? noIds

/** Whether a pane shows the terminal, and whether it is the focused pane. */
export const selectTerminalShown = (
  state: Root,
  terminalId: string,
): "focused" | "open" | null => {
  const panes = state.workspace.panes
  const pane = panes ? paneShowingItem(panes, terminalItem(terminalId)) : undefined
  if (!pane || !panes) return null
  return panes.focused === pane.key ? "focused" : "open"
}

/** A terminal as the gateway last listed it. */
export const selectTerminal = (
  state: Root,
  terminalId: string,
): TerminalEntry | undefined => entry(state.workspace.terminals, terminalId)

export const selectPaneSession = (state: Root, pane: PaneKey): string | null => {
  const shown = state.workspace.panes && paneByKey(state.workspace.panes, pane)
  return (shown && sessionIn(shown)) ?? null
}

export const selectPanePage = (state: Root, pane: PaneKey): string | null => {
  const shown = state.workspace.panes && paneByKey(state.workspace.panes, pane)
  const item = shown ? paneItemOf(shown.item) : null
  return item?.kind === "page" ? item.pageId : null
}

/**
 * Whether `widget` lives outside its message: in the window, or opened into
 * a panel while the window runs (`panelled`, kept after its tab closes). Its
 * card in a message is then a row leading there.
 */
export const selectWidgetOpenElsewhere = (state: Root, widget: WidgetRef): boolean => {
  const shown = windowWidget(state.workspace.content)
  if (shown && sameWidget(shown, widget)) return true
  return state.workspace.panelled.includes(paneItemKey(widgetItem(widget)))
}

/** The last time something set the right panel open or closed on purpose. */
export const selectPanelSet = (state: Root): WorkspaceState["panelSet"] =>
  state.workspace.panelSet

/** How many times something asked the window to show the right panel. */
export const selectPanelAsked = (state: Root): number => state.workspace.panelAsked

/** Whether a pane closes (`canClosePane`): what its close button and menu item offer. */
export const selectPaneClosable = (state: Root, pane: PaneKey): boolean =>
  canClosePane(state.workspace, pane)

/** Whether the layout still has this pane. A closed pane's box can outlive the key. */
export const selectPanePresent = (state: Root, pane: PaneKey): boolean =>
  state.workspace.panes !== null && paneByKey(state.workspace.panes, pane) !== undefined

/** The sessions the panes show, in reading order. */
export const selectShownSessionIds = createSelector([selectPanes], paneIds)

export const selectStatusCounts = createSelector(
  [listed, listedTerminals],
  (sessions, terminals) => {
    const base = statusCounts(sessions)
    let needsYou = base.needsYou
    for (const terminal of terminals) {
      if (
        isOverviewTerminalAgent(terminal) &&
        effectiveTerminalStatus(terminal)?.state === "blocked"
      ) {
        needsYou += 1
      }
    }
    return needsYou === base.needsYou ? base : { needsYou }
  },
)

/** A channel's sessions, newest-first order left to the caller. */
const sessionsByChannel = createSelector([listed], (sessions) => {
  const byChannel = new Map<string, SessionSummary[]>()
  for (const session of sessions) {
    const list = byChannel.get(session.channelId)
    if (list) list.push(session)
    else byChannel.set(session.channelId, [session])
  }
  return byChannel
})

const none: readonly SessionSummary[] = []
const channelSessions = (state: Root, channelId: string) =>
  sessionsByChannel(state).get(channelId) ?? none

/** What a channel's row shows about its sessions and terminals; compare with `shallowEqual`. */
export const selectChannelActivity = (
  state: Root,
  channelId: string,
): ChannelActivity => {
  const base = channelActivity(channelSessions(state, channelId))
  const shells = shellsByChannel(state).get(channelId) ?? noShells
  if (shells.length === 0) return base
  let waiting = base.waiting
  let running = base.running
  let unread = base.unread
  for (const terminal of shells) {
    const prog = effectiveTerminalStatus(terminal)?.state
    if (prog === "blocked") waiting += 1
    else if (prog === "working") running = true
    else if (prog === "done" || prog === "error") unread = true
  }
  if (waiting === base.waiting && running === base.running && unread === base.unread) {
    return base
  }
  return { waiting, running, unread }
}

/** The sessions a channel's branch discloses, as ids, and how many it holds back. */
export function selectBranch(
  state: Root,
  channelId: string,
): { ids: string[]; hidden: number; total: number } {
  const sessions = channelSessions(state, channelId)
  const shown = new Set(selectShownSessionIds(state))
  const { visible, hidden } = branchSessions(sessions, {
    showAll: state.workspace.tree.showAllChannels.includes(channelId),
    shown,
  })
  return { ids: visible.map((session) => session.id), hidden, total: sessions.length }
}

/** Whether two branch readings disclose the same rows. */
export function sameBranch(
  a: ReturnType<typeof selectBranch>,
  b: ReturnType<typeof selectBranch>,
): boolean {
  return (
    a.hidden === b.hidden &&
    a.total === b.total &&
    a.ids.length === b.ids.length &&
    a.ids.every((id, index) => id === b.ids[index])
  )
}

export const selectChannelExpanded = (state: Root, channelId: string) =>
  state.workspace.tree.expandedChannels.includes(channelId)
export const selectShowAll = (state: Root, channelId: string) =>
  state.workspace.tree.showAllChannels.includes(channelId)
export const selectSectionCollapsed = (state: Root, sectionId: string) =>
  state.workspace.tree.collapsedSections.includes(sectionId)
export const selectChatContextFolded = (state: Root) =>
  state.workspace.tree.chatContextFolded

export const selectChatDetailsCard = (state: Root, pane: number) =>
  cardOpenOn(state.workspace.chatDetails, pane)

export const selectChatView = (state: Root) => state.workspace.chatDetails.view

export const selectWorkspaceKeysSuspended = (state: Root) =>
  workspaceKeysSuspended(state.workspace.chatDetails) ||
  state.workspace.linkPreview !== null

export const selectLinkPreview = (state: Root) => state.workspace.linkPreview

export interface ListGroup {
  readonly id: string
  readonly label: string
  readonly ids: readonly string[]
  /**
   * The coordinator's group before its chat has begun: the conversation the
   * channel keeps for it, which the list offers to start in place of a row.
   */
  readonly start?: string
}

/**
 * The session list's groups for the current view and a search, as ids: the
 * channel's coordinator on top while it is on, then running sessions kept in
 * a group above the rest unless `runningFirst` is off. A coordinator that is
 * on is always there: before its chat has begun its group holds no row and
 * says which conversation to start (`start`). A search lists only what it
 * finds, so it leaves that out.
 */
export function selectListGroups(
  state: Root,
  query: string,
  runningFirst = true,
): ListGroup[] {
  const view = state.workspace.view
  const channel = selectChannel(state, view.channelId)
  const coordinatorId =
    channel?.coordinatorOn === false ? undefined : channel?.coordinatorConversationId
  const groups: ListGroup[] = groupByStatus(
    listed(state).filter(
      (session) =>
        inView(session, view) &&
        matchesSearch(session, query, modelsWhere(state.workspace, session.channelId)),
    ),
    { runningFirst, coordinatorId },
  ).map((group) => ({
    id: group.id,
    label: group.label,
    ids: group.sessions.map((session) => session.id),
  }))
  const begun =
    coordinatorId === undefined || selectSession(state, coordinatorId) !== undefined
  // As `matchesSearch` reads it: spaces alone are no search.
  return begun || query.trim()
    ? groups
    : [
        { id: "coordinator", label: "Coordinator", ids: [], start: coordinatorId },
        ...groups,
      ]
}

/** Whether two list readings show the same rows in the same groups. */
export function sameListGroups(
  a: readonly ListGroup[],
  b: readonly ListGroup[],
): boolean {
  return (
    a.length === b.length &&
    a.every(
      (group, index) =>
        group.id === b[index].id &&
        group.label === b[index].label &&
        group.start === b[index].start &&
        group.ids.length === b[index].ids.length &&
        group.ids.every((id, row) => id === b[index].ids[row]),
    )
  )
}

/** Every listed session, for the quick switcher, which searches them all. */
export const selectListedSessions = listed

/**
 * The overview's groups under its filter at `now`, the group chosen shown
 * alone, with answered requests
 * `held` in their places and the chosen session listed whatever the filter
 * says; compare with `sameGlance`.
 */
export const selectGlance = createSelector(
  [
    listed,
    listedTerminals,
    (state: Root) => state.workspace.overview.filter,
    (state: Root) => state.workspace.overview.group,
    (state: Root) => state.workspace.overview.selected,
    (_state: Root, held: readonly Held[]) => held,
    (_state: Root, _held: readonly Held[], now: number) => now,
  ],
  (sessions, terminals, filter, group, looking, held, now): AgentsGlance =>
    agentsGlance(sessions, held, { filter, group, now, looking, terminals }),
)

/** Latest refused message, retained by identity for composer recovery actions. */
export const selectFailedMessage = (state: Root, sessionId: string) => {
  const outbox = selectOutbox(state, sessionId)
  for (let i = outbox.length - 1; i >= 0; i--) {
    const message = outbox[i]
    if (message.delivery?.state === "failed") return message
  }
  return undefined
}

export const selectOutputPins = (state: Root) => state.workspace.outputPins
export const selectOutputsDeletable = (state: Root) => state.workspace.outputsDeletable

import { baseChoiceOf, baseIsOpen } from "../../application/usecases/chat-base"
import {
  cardOpenOn,
  isHidden,
  workspaceKeysSuspended,
  type HiddenCompanion,
} from "../../model/chat-details"
import { waitingDecisions } from "../../model/waiting-decisions"
import type { DraftImage } from "../../model/draft-images"
import type { QuotedSelection } from "../../../../conversation"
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
import { refusedAccess, type AccessChoice, type AccessMode } from "../../model/access"
import { listedModel } from "../../../model/composer-options"
import { accessOf } from "../../application/usecases/access"
import {
  agentsGlance,
  type AgentsGlance,
  type AgentsGroup,
  type Held,
} from "../../model/overview/agents-glance"
import type { ProjectBranches } from "../../model/chat-base"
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
  sideChatOf,
  paneShowingItem,
  windowWidget,
  contentKind,
  isChatMoving,
  isSpeaking,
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
  startsIn,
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
export const selectInActiveWorkspace = (state: Root, gatewayId: string | undefined) =>
  belongsToActiveWorkspace(
    gatewayId,
    selectActiveGatewayId(state),
    selectOrganizationGatewayIds(state),
    selectKnownGatewayIds(state),
  )
export const selectChrome = (state: Root): Chrome => state.workspace.chrome
export const selectChatNamed = createSelector(
  [selectGatewaysById, (state: Root) => state.workspace.chatPlaces],
  (gateways, chatPlaces) => (id: string) => chatNamed({ gateways, chatPlaces }, id),
)
export const selectOpensChat = (state: Root, gatewayId: string, sessionId: string) =>
  !selectAwayGateways(state).includes(gatewayId) ||
  selectSession(state, chatNamed(state.workspace, sessionId)) !== undefined
export const selectSidebarOpen = (state: Root) =>
  drawnColumns(state.workspace.chrome).sidebar
export const selectSessionListOpen = (state: Root) =>
  drawnColumns(state.workspace.chrome).sessionList
export const selectSessionListChosen = (state: Root) =>
  state.workspace.chrome.sessionList.open
export const selectColumnCount = (state: Root) =>
  state.workspace.panes?.columns.length ?? 1
export const selectPaneShape = (state: Root): string => {
  const layout = state.workspace.panes
  return layout ? layoutShape(layout) : ""
}
export const selectView = (state: Root): SessionView => state.workspace.view
export const selectOverviewOpen = (state: Root) =>
  contentKind(state.workspace.content) === "agents"
export const selectContentKind = (state: Root): ContentKind =>
  contentKind(state.workspace.content)
export const selectWindowWidget = (state: Root): WidgetRef | null =>
  windowWidget(state.workspace.content)
export const selectOverviewSelected = (state: Root) => state.workspace.overview.selected
export const selectOverviewFilter = (state: Root): AgentsFilter =>
  state.workspace.overview.filter
export const selectOverviewGroup = (state: Root): AgentsGroup | null =>
  state.workspace.overview.group
export const selectReady = (state: Root) => state.workspace.status === "ready"
export const selectShareable = (state: Root) => state.workspace.shareable
export const selectPinnable = (state: Root) => state.workspace.pinnable
export const selectShareDialog = (state: Root) => state.workspace.share
export const selectChannelMaking = (state: Root) => state.workspace.channelMaking
export const selectChannelCreation = (state: Root) => state.workspace.channelCreation

export const selectRenameDraft = (state: Root, sessionId: string) =>
  state.workspace.renaming?.sessionId === sessionId
    ? state.workspace.renaming.draft
    : null

export const selectDeleteAsked = (state: Root) => state.workspace.deleteAsked
export const selectShareHeld = (state: Root) => formHeld(state.workspace)
export const selectShareCanChange = (state: Root) => {
  const dialog = state.workspace.share
  return dialog !== null && canChange(state.workspace, dialog.opening)
}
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
  isSpeaking(state.workspace, sessionId) ||
  selectHandover(state, sessionId) !== undefined ||
  selectRunsInTheCloud(state, sessionId)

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

export const selectSideChatId = (state: Root, sessionId: string) =>
  sideChatOf(state.workspace, sessionId)?.id

export const selectSession = (
  state: Root,
  sessionId: string,
): SessionSummary | undefined => sessionOf(state.workspace, sessionId)

export function selectSessionListing(state: Root, sessionId: string): SessionListing {
  if (state.workspace.status !== "ready") return "unread"
  const { sessions, sideChats } = state.workspace
  return entry(sessions, sessionId) || entry(sideChats, sessionId) ? "listed" : "absent"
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

export const selectTurnTaken = (state: Root, sessionId: string, turnId: string) =>
  selectTranscript(state, sessionId)?.messages.some(({ id }) => id === turnId) === true ||
  selectOutbox(state, sessionId).some(({ id, delivery }) => id === turnId && !delivery)

export const selectOutbox = (state: Root, sessionId: string): readonly TurnMessage[] =>
  entry(state.workspace.outbox, sessionId) ?? nothingSent

export const selectComposerDraft = (
  state: Root,
  sessionId: string,
): ComposerDraft | undefined => entry(state.workspace.composerText, sessionId)

const noImages: readonly DraftImage[] = []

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

export const selectNextModel = (state: Root, sessionId: string): ModelRef | undefined =>
  modelForNextTurn(state.workspace, sessionId)

export const selectSessionModels = (state: Root, sessionId: string) =>
  sessionModels(state.workspace, sessionId)

export const selectAtWork = (state: Root, sessionId: string): boolean =>
  atWork(selectTranscript(state, sessionId))

export const selectCanChooseModel = (state: Root, sessionId: string): boolean =>
  canChooseModel(state.workspace, sessionId)

export const selectAccess = (state: Root, sessionId: string): AccessMode =>
  accessOf(state.workspace, sessionId).mode

export const selectBaseFrom = (state: Root, sessionId: string): string | undefined =>
  baseChoiceOf(state.workspace, sessionId)?.from

export const selectProjectBranches = (
  state: Root,
  projectId: string,
): ProjectBranches | undefined =>
  entry(state.workspace.branchReads, projectId)?.branches ?? undefined

export const selectBaseIsOpen = (state: Root, sessionId: string): boolean =>
  baseIsOpen(state.workspace, sessionId)

export const selectBaseProject = (state: Root, sessionId: string): string | undefined => {
  const choice = baseChoiceOf(state.workspace, sessionId)
  return choice === undefined || (choice.byItself && choice.state !== "open")
    ? undefined
    : startsIn(state.workspace, choice.channelId, sessionId)
}

export const selectRefusedAccess = createSelector(
  [
    (state: Root, sessionId: string) =>
      entry(state.workspace.transcripts, sessionId)?.access,
    (state: Root, sessionId: string) => {
      const model = selectNextModel(state, sessionId)
      return (
        model &&
        listedModel(selectSessionModels(state, sessionId), model.provider, model.modelId)
          ?.approvalModes
      )
    },
  ],
  refusedAccess,
)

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

export const selectSending = (state: Root, sessionId: string): boolean =>
  selectOutbox(state, sessionId).some((message) => message.delivery?.state === "sending")

export const selectIsAsking = (state: Root, sessionId: string): boolean =>
  selectOutbox(state, sessionId).some(
    ({ delivery }) => delivery?.state !== "failed" || delivery.reason === "unavailable",
  )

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

const inActiveWorkspace = (sessions: (state: Root) => Record<string, SessionSummary>) =>
  createSelector(
    [
      sessions,
      selectActiveGatewayId,
      selectOrganizationGatewayIds,
      selectKnownGatewayIds,
    ],
    (held, activeGatewayId, orgIds, knownGatewayIds) =>
      Object.values(held).filter((session) =>
        belongsToActiveWorkspace(
          session.gatewayId,
          activeGatewayId,
          orgIds,
          knownGatewayIds,
        ),
      ),
  )
const listed = inActiveWorkspace(selectSessions)
const beside = inActiveWorkspace((state) => state.workspace.sideChats)

export const selectWaitingDecisions = createSelector([listed], waitingDecisions)

const selectSideDecisions = createSelector([beside], waitingDecisions)

export const selectAnswerableDecisions = createSelector(
  [selectWaitingDecisions, selectSideDecisions],
  (waiting, aside) => (aside.length === 0 ? waiting : [...waiting, ...aside]),
)

export const selectDecisionsShownFor = createSelector(
  [
    selectWaitingDecisions,
    selectSideDecisions,
    (state: Root, sessionId: string | undefined) =>
      sessionId !== undefined && Object.hasOwn(state.workspace.sideChats, sessionId)
        ? sessionId
        : undefined,
  ],
  (waiting, aside, sideChatId) =>
    sideChatId === undefined
      ? waiting
      : aside.filter((each) => each.sessionId === sideChatId),
)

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

export const selectChannelIdsIn = (state: Root, sectionId: string): readonly string[] =>
  channelIdsBySection(state).get(sectionId) ?? noIds

export const selectFocusedChannel = (state: Root): string | undefined =>
  focusedChannel(state.workspace)

export const selectPaneCount = (state: Root) =>
  state.workspace.panes ? paneCount(state.workspace.panes) : 0

export const selectFocusedPaneKey = (state: Root): PaneKey | null =>
  state.workspace.panes ? focusedPane(state.workspace.panes).key : null

export const selectInFront = (state: Root): string =>
  state.workspace.panes ? focusedPane(state.workspace.panes).item : ""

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

export const selectChannelShells = (state: Root, channelId: string): readonly string[] =>
  shellIdsByChannel(state).get(channelId) ?? noIds

export const selectTerminalShown = (
  state: Root,
  terminalId: string,
): "focused" | "open" | null => {
  const panes = state.workspace.panes
  const pane = panes ? paneShowingItem(panes, terminalItem(terminalId)) : undefined
  if (!pane || !panes) return null
  return panes.focused === pane.key ? "focused" : "open"
}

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

export const selectWidgetOpenElsewhere = (state: Root, widget: WidgetRef): boolean => {
  const shown = windowWidget(state.workspace.content)
  if (shown && sameWidget(shown, widget)) return true
  return state.workspace.panelled.includes(paneItemKey(widgetItem(widget)))
}

export const selectPanelSet = (state: Root): WorkspaceState["panelSet"] =>
  state.workspace.panelSet

export const selectPanelAsked = (state: Root): number => state.workspace.panelAsked

export const selectPaneClosable = (state: Root, pane: PaneKey): boolean =>
  canClosePane(state.workspace, pane)

export const selectPanePresent = (state: Root, pane: PaneKey): boolean =>
  state.workspace.panes !== null && paneByKey(state.workspace.panes, pane) !== undefined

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

export const selectCompanionHidden = (state: Root, asked: HiddenCompanion) =>
  isHidden(state.workspace.chatDetails, asked)

export const selectWorkspaceKeysSuspended = (state: Root) =>
  workspaceKeysSuspended(state.workspace.chatDetails) ||
  state.workspace.linkPreview !== null

export const selectLinkPreview = (state: Root) => state.workspace.linkPreview

export interface ListGroup {
  readonly id: string
  readonly label: string
  readonly ids: readonly string[]
  readonly start?: string
}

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
  return begun || query.trim()
    ? groups
    : [
        { id: "coordinator", label: "Coordinator", ids: [], start: coordinatorId },
        ...groups,
      ]
}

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

export const selectListedSessions = listed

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

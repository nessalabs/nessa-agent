import type { Draft } from "../../model/session-lifecycle"
import type { TurnPlace } from "../../../model/chat-address"
import type { ArtifactAsk } from "../../model/artifacts"
import { homeGateway } from "../../model/project-join"
import { fitted as fittedColumn } from "../../../model/side-column"
import { belongsToActiveWorkspace } from "../../model/active-workspace"
import {
  parseQualifiedId,
  parseRemoteQualifiedId,
  qualifyEntityId,
} from "../../model/gateway-id"
import type { ModelRef } from "../../model/workspace-index"
import {
  focusPane as focusLayoutPane,
  locate,
  nudgePane as nudgeLayoutPane,
  paneByKey,
  paneCount,
  removePane,
  singlePane,
  showInPane,
  splitPane,
  equalizePanes as equalizeLayout,
  type Direction,
  type PaneKey,
  type PaneLayout,
  type Side,
  type Zone,
} from "../../../split-panes/model/pane-layout"
import { dropOutcome } from "../../../split-panes/model/drop"
import {
  arrange,
  fitted,
  resizeEdge,
  type Arranged,
  type PaneEdge,
  type PaneRoom,
} from "../../../split-panes/model/pane-sizing"
import {
  appItem,
  paneItemKey,
  roomProbeKey,
  pageItem,
  sessionItem,
  terminalItem,
  type AppViewRef,
  type PaneItem,
  type PaneItemKey,
} from "../../model/pane-item"
import type { TerminalEntry } from "../../model/terminal"
import {
  channelOf,
  isDefaultChannel,
  channelStartsOn,
  draftOf,
  keptDraftIn,
  letGoOfDrafts,
  focusedChannel,
  itemIn,
  modelForNextTurn,
  paneShowingItem,
  sessionOf,
  toggled,
  withPanes,
  type WorkspaceState,
  chatHolding,
  chatNamed,
  type TurnAsked,
} from "../workspace-state"

function showable(state: WorkspaceState, item: PaneItem): boolean {
  if (item.kind === "widget") return false
  if (item.kind === "app") return true
  if (item.kind === "page") return true
  if (item.kind === "terminal") return Object.hasOwn(state.terminals, item.terminalId)
  return (
    sessionOf(state, item.sessionId) !== undefined ||
    draftOf(state, item.sessionId) !== undefined
  )
}

function discloseChannel(state: WorkspaceState, sessionId: string): WorkspaceState {
  const channelId = sessionOf(state, sessionId)?.channelId
  if (!channelId) return state
  const expandedChannels = toggled(state.tree.expandedChannels, channelId, true)
  if (expandedChannels === state.tree.expandedChannels) return state
  return { ...state, tree: { ...state.tree, expandedChannels } }
}

function opened(state: WorkspaceState, item: PaneItem): WorkspaceState {
  return item.kind === "session" ? discloseChannel(state, item.sessionId) : state
}

function arranged(
  state: WorkspaceState,
  { layout, takesSpare }: Arranged,
): WorkspaceState {
  const sidebar = takesSpare
    ? fittedColumn(state.chrome.sidebar, false)
    : state.chrome.sidebar
  const folded =
    sidebar === state.chrome.sidebar
      ? state
      : { ...state, chrome: { ...state.chrome, sidebar } }
  return withPanes(folded, layout)
}

export function focusPane(state: WorkspaceState, pane: PaneKey): WorkspaceState {
  if (!state.panes) return state
  return withPanes(state, focusLayoutPane(state.panes, pane))
}

function openItem(
  state: WorkspaceState,
  { item, pane }: { item: PaneItem; pane?: PaneKey },
): WorkspaceState {
  const panes = state.panes
  if (!showable(state, item)) return state
  if (!panes) return withPanes(opened(state, item), singlePane(paneItemKey(item)))
  const next = showInPane(panes, pane ?? panes.focused, paneItemKey(item))
  if (next === panes && !paneShowingItem(panes, item)) return state
  return withPanes(opened(state, item), next)
}

function listedChat(state: WorkspaceState, sessionId: string): PaneItem {
  return sessionItem(chatHolding(state, chatNamed(state, sessionId)))
}

export function openSession(
  state: WorkspaceState,
  { sessionId, pane, turn }: { sessionId: string; pane?: PaneKey; turn?: TurnPlace },
): WorkspaceState {
  const item = listedChat(state, sessionId)
  return askTurn(openItem(state, { item, pane }), sessionId, turn)
}

function askTurn(
  state: WorkspaceState,
  sessionId: string,
  place: TurnPlace | undefined,
): WorkspaceState {
  if (place)
    return { ...state, turnAsked: { sessionId: chatNamed(state, sessionId), place } }
  return state.turnAsked === null ? state : { ...state, turnAsked: null }
}

export function turnShown(state: WorkspaceState, shown: TurnAsked): WorkspaceState {
  const asked = state.turnAsked
  return asked !== null &&
    asked.sessionId === shown.sessionId &&
    asked.place.turnId === shown.place.turnId &&
    asked.place.reply === shown.place.reply
    ? { ...state, turnAsked: null }
    : state
}

export function openTerminal(
  state: WorkspaceState,
  { terminalId, pane }: { terminalId: string; pane?: PaneKey },
): WorkspaceState {
  return openItem(state, { item: terminalItem(terminalId), pane })
}

export function openTerminalBeside(
  state: WorkspaceState,
  {
    terminalId,
    target,
    side,
    room,
    replace,
  }: {
    terminalId: string
    target?: PaneKey
    side?: Side
    room: PaneRoom | undefined
    replace?: boolean
  },
): WorkspaceState {
  return openItemBeside(state, {
    item: terminalItem(terminalId),
    target,
    side,
    room,
    replace,
  })
}

export function openApp(
  state: WorkspaceState,
  { app, pane }: { app: AppViewRef; pane?: PaneKey },
): WorkspaceState {
  return openItem(state, { item: appItem(app), pane })
}

export function openAppBeside(
  state: WorkspaceState,
  {
    app,
    target,
    room,
  }: { app: AppViewRef; target?: PaneKey; room: PaneRoom | undefined },
): WorkspaceState {
  const item = appItem(app)
  return state.panes
    ? openItemBeside(state, { item, target, room })
    : openItem(state, { item })
}

export function openPage(
  state: WorkspaceState,
  { pageId, pane }: { pageId: string; pane?: PaneKey },
): WorkspaceState {
  return openItem(state, { item: pageItem(pageId), pane })
}

export function openPageBeside(
  state: WorkspaceState,
  { pageId, room }: { pageId: string; room: PaneRoom | undefined },
): WorkspaceState {
  return openItemBeside(state, { item: pageItem(pageId), room, replace: false })
}

export function terminalsListed(
  state: WorkspaceState,
  terminals: Readonly<Record<string, TerminalEntry>>,
): WorkspaceState {
  return { ...state, terminals }
}

function besideIn(
  panes: PaneLayout,
  target: PaneKey,
  side: Side,
  item: PaneItemKey,
  room: PaneRoom | undefined,
): Arranged | null {
  return arrange(panes, splitPane(panes, target, side, item), room)
}

function openItemBeside(
  state: WorkspaceState,
  {
    item,
    target,
    side,
    room,
    replace = true,
  }: {
    item: PaneItem
    target?: PaneKey
    side?: Side
    room: PaneRoom | undefined
    replace?: boolean
  },
): WorkspaceState {
  const panes = state.panes
  if (!panes || !showable(state, item)) return state
  const beside = target ?? panes.focused
  if (paneShowingItem(panes, item) || !locate(panes, beside))
    return openItem(state, { item })
  const key = paneItemKey(item)
  const placed = side
    ? besideIn(panes, beside, side, key, room)
    : (besideIn(panes, beside, "right", key, room) ??
      besideIn(panes, beside, "bottom", key, room))
  if (placed) return arranged(opened(state, item), placed)
  return replace ? openItem(state, { item, pane: beside }) : state
}

export function openBeside(
  state: WorkspaceState,
  {
    sessionId,
    target,
    side,
    room,
    replace,
    turn,
  }: {
    sessionId: string
    target?: PaneKey
    side?: Side
    room: PaneRoom | undefined
    replace?: boolean
    turn?: TurnPlace
  },
): WorkspaceState {
  const item = listedChat(state, sessionId)
  return askTurn(
    openItemBeside(state, { item, target, side, room, replace }),
    sessionId,
    turn,
  )
}

export function canOpenBeside(
  state: WorkspaceState,
  { target, side, room }: { target?: PaneKey; side?: Side; room: PaneRoom | undefined },
): boolean {
  const panes = state.panes
  if (!panes) return false
  const beside = target ?? panes.focused
  const sides: readonly Side[] = side ? [side] : ["right", "bottom"]
  return sides.some((each) => besideIn(panes, beside, each, roomProbeKey, room) !== null)
}

export function dropSession(
  state: WorkspaceState,
  {
    sessionId,
    target,
    zone,
    room,
  }: { sessionId: string; target: PaneKey; zone: Zone; room: PaneRoom | undefined },
): WorkspaceState {
  return dropItem(state, { item: listedChat(state, sessionId), target, zone, room })
}

export function dropPage(
  state: WorkspaceState,
  {
    pageId,
    ...at
  }: { pageId: string; target: PaneKey; zone: Zone; room: PaneRoom | undefined },
): WorkspaceState {
  return dropItem(state, { item: pageItem(pageId), ...at })
}

function dropItem(
  state: WorkspaceState,
  {
    item,
    target,
    zone,
    room,
  }: { item: PaneItem; target: PaneKey; zone: Zone; room: PaneRoom | undefined },
): WorkspaceState {
  if (!state.panes || !showable(state, item)) return state
  const outcome = dropOutcome(
    state.panes,
    { kind: "item", item: paneItemKey(item) },
    target,
    zone,
    room,
  )
  return outcome ? arranged(opened(state, item), outcome) : state
}

function qualifiedDraft(
  state: WorkspaceState,
  channelId: string,
  draftId: string,
): string {
  const project = channelOf(state, channelId)
  return parseRemoteQualifiedId(draftId) !== null
    ? draftId
    : qualifyEntityId(
        project ? homeGateway(project) : parseQualifiedId(channelId).gatewayId,
        draftId,
      )
}

export function draftShown(
  state: WorkspaceState,
  {
    draftId,
    channelId,
    model,
    restore = false,
  }: { draftId: string; channelId?: string; model?: ModelRef; restore?: boolean },
): string | null {
  const home = draftHome(state, { channelId, model })
  if (!home) return null
  const kept = restore ? keptDraftIn(state, home.channelId) : undefined
  return kept ?? qualifiedDraft(state, home.channelId, draftId)
}

function withDraft(state: WorkspaceState, draft: Draft): WorkspaceState {
  return { ...state, drafts: { ...state.drafts, [draft.id]: draft } }
}

export function draftOutOfSight(
  state: WorkspaceState,
  { draftId, channelId }: { draftId: string; channelId: string },
): WorkspaceState {
  const home = draftHome(state, { channelId })
  if (home?.channelId !== channelId) return state
  const id = qualifiedDraft(state, channelId, draftId)
  return draftOf(state, id) || sessionOf(state, id)
    ? state
    : withDraft(state, { id, ...home })
}

export function namesUnread(state: WorkspaceState, channelId?: string): boolean {
  return Boolean(
    channelId && !isDefaultChannel(channelId) && !channelOf(state, channelId),
  )
}

export function createDraft(
  state: WorkspaceState,
  {
    draftId,
    channelId,
    model,
    beside,
    target,
    room,
    restore = false,
    about,
  }: {
    draftId: string
    channelId?: string
    model?: ModelRef
    beside?: Side
    target?: PaneKey
    room?: PaneRoom
    restore?: boolean
    about?: ArtifactAsk
  },
): WorkspaceState {
  if (namesUnread(state, channelId)) return state
  const side = state.panes ? beside : undefined
  const home = draftHome(state, { channelId, model })
  if (!home) return state
  const qualifiedDraftId = qualifiedDraft(state, home.channelId, draftId)
  if (showable(state, sessionItem(qualifiedDraftId))) return state
  const kept = restore ? keptDraftIn(state, home.channelId) : undefined
  if (kept) {
    const draft = draftOf(state, kept)
    const homed =
      draft && draft.channelId !== home.channelId
        ? withDraft(state, { ...draft, channelId: home.channelId })
        : state
    return side
      ? openBeside(homed, { sessionId: kept, target, side, room, replace: false })
      : openSession(homed, { sessionId: kept, pane: target })
  }
  const drafted = withDraft(state, {
    id: qualifiedDraftId,
    ...home,
    ...(about ? { about } : {}),
  })
  const placed = side
    ? openBeside(drafted, {
        sessionId: qualifiedDraftId,
        target,
        side,
        room,
        replace: false,
      })
    : openSession(drafted, { sessionId: qualifiedDraftId, pane: target })
  return placed === drafted ? state : placed
}

function draftChannel(state: WorkspaceState): string | undefined {
  const orgIds = new Set(state.organizationGatewayIds)
  const gatewayKeys = Object.keys(state.gateways)
  const knownGatewayIds = gatewayKeys.length > 0 ? new Set(gatewayKeys) : undefined
  const inActive = (id: string) => {
    const channel = channelOf(state, id)
    return (
      channel !== undefined &&
      belongsToActiveWorkspace(
        channel.gatewayId,
        state.activeGatewayId,
        orgIds,
        knownGatewayIds,
      )
    )
  }
  if (inActive(state.view.channelId)) return state.view.channelId
  const focused = focusedChannel(state)
  if (focused && inActive(focused)) return focused
  return state.channels.find((channel) =>
    belongsToActiveWorkspace(
      channel.gatewayId,
      state.activeGatewayId,
      orgIds,
      knownGatewayIds,
    ),
  )?.id
}

export function draftHome(
  state: WorkspaceState,
  { channelId, model }: { channelId?: string; model?: ModelRef },
): { channelId: string; model?: ModelRef } | undefined {
  const home = channelId && channelOf(state, channelId) ? channelId : draftChannel(state)
  if (!home || !(model ?? channelStartsOn(state, home))) return undefined
  return model ? { channelId: home, model } : { channelId: home }
}

function homeAfterLast(
  state: WorkspaceState,
  item: PaneItem | null,
): { channelId: string; model?: ModelRef } | undefined {
  if (item?.kind === "terminal") {
    const listed = Object.hasOwn(state.terminals, item.terminalId)
      ? state.terminals[item.terminalId]
      : undefined
    return draftHome(state, { channelId: listed?.channelId ?? state.view.channelId })
  }
  if (item?.kind === "app") return draftHome(state, { channelId: state.view.channelId })
  const session = item?.kind === "session" ? sessionOf(state, item.sessionId) : undefined
  if (!session) return undefined
  return draftHome(state, {
    channelId: session.channelId,
    model: modelForNextTurn(state, session.id) ?? session.model,
  })
}

export function canClosePane(state: WorkspaceState, pane: PaneKey): boolean {
  const panes = state.panes
  const shown = panes && paneByKey(panes, pane)
  if (!panes || !shown) return false
  return paneCount(panes) > 1 || homeAfterLast(state, itemIn(shown)) !== undefined
}

export function closePane(
  state: WorkspaceState,
  { pane, draftId }: { pane: PaneKey; draftId?: string },
): WorkspaceState {
  const panes = state.panes
  const shown = panes && paneByKey(panes, pane)
  if (!panes || !shown) return state
  const item = itemIn(shown)
  if (paneCount(panes) > 1)
    return withPanes(
      item?.kind === "session" ? letGoOfDrafts(state, [item.sessionId]) : state,
      removePane(panes, pane),
    )
  const home = homeAfterLast(state, itemIn(shown))
  if (!home || !draftId) return state
  return createDraft(state, { draftId, ...home, target: pane })
}

export function movePane(
  state: WorkspaceState,
  {
    pane,
    target,
    zone,
    room,
  }: { pane: PaneKey; target: PaneKey; zone: Zone; room: PaneRoom | undefined },
): WorkspaceState {
  if (!state.panes) return state
  const outcome = dropOutcome(state.panes, { kind: "pane", pane }, target, zone, room)
  return outcome ? arranged(state, outcome) : state
}

export function nudgePane(
  state: WorkspaceState,
  {
    pane,
    direction,
    room,
  }: { pane: PaneKey; direction: Direction; room: PaneRoom | undefined },
): WorkspaceState {
  if (!state.panes) return state
  const placed = arrange(state.panes, nudgeLayoutPane(state.panes, pane, direction), room)
  return placed ? arranged(state, placed) : state
}

export function canNudge(
  state: WorkspaceState,
  {
    pane,
    direction,
    room,
  }: { pane: PaneKey; direction: Direction; room: PaneRoom | undefined },
): boolean {
  if (!state.panes) return false
  return (
    arrange(state.panes, nudgeLayoutPane(state.panes, pane, direction), room) !== null
  )
}

export function resizePanes(
  state: WorkspaceState,
  { edge, fraction, pair }: { edge: PaneEdge; fraction: number; pair: number },
): WorkspaceState {
  if (!state.panes) return state
  return withPanes(state, resizeEdge(state.panes, edge, fraction, pair))
}

export function equalizePanes(state: WorkspaceState): WorkspaceState {
  if (!state.panes) return state
  return withPanes(state, equalizeLayout(state.panes))
}

export function fitPanes(
  state: WorkspaceState,
  { room }: { room: { width: number; height: number } },
): WorkspaceState {
  if (!state.panes) return state
  const fit = fitted(state.panes, room)
  return fit ? withPanes(state, fit) : state
}

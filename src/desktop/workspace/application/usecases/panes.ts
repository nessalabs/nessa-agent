/**
 * What the person (or an agent) does with panes: open a session or a widget
 * in one, open one beside another, drop a session on a pane, move, nudge,
 * resize, close. Each is a pure function of the workspace; the layout rules
 * themselves are the split panes' model (`split-panes/model/pane-layout.ts`,
 * `split-panes/model/pane-sizing.ts`, `split-panes/model/drop.ts`), which
 * holds each pane's item as its key (`model/pane-item.ts`). What a pane can
 * show, and what opening it does, is decided here per kind of item.
 */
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
  chatNamed,
  type TurnAsked,
} from "../workspace-state"

/**
 * Whether a pane can show an item: a session the window has, listed or a
 * draft. Never a widget: widgets open in their chat's panel, or the window
 * (ADR 326).
 */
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

/** Discloses the channel a session is in, in the sidebar that lists sessions inline. */
function discloseChannel(state: WorkspaceState, sessionId: string): WorkspaceState {
  const channelId = sessionOf(state, sessionId)?.channelId
  if (!channelId) return state
  const expandedChannels = toggled(state.tree.expandedChannels, channelId, true)
  if (expandedChannels === state.tree.expandedChannels) return state
  return { ...state, tree: { ...state.tree, expandedChannels } }
}

/**
 * An item opened. A session's channel is disclosed; it is marked read by the
 * effect that owns "shown means read" (`adapters/store/effects.ts`), whoever
 * showed it and however. A widget changes nothing beside its pane.
 */
function opened(state: WorkspaceState, item: PaneItem): WorkspaceState {
  return item.kind === "session" ? discloseChannel(state, item.sessionId) : state
}

/**
 * A change of layout the room allowed (`arrange`): applied, the sidebar
 * folded for room when taking the spare room it gives up (`PaneRoom.spare`)
 * is what made it fit — a fold the window lifts once there is room again,
 * not the person's choice.
 */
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

/**
 * Shows an item in `pane` — the focused pane when none is named — or, shown
 * already, focuses the pane showing it (`showInPane`, which never shows an
 * item twice).
 */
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
  return sessionItem(chatNamed(state, sessionId))
}

/**
 * Opens a session: shows it in `pane` — the focused pane when none is named
 * — or, shown already, focuses the pane showing it. A session in no pane
 * takes the focused pane's place, as a browser's address bar does. Side by
 * side is asked for on purpose: a drop, Open Beside or ⌘D.
 */
export function openSession(
  state: WorkspaceState,
  { sessionId, pane, turn }: { sessionId: string; pane?: PaneKey; turn?: TurnPlace },
): WorkspaceState {
  const item = listedChat(state, sessionId)
  return askTurn(openItem(state, { item, pane }), item, turn)
}

function askTurn(
  state: WorkspaceState,
  item: PaneItem,
  place: TurnPlace | undefined,
): WorkspaceState {
  if (place && item.kind === "session")
    return { ...state, turnAsked: { sessionId: item.sessionId, place } }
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

/**
 * Opens a terminal as a session opens: in `pane` (the focused pane when none
 * is named), or, shown already, focuses the pane showing it. Only a terminal
 * the gateway listed opens.
 */
export function openTerminal(
  state: WorkspaceState,
  { terminalId, pane }: { terminalId: string; pane?: PaneKey },
): WorkspaceState {
  return openItem(state, { item: terminalItem(terminalId), pane })
}

/** Opens a terminal beside a pane, by `openBeside`'s rules. */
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

/**
 * The gateway's list of terminals, whole. A pane showing a terminal that is
 * no longer listed keeps it until the person closes the pane: it says the
 * terminal ended rather than vanishing under the cursor.
 */
export function terminalsListed(
  state: WorkspaceState,
  terminals: Readonly<Record<string, TerminalEntry>>,
): WorkspaceState {
  return { ...state, terminals }
}

/** Where a new pane showing `item` goes on `side` of `target`, if the room allows. */
function besideIn(
  panes: PaneLayout,
  target: PaneKey,
  side: Side,
  item: PaneItemKey,
  room: PaneRoom | undefined,
): Arranged | null {
  return arrange(panes, splitPane(panes, target, side, item), room)
}

/**
 * Opens an item beside a pane, by `openBeside`'s rules: on `side` of
 * `target`, or with none named to the right, else below; where it will not
 * fit, in the target's place unless `replace` is false; shown already,
 * focused where it is.
 */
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

/**
 * Opens a session beside a pane: on `side` of `target` (the focused pane
 * when none is named), if the room allows (`arrange`). A side named is that
 * side or nothing; with none named — "beside", as ⌘-click asks — to the
 * right, else below. Where it will not fit, the session takes the target's
 * place — unless `replace` is false, when nothing happens. A session already
 * on screen is focused where it is.
 */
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
  return askTurn(openItemBeside(state, { item, target, side, room, replace }), item, turn)
}

/**
 * Whether a session could open beside `target` without taking its place: on
 * `side`, or on either when none is named. What the menus and the switcher
 * ask before they offer it, so they never promise what will not happen.
 */
export function canOpenBeside(
  state: WorkspaceState,
  { target, side, room }: { target?: PaneKey; side?: Side; room: PaneRoom | undefined },
): boolean {
  const panes = state.panes
  if (!panes) return false
  const beside = target ?? panes.focused
  // A key no pane can hold, so only the room decides.
  const sides: readonly Side[] = side ? [side] : ["right", "bottom"]
  return sides.some((each) => besideIn(panes, beside, each, roomProbeKey, room) !== null)
}

/**
 * A session dropped on a pane (`dropOutcome`, the layout the drag previewed):
 * its middle shows it there, a side beside it there if the room allows, or
 * not at all. A session already on screen is focused where it is.
 */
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

/**
 * Starts a new session as a draft: in `target` (the focused pane), or beside
 * it when `beside` names a side. A split asked for when the workspace is full
 * does nothing, rather than putting a blank session over a conversation.
 * With `restore` — the person asking for a new session, with nothing of their
 * own to put in it — a draft left in that channel with something typed in it
 * (`keptDraftIn`) comes back there instead of a blank one.
 */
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
  // With no pane at all (everything shown was removed), it opens alone.
  const side = state.panes ? beside : undefined
  const home = draftHome(state, { channelId, model })
  if (!home) return state
  const qualifiedDraftId = qualifiedDraft(state, home.channelId, draftId)
  if (showable(state, sessionItem(qualifiedDraftId))) return state
  const kept = restore ? keptDraftIn(state, home.channelId) : undefined
  if (kept)
    return side
      ? openBeside(state, { sessionId: kept, target, side, room, replace: false })
      : openSession(state, { sessionId: kept, pane: target })
  const drafted: WorkspaceState = {
    ...state,
    drafts: {
      ...state.drafts,
      [qualifiedDraftId]: {
        id: qualifiedDraftId,
        ...home,
        ...(about ? { about } : {}),
      },
    },
  }
  const placed = side
    ? openBeside(drafted, {
        sessionId: qualifiedDraftId,
        target,
        side,
        room,
        replace: false,
      })
    : openSession(drafted, { sessionId: qualifiedDraftId, pane: target })
  // A draft no pane took is not kept.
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

/**
 * Where a new session starts and on what: `channelId` if the window has it,
 * else where a new session goes (`draftChannel`); `model` when one was
 * picked, else none, and the draft follows its channel's (`draftModel`).
 * None when there is no channel or no model to start on — a new session
 * runs on a model, and with none, none starts.
 */
export function draftHome(
  state: WorkspaceState,
  { channelId, model }: { channelId?: string; model?: ModelRef },
): { channelId: string; model?: ModelRef } | undefined {
  const home = channelId && channelOf(state, channelId) ? channelId : draftChannel(state)
  if (!home || !(model ?? channelStartsOn(state, home))) return undefined
  return model ? { channelId: home, model } : { channelId: home }
}

/**
 * Where the last pane goes back to when it closes: a new session's home in
 * the channel of the listed session it shows, on the model its next message
 * would take. None for a home already, or where no new session can start.
 */
function homeAfterLast(
  state: WorkspaceState,
  item: PaneItem | null,
): { channelId: string; model?: ModelRef } | undefined {
  // A terminal's pane goes back to a new session's home in the terminal's channel.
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

/**
 * Whether a pane closes: any one of several; the last only when it goes
 * back to a new session's home (`homeAfterLast`). The one rule `closePane`
 * follows, and what a pane's close button and menu item ask before they
 * offer it.
 */
export function canClosePane(state: WorkspaceState, pane: PaneKey): boolean {
  const panes = state.panes
  const shown = panes && paneByKey(panes, pane)
  if (!panes || !shown) return false
  return paneCount(panes) > 1 || homeAfterLast(state, itemIn(shown)) !== undefined
}

/**
 * Closes a pane; its neighbour takes the room, and a draft in it is let go,
 * typed in or not. The last pane cannot close: it goes back to a new
 * session's home under `draftId` (`homeAfterLast`), in its conversation's
 * channel. Showing a home already, nothing changes (`canClosePane`).
 */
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

/**
 * Moves a pane to a zone of another (`dropOutcome`, the layout the drag
 * previewed): the middle swaps the two; a side takes it there if the room
 * allows (`arrange`), and not at all if not.
 */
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

/**
 * The keyboard's move (`nudgePane` in the model), held to the same rule: a
 * swap is always taken; a pane stepping out into a column of its own only
 * where the room allows.
 */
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

/** Whether a pane can be moved that way: what the Move items ask before they offer it. */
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

/**
 * The panes' room changed — the window resized, a side column opened or
 * folded: every pane is held to the readable size again, its share
 * rebalanced where it must be (`fitted`). Where even that cannot fit them,
 * the layout stays as it is, and each pane's composer takes its compact form
 * rather than be clipped (`panes.css`).
 */
export function fitPanes(
  state: WorkspaceState,
  { room }: { room: { width: number; height: number } },
): WorkspaceState {
  if (!state.panes) return state
  const fit = fitted(state.panes, room)
  return fit ? withPanes(state, fit) : state
}

import { isAnyOf, type Action } from "@reduxjs/toolkit"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import {
  selectFocusedSessionId,
  selectInFront,
} from "../../../workspace/adapters/store/selectors"
import {
  paneIds,
  paneShowingItem,
  type WorkspaceState,
} from "../../../workspace/application/workspace-state"
import {
  paneItemOf,
  terminalItem,
  type PaneItem,
} from "../../../workspace/model/pane-item"
import { chatSessions, frontTab, leadTab, terminalTabs } from "../../model/project-tabs"
import { frontParked } from "../../model/parked-tabs"
import { parseQualifiedId } from "../../../workspace/model/gateway-id"
import type { IssuesState } from "./issues-store"
import {
  followed,
  placesActions,
  projectsGone,
  sessionsGone,
  sessionsRenamed,
  tabsOf,
  terminalsGone,
  type FollowedTarget,
  type PlacesState,
} from "./places-slice"

type Root = { workspace: WorkspaceState; issues: IssuesState }
type RootReducer = (state: Root | undefined, action: Action) => Root

const movesTabs = isAnyOf(
  placesActions.projectShown,
  placesActions.leadShown,
  placesActions.tabSelected,
  placesActions.tabClosed,
  placesActions.newTabAdded,
  placesActions.newTabChosen,
  placesActions.chatPicked,
  placesActions.chatPeeked,
  placesActions.tabParked,
  placesActions.parkedShown,
  placesActions.parkedHidden,
  placesActions.parkedUnparked,
  placesActions.splitToTab,
)

const opens = isAnyOf(
  workspaceActions.focusPane,
  workspaceActions.openSession,
  workspaceActions.openTerminal,
  workspaceActions.openedBeside,
  workspaceActions.openedTerminalBeside,
  workspaceActions.draftCreated,
  workspaceActions.widgetOpened,
  workspaceActions.channelOpened,
  workspaceActions.revealSession,
)

type Drawn =
  | { readonly kind: "lead"; readonly project: string }
  | { readonly kind: "chat"; readonly project: string; readonly sessionId: string }
  | { readonly kind: "terminal"; readonly project: string; readonly terminalId: string }

export function drawnConversation(places: PlacesState): Drawn | null {
  if (places.shown.kind !== "project") return null
  const project = places.shown.project
  const parked = frontParked(places.parking)
  if (parked?.tab.kind === "chat")
    return { kind: "chat", project: parked.project, sessionId: parked.tab.sessionId }
  if (parked?.tab.kind === "terminal")
    return {
      kind: "terminal",
      project: parked.project,
      terminalId: parked.tab.terminalId,
    }
  if (parked) return null
  const tabs = tabsOf(places, project)
  if (tabs.front === leadTab) return { kind: "lead", project }
  const tab = frontTab(tabs)
  if (tab?.kind === "chats" && tab.peek !== null)
    return { kind: "chat", project, sessionId: tab.peek }
  if (tab?.kind === "terminal")
    return { kind: "terminal", project, terminalId: tab.terminalId }
  return tab?.kind === "chat" ? { kind: "chat", project, sessionId: tab.sessionId } : null
}

function channelOfItem(workspace: WorkspaceState, item: string): string | undefined {
  if (Object.hasOwn(workspace.sessions, item)) return workspace.sessions[item]?.channelId
  if (Object.hasOwn(workspace.drafts, item)) return workspace.drafts[item]?.channelId
  return undefined
}

export function leadOf(workspace: WorkspaceState, project: string): string | undefined {
  const channel = workspace.channels.find((each) => each.id === project)
  return channel?.coordinatorOn === false ? undefined : channel?.coordinatorConversationId
}

function focusedPaneItem(root: Root): PaneItem | null {
  const inFront = selectInFront(root)
  return inFront ? paneItemOf(inFront) : null
}

function whereIs(workspace: WorkspaceState, item: PaneItem): FollowedTarget | null {
  if (item.kind === "session") {
    const project = channelOfItem(workspace, item.sessionId)
    if (project === undefined || !workspace.channels.some((each) => each.id === project))
      return null
    return {
      kind: "chat",
      project,
      lead: leadOf(workspace, project) === item.sessionId,
      sessionId: item.sessionId,
    }
  }
  if (item.kind === "terminal") {
    const project = Object.hasOwn(workspace.terminals, item.terminalId)
      ? workspace.terminals[item.terminalId]?.channelId
      : undefined
    if (project === undefined || !workspace.channels.some((each) => each.id === project))
      return null
    return { kind: "terminal", project, terminalId: item.terminalId }
  }
  return null
}

function withPlaces(root: Root, places: PlacesState): Root {
  return places === root.issues.places
    ? root
    : { ...root, issues: { ...root.issues, places } }
}

function showsIt(root: Root, drawn: Drawn): boolean {
  if (drawn.kind === "terminal") {
    const focused = focusedPaneItem(root)
    return focused?.kind === "terminal" && focused.terminalId === drawn.terminalId
  }
  const inFront = selectFocusedSessionId(root) ?? ""
  if (inFront === "") return false
  if (drawn.kind === "chat") return inFront === drawn.sessionId
  const lead = leadOf(root.workspace, drawn.project)
  return lead === undefined
    ? channelOfItem(root.workspace, inFront) === drawn.project
    : inFront === lead
}

function stillShown(root: Root, drawn: Drawn): boolean {
  if (drawn.kind === "terminal")
    return (
      root.workspace.panes !== null &&
      paneShowingItem(root.workspace.panes, terminalItem(drawn.terminalId)) !== undefined
    )
  const shown = paneIds(root.workspace.panes)
  if (drawn.kind === "chat") return shown.includes(drawn.sessionId)
  const lead = leadOf(root.workspace, drawn.project)
  return lead === undefined
    ? shown.some((item) => channelOfItem(root.workspace, item) === drawn.project)
    : shown.includes(lead)
}

function openDrawn(
  reducer: RootReducer,
  root: Root,
  drawn: Drawn,
  draftId: string | undefined,
): Root {
  if (showsIt(root, drawn)) return root
  if (drawn.kind === "terminal")
    return reducer(root, workspaceActions.openTerminal({ terminalId: drawn.terminalId }))
  if (drawn.kind === "lead")
    return reducer(
      root,
      workspaceActions.channelOpened({
        channelId: drawn.project,
        draftId: draftId ?? leadOf(root.workspace, drawn.project),
      }),
    )
  const listed =
    Object.hasOwn(root.workspace.sessions, drawn.sessionId) ||
    Object.hasOwn(root.workspace.drafts, drawn.sessionId)
  return reducer(
    root,
    listed
      ? workspaceActions.openSession({ sessionId: drawn.sessionId })
      : workspaceActions.draftCreated({
          draftId: drawn.sessionId,
          channelId: drawn.project,
          restore: false,
        }),
  )
}

function movedDrafts(before: WorkspaceState, after: WorkspaceState): Map<string, string> {
  const moved = new Map<string, string>()
  const byRaw = new Map<string, string>()
  for (const id of Object.keys(after.drafts))
    if (!Object.hasOwn(before.drafts, id)) byRaw.set(parseQualifiedId(id).rawId, id)
  if (byRaw.size === 0) return moved
  for (const id of Object.keys(before.drafts)) {
    if (Object.hasOwn(after.drafts, id) || Object.hasOwn(after.sessions, id)) continue
    const to = byRaw.get(parseQualifiedId(id).rawId)
    if (to !== undefined) moved.set(id, to)
  }
  return moved
}

function forgetGone(before: Root, after: Root): Root {
  let places = after.issues.places
  const workspace = after.workspace
  if (workspace.status === "ready" && workspace.channels !== before.workspace.channels)
    places = projectsGone(places, new Set(workspace.channels.map((each) => each.id)))
  if (workspace.drafts !== before.workspace.drafts) {
    const renamed = movedDrafts(before.workspace, workspace)
    if (renamed.size > 0) places = sessionsRenamed(places, renamed)
  }
  if (workspace.sessions !== before.workspace.sessions) {
    const gone = new Set(
      Object.values(places.projects)
        .flatMap(chatSessions)
        .filter(
          (id) =>
            Object.hasOwn(before.workspace.sessions, id) &&
            !Object.hasOwn(workspace.sessions, id) &&
            !Object.hasOwn(workspace.drafts, id),
        ),
    )
    if (gone.size > 0) places = sessionsGone(places, gone)
  }
  if (workspace.terminals !== before.workspace.terminals) {
    const gone = new Set(
      Object.values(places.projects)
        .flatMap(terminalTabs)
        .filter(
          (id) =>
            Object.hasOwn(before.workspace.terminals, id) &&
            !Object.hasOwn(workspace.terminals, id),
        ),
    )
    if (gone.size > 0) places = terminalsGone(places, gone)
  }
  return withPlaces(after, places)
}

function draftOf(action: Action): string | undefined {
  const payload = (action as { payload?: { draftId?: unknown } }).payload
  return typeof payload?.draftId === "string" ? payload.draftId : undefined
}

export function tabKeyOf(places: PlacesState): string | null {
  if (places.shown.kind !== "project") return null
  const parked = frontParked(places.parking)
  if (parked) return parked.key
  return `${places.shown.project}/${tabsOf(places, places.shown.project).front}`
}

function swapPanes(before: Root, after: Root): Root {
  const from = tabKeyOf(before.issues.places)
  const to = tabKeyOf(after.issues.places)
  if (from === to || to === null) return after
  const places = after.issues.places
  const tabPanes =
    from === null
      ? places.tabPanes
      : { ...places.tabPanes, [from]: before.workspace.panes }
  const restored = Object.hasOwn(tabPanes, to) ? (tabPanes[to] ?? null) : null
  const chrome = after.workspace.chrome
  const sidebar = chrome.sidebar.folded ? { open: false, folded: false } : chrome.sidebar
  return {
    ...after,
    workspace: { ...after.workspace, panes: restored, chrome: { ...chrome, sidebar } },
    issues: { ...after.issues, places: { ...places, tabPanes } },
  }
}

function splitOf(action: Action): PaneItem | null {
  if (workspaceActions.openedBeside.match(action))
    return { kind: "session", sessionId: action.payload.sessionId }
  if (workspaceActions.openedTerminalBeside.match(action))
    return { kind: "terminal", terminalId: action.payload.terminalId }
  if (workspaceActions.sessionDropped.match(action) && action.payload.zone !== "center")
    return { kind: "session", sessionId: action.payload.sessionId }
  return null
}

function newDraftBeside(action: Action, project: string): FollowedTarget | null {
  if (!workspaceActions.draftCreated.match(action)) return null
  const { beside, channelId, draftId } = action.payload
  if (beside === undefined || (channelId ?? project) !== project) return null
  return { kind: "chat", project, lead: false, sessionId: draftId }
}

function coordinatorAlone(state: Root, action: Action): Action {
  const drawn = drawnConversation(state.issues.places)
  if (drawn === null) return action
  const draft = drawn.kind === "lead" ? newDraftBeside(action, drawn.project) : null
  if (draft !== null) return placesActions.splitToTab(draft)
  const item = splitOf(action)
  if (item === null) return action
  const target = whereIs(state.workspace, item)
  if (target === null || target.project !== drawn.project) return action
  const toLead = target.kind === "chat" && target.lead
  if (drawn.kind === "lead" ? toLead : !toLead) return action
  return placesActions.splitToTab(target)
}

function projectTabs(reducer: RootReducer): RootReducer {
  return (state, given) => {
    const action = state?.issues === undefined ? given : coordinatorAlone(state, given)
    const reduced = reducer(state, action)
    if (state?.issues === undefined) return reduced
    const gone = forgetGone(state, reduced)
    const next = movesTabs(action) ? swapPanes(state, gone) : gone
    const drawnBefore = drawnConversation(state.issues.places)
    const drawn = drawnConversation(next.issues.places)
    const focused = focusedPaneItem(next)
    const paneMoved = selectInFront(next) !== selectInFront(state)
    const opened =
      opens(action) || (workspaceActions.channelMade.match(action) && paneMoved)
    if (opened && !movesTabs(action)) {
      if (drawn !== null && stillShown(next, drawn)) return next
    } else if (movesTabs(action) || next !== reduced) {
      return drawn ? openDrawn(reducer, next, drawn, draftOf(action)) : next
    } else if (drawnBefore === null) return next
    else if (drawn !== null && stillShown(next, drawn)) return next
    else if (!paneMoved && next.workspace.panes === state.workspace.panes) return next
    return withPlaces(
      next,
      followed(next.issues.places, focused ? whereIs(next.workspace, focused) : null),
    )
  }
}

export function withProjectTabs<R>(reducer: R): R {
  return projectTabs(reducer as unknown as RootReducer) as unknown as R
}

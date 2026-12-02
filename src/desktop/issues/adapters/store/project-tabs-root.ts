import { isAnyOf, type Action } from "@reduxjs/toolkit"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import {
  selectFocusedSessionId,
  selectInFront,
} from "../../../workspace/adapters/store/selectors"
import {
  paneIds,
  type WorkspaceState,
} from "../../../workspace/application/workspace-state"
import { chatSessions, frontTab, leadTab } from "../../model/project-tabs"
import { parseQualifiedId } from "../../../workspace/model/gateway-id"
import type { IssuesState } from "./issues-store"
import {
  followed,
  placesActions,
  projectsGone,
  sessionsGone,
  sessionsRenamed,
  tabsOf,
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

export function drawnConversation(places: PlacesState): Drawn | null {
  if (places.shown.kind !== "project") return null
  const project = places.shown.project
  const tabs = tabsOf(places, project)
  if (tabs.front === leadTab) return { kind: "lead", project }
  const tab = frontTab(tabs)
  if (tab?.kind === "chats" && tab.peek !== null)
    return { kind: "chat", project, sessionId: tab.peek }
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

function whereIs(workspace: WorkspaceState, item: string) {
  const project = channelOfItem(workspace, item)
  if (project === undefined || !workspace.channels.some((each) => each.id === project))
    return null
  return { project, lead: leadOf(workspace, project) === item, sessionId: item }
}

function withPlaces(root: Root, places: PlacesState): Root {
  return places === root.issues.places
    ? root
    : { ...root, issues: { ...root.issues, places } }
}

function showsIt(root: Root, drawn: Drawn): boolean {
  const inFront = selectFocusedSessionId(root) ?? ""
  if (inFront === "") return false
  if (drawn.kind === "chat") return inFront === drawn.sessionId
  const lead = leadOf(root.workspace, drawn.project)
  return lead === undefined
    ? channelOfItem(root.workspace, inFront) === drawn.project
    : inFront === lead
}

function stillShown(root: Root, drawn: Drawn): boolean {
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
  if (drawn.kind === "lead")
    return reducer(
      root,
      workspaceActions.channelOpened({ channelId: drawn.project, draftId }),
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
  return withPlaces(after, places)
}

function draftOf(action: Action): string | undefined {
  const payload = (action as { payload?: { draftId?: unknown } }).payload
  return typeof payload?.draftId === "string" ? payload.draftId : undefined
}

function projectTabs(reducer: RootReducer): RootReducer {
  return (state, action) => {
    const reduced = reducer(state, action)
    if (state?.issues === undefined) return reduced
    const next = forgetGone(state, reduced)
    const drawnBefore = drawnConversation(state.issues.places)
    const drawn = drawnConversation(next.issues.places)
    const session = selectFocusedSessionId(next)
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
      followed(next.issues.places, session ? whereIs(next.workspace, session) : null),
    )
  }
}

export function withProjectTabs<R>(reducer: R): R {
  return projectTabs(reducer as unknown as RootReducer) as unknown as R
}

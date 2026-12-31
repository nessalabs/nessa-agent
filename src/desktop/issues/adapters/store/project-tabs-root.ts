import {
  hasHome,
  homeOf,
  mayOpen,
  placeOfProject,
  projectOfPlace,
} from "../../model/space"
import { createSelector, isAnyOf, type Action } from "@reduxjs/toolkit"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import {
  selectFocusedSessionId,
  selectInFront,
} from "../../../workspace/adapters/store/selectors"
import {
  chatHolding,
  defaultChannelOf,
  isDefaultChannel,
  paneIds,
  paneShowingItem,
  windowWidget,
  withPanes,
  type WorkspaceState,
  sessionOf,
} from "../../../workspace/application/workspace-state"
import {
  pageItem,
  paneItemKey,
  paneItemOf,
  terminalItem,
  type PaneItem,
} from "../../../workspace/model/pane-item"
import {
  heldPages,
  layoutAt,
  onePlaceEach,
  pagesOf,
  projectOfKey,
  tabIdOf,
  type HeldPages,
  type PaneHomes,
} from "../../model/page-panes"
import {
  borrowsPanes,
  chatSessions,
  hasNewChat,
  leadTab,
  terminalTabs,
} from "../../model/project-tabs"
import { canPark } from "../../model/parked-tabs"
import type { ArtifactAsk } from "../../../workspace/model/artifacts"
import {
  focusPane,
  paneCount,
  panesOf,
  paneByKey,
  paneShowing,
  type PaneKey,
  removePane,
  singlePane,
  type PaneLayout,
} from "../../../split-panes/model/pane-layout"
import {
  DEFAULT_CHANNEL_ID,
  parseQualifiedId,
  qualifyEntityId,
} from "../../../workspace/model/gateway-id"
import {
  canClosePane,
  draftShown,
  namesUnread,
} from "../../../workspace/application/usecases/panes"
import type { IssuesState } from "./issues-store"
import {
  chatPlace,
  followed,
  followedTab,
  frontsUnheld,
  handedOn,
  pageClosed,
  openPages,
  pageProject,
  pagesWithHolders,
  placesActions,
  projectsGone,
  sessionsGone,
  parkedSessions,
  parkedTerminals,
  sessionsRenamed,
  shownTab,
  terminalsGone,
  waitingLetIn,
  type FollowedTarget,
  type PlacesState,
  without,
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
  placesActions.appTabOpened,
  placesActions.appClosed,
  placesActions.artifactOpened,
  placesActions.artifactChatShown,
  placesActions.artifactChatHidden,
)

const opens = isAnyOf(
  workspaceActions.focusPane,
  workspaceActions.openSession,
  workspaceActions.openTerminal,
  workspaceActions.openApp,
  workspaceActions.openedBeside,
  workspaceActions.openedTerminalBeside,
  workspaceActions.openedAppBeside,
  workspaceActions.openPage,
  workspaceActions.openedPageBeside,
  workspaceActions.pageDropped,
  workspaceActions.draftCreated,
  workspaceActions.widgetOpened,
  workspaceActions.channelOpened,
  workspaceActions.revealSession,
)

const namesItsTab = isAnyOf(
  placesActions.tabSelected,
  placesActions.browserOpened,
  placesActions.appTabOpened,
  placesActions.newTabChosen,
  placesActions.parkedUnparked,
  placesActions.parkedShown,
)

const leavesPanes = isAnyOf(
  placesActions.appTabOpened,
  placesActions.appClosed,
  placesActions.paneParked,
)

const closesPane = isAnyOf(workspaceActions.paneClosed, workspaceActions.closeInFront)

type Drawn =
  | { readonly kind: "lead"; readonly project: string }
  | {
      readonly kind: "chat"
      readonly project: string
      readonly sessionId: string
      readonly about?: ArtifactAsk
    }
  | { readonly kind: "terminal"; readonly project: string; readonly terminalId: string }
  | { readonly kind: "page"; readonly project: string; readonly pageId: string }

export function drawnConversation(places: PlacesState): Drawn | null {
  const shown = shownTab(places)
  if (shown === null) return null
  const { project, tab } = shown
  if (tab === null) {
    const home = homeOf(project)
    return home === "lead" || home === "none" ? { kind: "lead", project } : null
  }
  if (tab.kind === "chats" && tab.peek !== null)
    return { kind: "chat", project, sessionId: tab.peek }
  if (tab.kind === "artifact") {
    const { sessionId, shown } = tab.chat
    if (!shown || sessionId === null) return null
    const { artifactId, version } = tab.file
    return hasNewChat(tab)
      ? { kind: "chat", project, sessionId, about: { artifactId, version } }
      : { kind: "chat", project, sessionId }
  }
  if (tab.kind === "terminal")
    return { kind: "terminal", project, terminalId: tab.terminalId }
  if (tab.kind === "browser") return { kind: "page", project, pageId: tab.id }
  return tab.kind === "chat" ? { kind: "chat", project, sessionId: tab.sessionId } : null
}

function channelOfItem(workspace: WorkspaceState, item: string): string | undefined {
  if (Object.hasOwn(workspace.sessions, item)) return workspace.sessions[item]?.channelId
  if (Object.hasOwn(workspace.drafts, item)) return workspace.drafts[item]?.channelId
  return undefined
}

export function channelOfPlace({ workspace, issues }: Root, place: string): string {
  return projectOfPlace(place, issues.places.appProjects) ?? defaultChannelOf(workspace)
}

export function shownChannel(root: Root): string | undefined {
  const { shown } = root.issues.places
  if (shown.kind === "page") return shown.project
  return shown.kind === "project" ? channelOfPlace(root, shown.project) : undefined
}

export function channelOfDraft(
  { appProjects }: PlacesState,
  place: string,
  sessionId: string,
): string {
  return (
    projectOfPlace(place, appProjects) ??
    qualifyEntityId(parseQualifiedId(sessionId).gatewayId, DEFAULT_CHANNEL_ID)
  )
}

export function leadOf(
  { channels }: Pick<WorkspaceState, "channels">,
  project: string,
): string | undefined {
  const channel = channels.find((each) => each.id === project)
  return channel?.coordinatorOn === false ? undefined : channel?.coordinatorConversationId
}

function focusedPaneItem(root: Root): PaneItem | null {
  const inFront = selectInFront(root)
  return inFront ? paneItemOf(inFront) : null
}

function homesOf(root: Root): PaneHomes {
  return {
    front: tabKeyOf(root.issues.places),
    panes: root.workspace.panes,
    layouts: root.workspace.tabLayouts,
  }
}

export const selectHeldPages = createSelector(
  [
    (root: Root) => tabKeyOf(root.issues.places),
    (root: Root) => root.workspace.panes,
    (root: Root) => root.workspace.tabLayouts,
  ],
  (front, panes, layouts): HeldPages => heldPages({ front, panes, layouts }),
)

function whereIs({ workspace, issues }: Root, item: PaneItem): FollowedTarget | null {
  if (item.kind === "page") {
    const project = pageProject(issues.places, item.pageId)
    return project === null ? null : { kind: "page", project, pageId: item.pageId }
  }
  if (item.kind === "session") {
    const project = channelOfItem(workspace, item.sessionId)
    const place = chatPlace(issues.places, item.sessionId)
    const lead = project !== undefined && leadOf(workspace, project) === item.sessionId
    if (!lead && place !== null && homeOf(place) === "app")
      return { kind: "chat", project: place, lead, sessionId: item.sessionId }
    if (
      project === undefined ||
      isDefaultChannel(project) ||
      !workspace.channels.some((each) => each.id === project)
    )
      return null
    const home = placeOfProject(project, issues.places.appProjects)
    return {
      kind: "chat",
      project: home,
      lead: lead && home === project,
      sessionId: item.sessionId,
    }
  }
  if (item.kind === "terminal") {
    const project = Object.hasOwn(workspace.terminals, item.terminalId)
      ? workspace.terminals[item.terminalId]?.channelId
      : undefined
    if (
      project === undefined ||
      isDefaultChannel(project) ||
      !workspace.channels.some((each) => each.id === project)
    )
      return null
    return {
      kind: "terminal",
      project: placeOfProject(project, issues.places.appProjects),
      terminalId: item.terminalId,
    }
  }
  return null
}

function withPlaces(root: Root, places: PlacesState): Root {
  return places === root.issues.places
    ? root
    : { ...root, issues: { ...root.issues, places } }
}

function showsIt(root: Root, drawn: Drawn): boolean {
  if (drawn.kind === "page") {
    const focused = focusedPaneItem(root)
    return focused?.kind === "page" && focused.pageId === drawn.pageId
  }
  if (drawn.kind === "terminal") {
    const focused = focusedPaneItem(root)
    return focused?.kind === "terminal" && focused.terminalId === drawn.terminalId
  }
  const inFront = selectFocusedSessionId(root) ?? ""
  if (inFront === "") return false
  if (drawn.kind === "chat")
    return inFront === chatHolding(root.workspace, drawn.sessionId)
  const lead = leadOf(root.workspace, drawn.project)
  return lead === undefined
    ? channelOfItem(root.workspace, inFront) === drawn.project
    : inFront === lead
}

function stillShown(root: Root, drawn: Drawn): boolean {
  if (drawn.kind === "page")
    return (
      root.workspace.panes !== null &&
      paneShowingItem(root.workspace.panes, pageItem(drawn.pageId)) !== undefined
    )
  if (drawn.kind === "terminal")
    return (
      root.workspace.panes !== null &&
      paneShowingItem(root.workspace.panes, terminalItem(drawn.terminalId)) !== undefined
    )
  const shown = paneIds(root.workspace.panes)
  if (drawn.kind === "chat")
    return shown.includes(chatHolding(root.workspace, drawn.sessionId))
  const lead = leadOf(root.workspace, drawn.project)
  return lead === undefined
    ? shown.some((item) => channelOfItem(root.workspace, item) === drawn.project)
    : shown.includes(lead)
}

const isListed = (workspace: WorkspaceState, sessionId: string): boolean =>
  sessionOf(workspace, sessionId) !== undefined ||
  Object.hasOwn(workspace.drafts, sessionId)

function openDrawn(
  reducer: RootReducer,
  root: Root,
  drawn: Drawn,
  draftId: string | undefined,
): Root {
  if (showsIt(root, drawn)) return root
  if (drawn.kind === "page")
    return reducer(root, workspaceActions.openPage({ pageId: drawn.pageId }))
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
  return reducer(
    root,
    isListed(root.workspace, drawn.sessionId)
      ? workspaceActions.openSession({ sessionId: drawn.sessionId })
      : workspaceActions.draftCreated({
          draftId: drawn.sessionId,
          channelId: channelOfDraft(root.issues.places, drawn.project, drawn.sessionId),
          restore: false,
          ...(drawn.about ? { about: drawn.about } : {}),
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
  if (
    workspace.sessions !== before.workspace.sessions ||
    workspace.sideChats !== before.workspace.sideChats
  ) {
    const gone = new Set(
      [
        ...Object.values(places.projects).flatMap(chatSessions),
        ...parkedSessions(places),
      ].filter(
        (id) =>
          sessionOf(before.workspace, id) !== undefined &&
          sessionOf(workspace, id) === undefined &&
          !Object.hasOwn(workspace.drafts, id),
      ),
    )
    if (gone.size > 0) places = sessionsGone(places, gone)
  }
  if (workspace.terminals !== before.workspace.terminals) {
    const gone = new Set(
      [
        ...Object.values(places.projects).flatMap(terminalTabs),
        ...parkedTerminals(places),
      ].filter(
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
  return shownTab(places)?.key ?? null
}

function liveLayout(
  layout: PaneLayout | null,
  workspace: WorkspaceState,
): PaneLayout | null {
  if (layout === null) return null
  let kept = layout
  for (const pane of panesOf(layout)) {
    const item = paneItemOf(pane.item)
    const gone =
      item?.kind === "session" &&
      !Object.hasOwn(workspace.sessions, item.sessionId) &&
      !Object.hasOwn(workspace.drafts, item.sessionId)
    if (!gone) continue
    if (paneCount(kept) === 1) return null
    kept = removePane(kept, pane.key)
  }
  return kept
}

export function placeKeys(places: PlacesState): ReadonlySet<string> {
  const keys = new Set<string>()
  for (const [project, tabs] of Object.entries(places.projects)) {
    keys.add(`${project}/${leadTab}`)
    for (const tab of tabs.tabs) keys.add(`${project}/${tab.id}`)
  }
  for (const each of places.parking.parked) keys.add(each.key)
  return keys
}

function movedTo(
  key: string,
  was: ReadonlySet<string>,
  now: ReadonlySet<string>,
): string | null {
  const id = tabIdOf(key)
  if (id === leadTab || now.has(key)) return null
  const arrived = [...now].filter((each) => !was.has(each) && tabIdOf(each) === id)
  return arrived.length === 1 ? (arrived[0] ?? null) : null
}

export function followLayouts(
  layouts: WorkspaceState["tabLayouts"],
  was: ReadonlySet<string>,
  now: ReadonlySet<string>,
): WorkspaceState["tabLayouts"] {
  let changed = false
  const next: Record<string, PaneLayout | null> = {}
  for (const [key, layout] of Object.entries(layouts)) {
    if (now.has(key)) {
      next[key] = layout
      continue
    }
    changed = true
    const into = movedTo(key, was, now)
    if (into !== null && !Object.hasOwn(layouts, into)) next[into] = layout
  }
  return changed ? next : layouts
}

function changeTab(
  after: Root,
  workspace: WorkspaceState,
  now: ReadonlySet<string>,
  leaving: { readonly key: string | null; readonly layout: PaneLayout | null },
  to: string | null,
  shown: (saved: PaneLayout | null) => PaneLayout | null,
): Root {
  const tabLayouts =
    leaving.key !== null && now.has(leaving.key)
      ? { ...workspace.tabLayouts, [leaving.key]: leaving.layout }
      : workspace.tabLayouts
  const saved =
    to !== null && Object.hasOwn(tabLayouts, to)
      ? liveLayout(tabLayouts[to] ?? null, workspace)
      : null
  const chrome = workspace.chrome
  const sidebar = chrome.sidebar.folded ? { open: false, folded: false } : chrome.sidebar
  return {
    ...after,
    workspace: withPanes(
      { ...workspace, tabLayouts, chrome: { ...chrome, sidebar } },
      shown(saved),
    ),
  }
}

function swapPanes(before: Root, after: Root): Root {
  const was = placeKeys(before.issues.places)
  const now = placeKeys(after.issues.places)
  const held = followLayouts(after.workspace.tabLayouts, was, now)
  const from = tabKeyOf(before.issues.places)
  const to = tabKeyOf(after.issues.places)
  const workspace =
    held === after.workspace.tabLayouts
      ? after.workspace
      : { ...after.workspace, tabLayouts: held }
  if (from === to || (from !== null && to !== null && movedTo(from, was, now) === to))
    return workspace === after.workspace ? after : { ...after, workspace }
  const leaving = { key: from, layout: before.workspace.panes }
  if (to === null) {
    const tabLayouts =
      from !== null && now.has(from)
        ? { ...workspace.tabLayouts, [from]: before.workspace.panes }
        : workspace.tabLayouts
    return { ...after, workspace: { ...workspace, tabLayouts } }
  }
  return changeTab(after, workspace, now, leaving, to, (saved) => saved)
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

function newDraftBeside(
  { workspace, issues }: Root,
  action: Action,
  project: string,
): FollowedTarget | null {
  if (!workspaceActions.draftCreated.match(action)) return null
  const { beside, channelId, draftId, model, restore } = action.payload
  if (beside === undefined) return null
  const home = placeOfProject(channelId ?? project, issues.places.appProjects)
  if (home !== project) return null
  const sessionId = draftShown(workspace, { draftId, channelId, model, restore })
  return sessionId === null ? null : { kind: "chat", project, lead: false, sessionId }
}

function besidePage(state: Root, action: Action, project: string): Action {
  const panes = state.workspace.panes
  const beside = (panes ? panesOf(panes) : []).flatMap((pane) => {
    const item = paneItemOf(pane.item)
    const at = item && item.kind !== "page" ? whereIs(state, item) : null
    return at?.project === project ? [at.kind === "chat" && at.lead] : []
  })
  if (beside.length === 0) return action
  const draft = newDraftBeside(state, action, project)
  const item = splitOf(action)
  const target = draft ?? (item ? whereIs(state, item) : null)
  if (target === null || target.project !== project) return action
  const lead = target.kind === "chat" && target.lead
  return beside.some((each) => each !== lead) ? placesActions.splitToTab(target) : action
}

function coordinatorAlone(state: Root, action: Action): Action {
  const drawn = drawnConversation(state.issues.places)
  if (drawn === null) return action
  if (drawn.kind === "page") return besidePage(state, action, drawn.project)
  const draft =
    drawn.kind === "lead" ? newDraftBeside(state, action, drawn.project) : null
  if (draft !== null) return placesActions.splitToTab(draft)
  const item = splitOf(action)
  if (item === null) return action
  const target = whereIs(state, item)
  if (target === null || target.project !== drawn.project) return action
  const toLead = target.kind === "chat" && target.lead
  if (drawn.kind === "lead" ? toLead : !toLead) return action
  return placesActions.splitToTab(target)
}

export function splitStays(state: Root, sessionId: string): boolean {
  const split = workspaceActions.openedBeside({ sessionId, room: undefined })
  return placedByTab(state, coordinatorAlone(state, split)) === split
}

const opensApp = isAnyOf(workspaceActions.openApp, workspaceActions.openedAppBeside)

function inItsOwnPlace(action: Action): Action {
  if (workspaceActions.openedAppBeside.match(action))
    return workspaceActions.openApp(action.payload)
  if (workspaceActions.openedPageBeside.match(action))
    return workspaceActions.openPage({ pageId: action.payload.pageId })
  if (workspaceActions.openedBeside.match(action))
    return workspaceActions.openSession({ sessionId: action.payload.sessionId })
  if (workspaceActions.openedTerminalBeside.match(action))
    return workspaceActions.openTerminal({ terminalId: action.payload.terminalId })
  if (workspaceActions.draftCreated.match(action)) {
    const { beside: _, target: __, room: ___, ...draft } = action.payload
    return workspaceActions.draftCreated(draft)
  }
  return action
}

function placedByTab(state: Root, action: Action): Action {
  const shown = shownTab(state.issues.places)
  if (shown?.tab?.kind === "artifact") return inItsOwnPlace(action)
  return shown !== null && workspaceActions.openApp.match(action)
    ? workspaceActions.openedAppBeside(action.payload)
    : action
}

function closedWith(state: Root, action: Action): Root {
  const key = placesActions.tabClosed.match(action)
    ? `${action.payload.project}/${action.payload.tab}`
    : placesActions.parkedClosed.match(action)
      ? action.payload.key
      : null
  if (key === null || !placeKeys(state.issues.places).has(key)) return state
  const pages = pagesOf(layoutAt(homesOf(state), key))
  return withPlaces(
    state,
    pages
      .filter((page) => page !== tabIdOf(key))
      .reduce((places, page) => pageClosed(places, page), state.issues.places),
  )
}

function settled(before: Root, after: Root, action: Action): Root {
  if (
    before.issues.places === after.issues.places &&
    before.workspace.panes === after.workspace.panes &&
    before.workspace.tabLayouts === after.workspace.tabLayouts
  )
    return after
  const shown = new Set(pagesOf(after.workspace.panes))
  const closed = closesPane(action)
    ? pagesOf(before.workspace.panes).filter((page) => !shown.has(page))
    : []
  const open = closed.reduce(
    (places, page) => pageClosed(places, page),
    after.issues.places,
  )
  const homes = onePlaceEach(
    {
      front: tabKeyOf(open),
      panes: after.workspace.panes,
      layouts:
        closed.length === 0
          ? after.workspace.tabLayouts
          : followLayouts(
              after.workspace.tabLayouts,
              placeKeys(after.issues.places),
              placeKeys(open),
            ),
    },
    openPages(open),
  )
  const places = pagesWithHolders(open, heldPages(homes))
  const next = withPlaces(after, places)
  return homes.panes === next.workspace.panes &&
    homes.layouts === next.workspace.tabLayouts
    ? next
    : {
        ...next,
        workspace: {
          ...next.workspace,
          panes: homes.panes,
          tabLayouts: homes.layouts,
        },
      }
}

function keepingPages(reducer: RootReducer): RootReducer {
  return (state, action) => {
    if (state?.issues === undefined) return reducer(state, action)
    const before = closedWith(state, action)
    return settled(before, reducer(before, action), action)
  }
}

function onlyChat(layout: PaneLayout | null, sessionId: string): PaneLayout | null {
  if (layout === null || paneCount(layout) === 1) return layout
  return singlePane(paneItemKey({ kind: "session", sessionId }))
}

function withArtifactPanes(root: Root): Root {
  const { places } = root.issues
  const { panes, tabLayouts } = root.workspace
  const front = tabKeyOf(places)
  let drawn = panes
  let layouts = tabLayouts
  for (const [project, { tabs }] of Object.entries(places.projects))
    for (const tab of tabs) {
      if (tab.kind !== "artifact") continue
      const { shown, sessionId } = tab.chat
      const key = `${project}/${tab.id}`
      const kept = (layout: PaneLayout | null) =>
        shown && sessionId !== null ? onlyChat(layout, sessionId) : null
      if (key === front) drawn = kept(drawn)
      const saved = layouts[key] ?? null
      if (kept(saved) !== saved) layouts = { ...layouts, [key]: kept(saved) }
    }
  if (drawn === panes && layouts === tabLayouts) return root
  return {
    ...root,
    workspace: withPanes({ ...root.workspace, tabLayouts: layouts }, drawn),
  }
}

const showsArtifact = (root: Root): boolean =>
  shownTab(root.issues.places)?.tab?.kind === "artifact"

const drops = isAnyOf(workspaceActions.sessionDropped, workspaceActions.pageDropped)

function splitsArtifactChat(before: Root, action: Action, after: Root): boolean {
  return (
    drops(action) && showsArtifact(before) && paneCountOf(after) > paneCountOf(before)
  )
}

const paneCountOf = ({ workspace: { panes } }: Root) => (panes ? paneCount(panes) : 0)

function projectTabs(reducer: RootReducer): RootReducer {
  const reduce: RootReducer = (held, given) => {
    const shown = held?.issues === undefined ? null : shownTab(held.issues.places)
    const state =
      held !== undefined &&
      shown !== null &&
      homeOf(shown.project) === "lead" &&
      opensApp(given) &&
      drawnConversation(held.issues.places) === null
        ? reduce(
            held,
            placesActions.leadShown({
              project: shown.project,
              draftId: given.payload.draftId,
            }),
          )
        : held
    const action =
      state?.issues === undefined
        ? given
        : placedByTab(state, coordinatorAlone(state, given))
    if (
      state?.issues !== undefined &&
      workspaceActions.draftCreated.match(action) &&
      namesUnread(state.workspace, action.payload.channelId)
    )
      return state
    const reduced = reducer(state, action)
    if (state?.issues === undefined) return reduced
    if (splitsArtifactChat(state, action, reduced)) return state
    const forgot = forgetGone(state, reduced)
    const gone =
      namesItsTab(action) || forgot.issues.places === state.issues.places
        ? forgot
        : withPlaces(
            forgot,
            frontsUnheld(forgot.issues.places, heldPages(homesOf(state))),
          )
    const next = swapPanes(state, gone)
    if (
      leavesPanes(action) &&
      tabKeyOf(state.issues.places) === tabKeyOf(next.issues.places)
    )
      return next
    const drawnBefore = drawnConversation(state.issues.places)
    const drawn = drawnConversation(next.issues.places)
    if (workspaceActions.activeWorkspaceChanged.match(action) && showsArtifact(next))
      return drawn ? openDrawn(reducer, next, drawn, undefined) : next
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
    if (closesPane(action) && drawn !== null) {
      const seen = itemsOf(state.workspace.panes)
      const heir = leftBeside(next, drawn.project, seen)
      const places = handedOn(next.issues.places, heir.at)
      return carryPanes(next, withPlaces(next, places), heir.split)
    }
    const moved = withPlaces(
      next,
      followed(next.issues.places, focused ? whereIs(next, focused) : null),
    )
    return followPanes(state, next, moved, focused)
  }
  return (held, action) => {
    const after = reduce(held, action)
    return after === held || after.issues === undefined ? after : withArtifactPanes(after)
  }
}

const itemsOf = (panes: PaneLayout | null): readonly string[] =>
  panes ? panesOf(panes).map((pane) => pane.item) : []

interface Heir {
  readonly at: FollowedTarget | null
  readonly split: PaneLayout | null
}

function leftBeside(root: Root, project: string, seen: readonly string[]): Heir {
  const items = [
    focusedPaneItem(root),
    ...itemsOf(root.workspace.panes).map((item) => paneItemOf(item)),
  ]
  const heirs = items.flatMap((item) => {
    const at = item ? placeBeside(root, item, project) : null
    return item && at ? [{ at, ...ownSplit(root, item, at, seen) }] : []
  })
  const here = heirs.filter(({ at }) => at.project === project)
  const free = [...here, ...heirs].find(({ split }) => split === null)
  if (free) return free
  const taken = here[0] ?? heirs[0]
  return taken
    ? { at: { ...taken.at, project: taken.home }, split: taken.split }
    : { at: null, split: null }
}

function ownSplit(
  root: Root,
  item: PaneItem,
  at: FollowedTarget,
  seen: readonly string[],
): { readonly home: string; readonly split: PaneLayout | null } {
  const id = followedTab(root.issues.places, at)?.id ?? leadTab
  const { workspace } = root
  const front = tabKeyOf(root.issues.places)
  const left = itemsOf(workspace.panes)
  const closed = seen.filter((each) => !left.includes(each))
  for (const [key, saved] of Object.entries(workspace.tabLayouts)) {
    if (key === front || tabIdOf(key) !== id) continue
    const home = projectOfKey(key)
    if (id === leadTab && home !== at.project) continue
    const split = liveLayout(saved, workspace)
    const pane = split && paneShowingItem(split, item)
    if (!split || !pane) continue
    if (itemsOf(split).some((each) => !seen.includes(each)))
      return {
        home,
        split: closed.reduce<PaneLayout | null>(leftBehind, focusPane(split, pane.key)),
      }
  }
  return { home: at.project, split: null }
}

function placeBeside(root: Root, item: PaneItem, project: string): FollowedTarget | null {
  const at = whereIs(root, item)
  const { places } = root.issues
  if (at !== null && (hasHome(project) || (at.kind === "chat" && at.lead))) return at
  if (item.kind === "session" && mayOpen(project, "chat", places))
    return { kind: "chat", project, lead: false, sessionId: item.sessionId }
  if (
    item.kind === "terminal" &&
    Object.hasOwn(root.workspace.terminals, item.terminalId) &&
    mayOpen(project, "terminal", places)
  )
    return { kind: "terminal", project, terminalId: item.terminalId }
  return at
}

function leftBehind(panes: PaneLayout | null, item: string): PaneLayout | null {
  const pane = panes ? paneShowing(panes, item) : undefined
  if (!panes || !pane) return panes
  return paneCount(panes) === 1 ? null : removePane(panes, pane.key)
}

function followPanes(
  before: Root,
  shown: Root,
  after: Root,
  focused: PaneItem | null,
): Root {
  const from = tabKeyOf(shown.issues.places)
  const to = tabKeyOf(after.issues.places)
  if (from === null || from === to || focused === null) return after
  if (to !== null && projectOfKey(from) === projectOfKey(to)) return after
  const now = placeKeys(after.issues.places)
  const workspace = {
    ...after.workspace,
    tabLayouts: followLayouts(
      after.workspace.tabLayouts,
      placeKeys(shown.issues.places),
      now,
    ),
  }
  const item = paneItemKey(focused)
  const leaving = { key: from, layout: leftBehind(before.workspace.panes, item) }
  return changeTab(after, workspace, now, leaving, to, (saved) =>
    saved !== null && paneShowing(saved, item) ? saved : singlePane(item),
  )
}

function carryPanes(before: Root, after: Root, split: PaneLayout | null): Root {
  const from = tabKeyOf(before.issues.places)
  const layouts = followLayouts(
    from === null || from === tabKeyOf(after.issues.places)
      ? after.workspace.tabLayouts
      : without(after.workspace.tabLayouts, from),
    placeKeys(before.issues.places),
    placeKeys(after.issues.places),
  )
  return {
    ...after,
    workspace: withPanes(
      { ...after.workspace, tabLayouts: layouts },
      split ?? before.workspace.panes,
    ),
  }
}

const namesPlace = isAnyOf(
  placesActions.projectShown,
  placesActions.leadShown,
  placesActions.tabSelected,
  placesActions.tabClosed,
  placesActions.newTabAdded,
  placesActions.newTabChosen,
  placesActions.chatPicked,
  placesActions.chatPeeked,
  placesActions.browserOpened,
  placesActions.pageAdded,
  placesActions.artifactOpened,
)

function inAppPlace(places: PlacesState, action: Action): Action {
  if (places.appProjects.length === 0) return action
  if (
    placesActions.taskOpened.match(action) ||
    placesActions.taskTabOpened.match(action)
  ) {
    const { project } = action.payload
    return placeOfProject(project, places.appProjects) === project
      ? action
      : placesActions.allPageShown(action.payload)
  }
  if (!namesPlace(action)) return action
  const project = placeOfProject(action.payload.project, places.appProjects)
  return project === action.payload.project
    ? action
    : Object.assign({}, action, { payload: { ...action.payload, project } })
}

function placingApps(reducer: RootReducer): RootReducer {
  return (state, action) =>
    reducer(
      state,
      state?.issues === undefined ? action : inAppPlace(state.issues.places, action),
    )
}

function lastPaneIsItsTab(state: Root, action: Action): Action {
  if (!closesPane(action)) return action
  const { panes, content } = state.workspace
  const shown = shownTab(state.issues.places)
  const { tab, project, parked } = shown ?? {}
  if (!panes || !project || (tab?.kind !== "chat" && tab?.kind !== "terminal"))
    return action
  const pane = workspaceActions.paneClosed.match(action)
    ? action.payload.pane
    : panes.focused
  if (
    paneCount(panes) > 1 ||
    (workspaceActions.closeInFront.match(action) && windowWidget(content) !== null) ||
    !canClosePane(state.workspace, pane)
  )
    return action
  return parked
    ? placesActions.parkedClosed({ key: parked.key })
    : placesActions.tabClosed({ project, tab: tab.id, draftId: draftOf(action) ?? "" })
}

export function parkedPane(root: Root, pane: PaneKey): Action | null {
  const { panes } = root.workspace
  const shown = shownTab(root.issues.places)
  const at = panes ? paneByKey(panes, pane) : undefined
  if (!panes || !shown || !at || borrowsPanes(shown.tab)) return null
  const { project, tab, parked } = shown
  if (paneCount(panes) === 1)
    return !parked && canPark(tab ?? undefined) && tab
      ? placesActions.tabParked({ project, tab: tab.id })
      : null
  const item = paneItemOf(at.item)
  const place = item ? placeBeside(root, item, project) : null
  if (
    place?.project !== project ||
    (item?.kind === "session" && !Object.hasOwn(root.workspace.sessions, item.sessionId))
  )
    return null
  const own = followedTab(root.issues.places, place)
  return own && mayOpen(project, own.kind, root.issues.places)
    ? placesActions.paneParked({ project, pane, tab: own, draftId: "" })
    : null
}

function parkingPanes(reducer: RootReducer): RootReducer {
  return (state, action) => {
    if (!placesActions.paneParked.match(action)) return reducer(state, action)
    const { pane } = action.payload
    return reducer(reducer(state, workspaceActions.paneClosed({ pane })), action)
  }
}

function closingTabs(reducer: RootReducer): RootReducer {
  return (state, action) =>
    reducer(state, state?.issues === undefined ? action : lastPaneIsItsTab(state, action))
}

function viewOf({ workspace, issues }: Root): string {
  const { places } = issues
  return JSON.stringify([places.shown, tabKeyOf(places), workspace.content])
}

function countingMoves(reducer: RootReducer): RootReducer {
  return (state, action) => {
    const next = reducer(state, action)
    if (state?.issues === undefined) return next
    const { places } = next.issues
    if (
      (places === state.issues.places &&
        next.workspace.content === state.workspace.content) ||
      viewOf(state) === viewOf(next)
    )
      return next
    return withPlaces(next, { ...places, moves: places.moves + 1 })
  }
}

function lettingIn(reducer: RootReducer): RootReducer {
  return (state, action) => {
    const after = reducer(state, action)
    const { workspace, issues } = after
    if (
      issues === undefined ||
      issues.places.waiting.length === 0 ||
      (issues.places === state?.issues?.places &&
        workspace.channels === state.workspace.channels &&
        workspace.sessions === state.workspace.sessions &&
        workspace.guests === state.workspace.guests &&
        workspace.sideChats === state.workspace.sideChats &&
        workspace.drafts === state.workspace.drafts)
    )
      return after
    const projects = new Set(workspace.channels.map((each) => each.id))
    return withPlaces(
      after,
      waitingLetIn(issues.places, {
        project: (id) => projects.has(id),
        session: (id) => isListed(workspace, id),
      }),
    )
  }
}

export function withProjectTabs<R>(reducer: R): R {
  return countingMoves(
    lettingIn(
      parkingPanes(
        closingTabs(
          placingApps(keepingPages(projectTabs(reducer as unknown as RootReducer))),
        ),
      ),
    ),
  ) as unknown as R
}

import type { UnknownAction } from "@reduxjs/toolkit"
import {
  canOpenBeside,
  focusPane,
  loadWorkspace,
  newTerminal,
  openTerminalBeside,
  openBeside,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import {
  channelOf,
  chatHolding,
  outputsAt,
  type WorkspaceState,
} from "../../../workspace/application/workspace-state"
import { fileOfVersion } from "../../../workspace/model/artifacts"
import type { FilePart } from "../../../workspace/model/transcript"
import type {
  AppTabAsked,
  TabAsk,
  TabFailure,
  TabKind,
  TabOutcome,
} from "../../../installed-apps/model/app-tabs"
import type { ArrivingTab } from "../../model/project-tabs"
import { projectsEnded, projectsUnread } from "../../model/app-places"
import {
  appSpaceOf,
  placeOfProject,
  projectOfPlace,
  type AppOpening,
  type AppProjects,
} from "../../model/space"
import { focusedPane, panesOf } from "../../../split-panes/model/pane-layout"
import { paneItemOf } from "../../../workspace/model/pane-item"
import { openPageBeside } from "./link-landing"
import { placesActions, shownTab } from "./places-slice"
import {
  newChatInNewTab,
  newChatTab,
  showLead,
  showProject,
} from "./project-tabs-commands"
import { leadOf, splitStays } from "./project-tabs-root"

type Named<Kind> = Extract<TabAsk, { kind: Kind }>

export type ReadyTab =
  | Named<"page">
  | Named<"session">
  | Named<"view">
  | { readonly kind: "terminal"; readonly terminalId: string }
  | { readonly kind: "browser" | "artifacts" | "sessions" }
  | { readonly kind: "newSession" }
  | {
      readonly kind: "artifact"
      readonly gatewayId: string
      readonly sessionId: string
      readonly file: FilePart
    }

const openingOf = {
  page: "browser",
  session: "chat",
  artifact: "artifact",
  view: "view",
  browser: "browser",
  terminal: "terminal",
  artifacts: "artifacts",
  sessions: "chats",
  newSession: "chat",
} as const satisfies Readonly<Record<TabKind, AppOpening>>

const isListed = (
  { workspace, issues }: Root,
  { appId, tab }: Pick<AppTabAsked<TabAsk | ReadyTab>, "appId" | "tab">,
) => {
  if (tab.kind === "newSession") {
    const project = projectOfPlace(appSpaceOf(appId), issues.places.appProjects)
    return project === null || channelOf(workspace, project) !== undefined
  }
  return (
    !("sessionId" in tab) ||
    Object.hasOwn(workspace.sessions, chatHolding(workspace, tab.sessionId))
  )
}

export function answerAppOpenings(
  appId: string,
  opens: readonly TabKind[],
): UnknownAction {
  return placesActions.appOpeningsAnswered({
    appId,
    opens: opens.map((kind) => openingOf[kind]),
  })
}

type Root = Parameters<typeof splitStays>[0]

export function listApps(apps: AppProjects): WorkspaceCommand {
  return (dispatch, getState) => {
    const { workspace, issues } = getState() as unknown as Root
    const before = issues.places.appProjects
    dispatch(placesActions.appsListed({ apps }))
    const unread =
      workspace.status === "ready" && projectsUnread(before, apps, workspace.channels)
    if (projectsEnded(before, apps) || unread) void dispatch(loadWorkspace())
  }
}

function pageInFront(
  { workspace, issues }: Root,
  { appId, inView }: Pick<AppTabAsked, "appId" | "inView">,
) {
  if (inView === null || workspace.content !== "panes") return false
  if (inView.kind === "focus") {
    const big = workspace.chatDetails.view
    return (
      big?.kind === "companion" &&
      big.companion.appId === appId &&
      big.companion.view === inView.view
    )
  }
  if (inView.kind !== "pane") {
    const shown = shownTab(issues.places)
    if (inView.kind === "newTab") return shown?.tab?.id === inView.tab
    if (inView.kind === "home")
      return shown?.project === appSpaceOf(appId) && shown.tab === null
    return (
      shown?.tab?.kind === "view" &&
      shown.tab.appId === appId &&
      shown.tab.at === inView.at
    )
  }
  const item = workspace.panes && paneItemOf(focusedPane(workspace.panes).item)
  return item?.kind === "app" && item.app.appId === appId
}

export function isAppInFront(
  page: Pick<AppTabAsked, "appId" | "inView">,
): WorkspaceCommand<boolean> {
  return (_dispatch, getState) => pageInFront(getState() as unknown as Root, page)
}

function paneWith({ workspace, issues }: Root, tab: ReadyTab) {
  if (tab.kind !== "page" && tab.kind !== "session") return undefined
  const urls = new Map(
    Object.values(issues.places.projects).flatMap(({ tabs }) =>
      tabs.flatMap((each) =>
        each.kind === "browser" && each.private !== true
          ? [[each.id, each.url] as const]
          : [],
      ),
    ),
  )
  return (workspace.panes ? panesOf(workspace.panes) : []).find((pane) => {
    const item = paneItemOf(pane.item)
    return tab.kind === "session"
      ? item?.kind === "session" && item.sessionId === tab.sessionId
      : item?.kind === "page" && urls.get(item.pageId) === tab.url
  })
}

function leadProject({ workspace, issues }: Root, tab: ReadyTab): string | null {
  if (tab.kind !== "session") return null
  const project = workspace.sessions[tab.sessionId]?.channelId
  return project !== undefined &&
    placeOfProject(project, issues.places.appProjects) === project &&
    leadOf(workspace, project) === tab.sessionId
    ? project
    : null
}

function besideThePage(tab: ReadyTab): WorkspaceCommand<boolean> {
  return (dispatch, getState) => {
    if (tab.kind !== "page" && tab.kind !== "session" && tab.kind !== "terminal")
      return false
    if (!dispatch(canOpenBeside())) return false
    if (tab.kind === "terminal") {
      dispatch(openTerminalBeside({ terminalId: tab.terminalId, replace: false }))
      return true
    }
    if (tab.kind === "page")
      return (
        dispatch(openPageBeside({ url: tab.url, private: false, sessionId: null })) !==
        null
      )
    const sessionId = tab.sessionId
    if (!splitStays(getState() as unknown as Root, sessionId)) return false
    dispatch(openBeside({ sessionId, replace: false }))
    return true
  }
}

export function openAppTab(asked: AppTabAsked<ReadyTab>): WorkspaceCommand<boolean> {
  return (dispatch, getState, { newId }) => {
    const root = getState() as unknown as Root
    const { appId } = asked
    if (!isListed(root, asked)) return false
    const tab =
      asked.tab.kind === "session"
        ? { ...asked.tab, sessionId: chatHolding(root.workspace, asked.tab.sessionId) }
        : asked.tab
    const front = pageInFront(root, asked)
    const overPanes = asked.inView?.kind === "pane" || asked.inView?.kind === "focus"
    const from = asked.inView?.kind === "newTab" ? asked.inView.tab : undefined
    if (tab.kind === "newSession") {
      const place = appSpaceOf(appId)
      if (!front) return true
      if (overPanes) dispatch(showProject(place))
      void dispatch(from ? newChatInNewTab(place, from) : newChatTab(place))
      return true
    }
    const lead = leadProject(root, tab)
    const pane = paneWith(root, tab)
    if (!front && (lead !== null || (pane && tab.kind === "session"))) return true
    if (front && pane) {
      dispatch(focusPane({ pane: pane.key }))
      return true
    }
    if (front && overPanes && dispatch(besideThePage(tab))) return true
    const keepsPanes =
      root.issues.places.shown.kind === "panes" && asked.inView?.kind !== "focus"
    if (lead !== null) {
      if (!keepsPanes) dispatch(showLead(lead))
      return true
    }
    dispatch(
      placesActions.appTabOpened({
        appId,
        tab: arrivingOf(appId, tab),
        front: front && !keepsPanes,
        ...(from === undefined ? {} : { from }),
        draftId: newId(),
      }),
    )
    return true
  }
}

function arrivingOf(
  appId: string,
  tab: Exclude<ReadyTab, { kind: "newSession" }>,
): ArrivingTab {
  switch (tab.kind) {
    case "page":
      return tab
    case "session":
      return { kind: "chat", sessionId: tab.sessionId }
    case "browser":
      return { kind: "page", url: "" }
    case "terminal":
      return tab
    case "artifacts":
      return { kind: "artifacts" }
    case "sessions":
      return { kind: "chats" }
    case "view":
      return { kind: "view", view: { appId, at: tab.at, title: tab.title } }
    case "artifact": {
      const { gatewayId, sessionId, file } = tab
      return { kind: "artifact", artifact: { gatewayId, sessionId, file } }
    }
  }
}

const notLoaded = { kind: "notLoaded" } as const

function newTerminalFor(
  appId: string,
  isCurrent: () => boolean,
): WorkspaceCommand<Promise<ReadyTab | TabFailure>> {
  return async (dispatch, getState) => {
    const { appProjects } = (getState() as unknown as Root).issues.places
    const channelId = projectOfPlace(appSpaceOf(appId), appProjects)
    if (channelId === null) return notLoaded
    try {
      const terminalId = await dispatch(
        newTerminal({ channelId, isCurrent, show: () => {} }),
      )
      return terminalId === undefined ? notLoaded : { kind: "terminal", terminalId }
    } catch (error) {
      return { kind: "terminalFailed", error }
    }
  }
}

function readArtifact(
  tab: Named<"artifact">,
): WorkspaceCommand<Promise<ReadyTab | TabFailure>> {
  return async (_dispatch, getState, { artifacts }) => {
    const { sessionId, artifactId } = tab
    const gatewayId = outputsAt(getState().workspace, sessionId)
    try {
      const read = await artifacts?.newest({ gatewayId, artifactId, sessionId })
      return read
        ? { kind: "artifact", gatewayId, sessionId, file: fileOfVersion(read.version) }
        : notLoaded
    } catch {
      return notLoaded
    }
  }
}

export const tabReadyMs = 10_000

export interface AppTabStore {
  dispatch<Answer>(command: WorkspaceCommand<Answer>): Answer
  getState(): { readonly workspace: WorkspaceState }
  subscribe(changed: () => void): () => void
}

export function openAppTabOnceReady(
  store: AppTabStore,
  asked: () => AppTabAsked,
  after: (ms: number, run: () => void) => () => void,
  settled: (outcome: TabOutcome) => void,
): () => void {
  const { tab } = asked()
  let waiting = true
  let unsubscribe = () => {}
  let expire = () => {}
  const stop = () => {
    waiting = false
    unsubscribe()
    expire()
  }
  const settle = (ready: ReadyTab | TabFailure) => {
    if (!waiting) return
    stop()
    if (ready.kind === "notLoaded" || ready.kind === "terminalFailed") settled(ready)
    else {
      const opened = store.dispatch(openAppTab({ ...asked(), tab: ready }))
      settled(opened ? { kind: "opened" } : notLoaded)
    }
  }
  const listed = () => isListed(store.getState() as unknown as Root, asked())
  const open = () => {
    unsubscribe()
    if (tab.kind === "artifact") void store.dispatch(readArtifact(tab)).then(settle)
    else if (tab.kind === "terminal")
      void store.dispatch(newTerminalFor(asked().appId, () => waiting)).then(settle)
    else settle(tab)
  }
  if (listed()) open()
  else
    unsubscribe = store.subscribe(() => {
      if (listed()) open()
    })
  if (waiting) expire = after(tabReadyMs, () => settle(notLoaded))
  return stop
}

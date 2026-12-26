import type { UnknownAction } from "@reduxjs/toolkit"
import {
  canOpenBeside,
  focusPane,
  openBeside,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import type { WorkspaceState } from "../../../workspace/application/workspace-state"
import type { ArrivingTab } from "../../model/project-tabs"
import { appSpaceOf, placeOfProject, type AppOpening } from "../../model/space"
import { focusedPane, panesOf } from "../../../split-panes/model/pane-layout"
import { paneItemOf } from "../../../workspace/model/pane-item"
import { openPageBeside } from "./link-landing"
import { placesActions, shownTab } from "./places-slice"
import { showLead } from "./project-tabs-commands"
import { leadOf, splitStays } from "./project-tabs-root"

export interface AppTabAsked {
  readonly appId: string
  readonly tab:
    | { readonly kind: "page"; readonly url: string }
    | { readonly kind: "session"; readonly sessionId: string }
  readonly inView: "home" | "pane" | null
}

const openingOf: Readonly<Record<"page" | "session", AppOpening>> = {
  page: "browser",
  session: "chat",
}

const isListed = ({ sessions }: WorkspaceState, tab: AppTabAsked["tab"]) =>
  tab.kind === "page" || Object.hasOwn(sessions, tab.sessionId)

export function answerAppOpenings(
  appId: string,
  opens: readonly ("page" | "session")[],
): UnknownAction {
  return placesActions.appOpeningsAnswered({
    appId,
    opens: opens.map((kind) => openingOf[kind]),
  })
}

type Root = Parameters<typeof splitStays>[0]

function pageInFront({ workspace, issues }: Root, { appId, inView }: AppTabAsked) {
  if (inView === null || workspace.content !== "panes") return false
  if (inView === "home") {
    const shown = shownTab(issues.places)
    return shown?.project === appSpaceOf(appId) && shown.tab === null
  }
  const item = workspace.panes && paneItemOf(focusedPane(workspace.panes).item)
  return item?.kind === "app" && item.app.appId === appId
}

function paneWith({ workspace, issues }: Root, tab: AppTabAsked["tab"]) {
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

function leadProject(
  { workspace, issues }: Root,
  tab: AppTabAsked["tab"],
): string | null {
  if (tab.kind === "page") return null
  const project = workspace.sessions[tab.sessionId]?.channelId
  return project !== undefined &&
    placeOfProject(project, issues.places.appProjects) === project &&
    leadOf(workspace, project) === tab.sessionId
    ? project
    : null
}

function besideThePage(tab: AppTabAsked["tab"]): WorkspaceCommand<boolean> {
  return (dispatch, getState) => {
    if (!dispatch(canOpenBeside())) return false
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

export function openAppTab(asked: AppTabAsked): WorkspaceCommand<boolean> {
  return (dispatch, getState, { newId }) => {
    const root = getState() as unknown as Root
    const { appId, tab } = asked
    if (!isListed(root.workspace, tab)) return false
    const front = pageInFront(root, asked)
    const lead = leadProject(root, tab)
    const pane = paneWith(root, tab)
    if (!front && (lead !== null || (pane && tab.kind === "session"))) return true
    if (front && pane) {
      dispatch(focusPane({ pane: pane.key }))
      return true
    }
    if (front && asked.inView === "pane" && dispatch(besideThePage(tab))) return true
    const keepsPanes = root.issues.places.shown.kind === "panes"
    if (lead !== null) {
      if (!keepsPanes) dispatch(showLead(lead))
      return true
    }
    const arriving: ArrivingTab =
      tab.kind === "page" ? tab : { kind: "chat", sessionId: tab.sessionId }
    dispatch(
      placesActions.appTabOpened({
        appId,
        tab: arriving,
        front: front && !keepsPanes,
        draftId: newId(),
      }),
    )
    return true
  }
}

export const chatListedMs = 10_000

export interface AppTabStore {
  dispatch(command: WorkspaceCommand<boolean> | UnknownAction): unknown
  getState(): { readonly workspace: WorkspaceState }
  subscribe(changed: () => void): () => void
}

export function openAppTabOnceListed(
  store: AppTabStore,
  asked: () => AppTabAsked,
  after: (ms: number, run: () => void) => () => void,
  settled: (opened: boolean) => void,
): () => void {
  if (store.dispatch(openAppTab(asked()))) {
    settled(true)
    return () => {}
  }
  let waiting = true
  let expire = () => {}
  const stop = () => {
    waiting = false
    unsubscribe()
    expire()
  }
  const unsubscribe = store.subscribe(() => {
    if (!waiting || !isListed(store.getState().workspace, asked().tab)) return
    stop()
    settled(Boolean(store.dispatch(openAppTab(asked()))))
  })
  expire = after(chatListedMs, () => {
    stop()
    settled(false)
  })
  return stop
}

import type { UnknownAction } from "@reduxjs/toolkit"
import {
  canOpenBeside,
  openBeside,
  type WorkspaceCommand,
} from "../../../workspace/adapters/store/commands"
import {
  paneIds,
  type WorkspaceState,
} from "../../../workspace/application/workspace-state"
import type { ArrivingTab } from "../../model/project-tabs"
import { appSpaceOf, type AppOpening } from "../../model/space"
import { openPageBeside } from "./link-landing"
import { placesActions, shownTab, type PlacesState } from "./places-slice"

export interface AppTabAsked {
  readonly appId: string
  readonly tab:
    | { readonly kind: "page"; readonly url: string }
    | { readonly kind: "chat"; readonly conversationId: string }
  readonly inView: "home" | "pane" | null
}

const openingOf: Readonly<Record<"page" | "chat", AppOpening>> = {
  page: "browser",
  chat: "chat",
}

const isListed = ({ sessions }: WorkspaceState, tab: AppTabAsked["tab"]) =>
  tab.kind === "page" || Object.hasOwn(sessions, tab.conversationId)

const placesIn = (state: unknown) =>
  (state as { issues: { places: PlacesState } }).issues.places

export function answerAppOpenings(
  appId: string,
  opens: readonly ("page" | "chat")[],
): UnknownAction {
  return placesActions.appOpeningsAnswered({
    appId,
    opens: opens.map((kind) => openingOf[kind]),
  })
}

function besideThePage(tab: AppTabAsked["tab"]): WorkspaceCommand<boolean> {
  return (dispatch, getState) => {
    if (!dispatch(canOpenBeside())) return false
    if (tab.kind === "page") {
      const page = { url: tab.url, private: false, sessionId: null }
      return dispatch(openPageBeside(page)) !== null
    }
    const sessionId = tab.conversationId
    dispatch(openBeside({ sessionId, replace: false }))
    return paneIds(getState().workspace.panes).includes(sessionId)
  }
}

export function openAppTab(asked: AppTabAsked): WorkspaceCommand<boolean> {
  return (dispatch, getState, { newId }) => {
    const { workspace } = getState()
    if (!isListed(workspace, asked.tab)) return false
    const tab: ArrivingTab =
      asked.tab.kind === "page"
        ? asked.tab
        : { kind: "chat", sessionId: asked.tab.conversationId }
    if (asked.inView === "pane" && dispatch(besideThePage(asked.tab))) return true
    const shown = shownTab(placesIn(getState()))
    dispatch(
      placesActions.appTabOpened({
        appId: asked.appId,
        tab,
        front:
          asked.inView === "home" &&
          workspace.content === "panes" &&
          shown !== null &&
          shown.project === appSpaceOf(asked.appId) &&
          shown.tab === null,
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

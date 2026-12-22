import type { UnknownAction } from "@reduxjs/toolkit"
import type { WorkspaceCommand } from "../../../workspace/adapters/store/commands"
import type { WorkspaceState } from "../../../workspace/application/workspace-state"
import type { ArrivingTab } from "../../model/project-tabs"
import { appSpaceOf, type AppOpening } from "../../model/space"
import { placesActions, shownTab, type PlacesState } from "./places-slice"

export interface AppTabAsked {
  readonly appId: string
  readonly tab:
    | { readonly kind: "page"; readonly url: string }
    | { readonly kind: "chat"; readonly conversationId: string }
  readonly opens: readonly ("page" | "chat")[]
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

export function openAppTab(asked: AppTabAsked): WorkspaceCommand<boolean> {
  return (dispatch, getState, { newId }) => {
    const { workspace } = getState()
    if (!isListed(workspace, asked.tab)) return false
    const tab: ArrivingTab =
      asked.tab.kind === "page"
        ? asked.tab
        : { kind: "chat", sessionId: asked.tab.conversationId }
    const shown = shownTab(placesIn(getState()))
    const homeShown =
      shown !== null && shown.project === appSpaceOf(asked.appId) && shown.tab === null
    dispatch(
      placesActions.appTabOpened({
        appId: asked.appId,
        opens: asked.opens.map((kind) => openingOf[kind]),
        tab,
        front: asked.inView === "pane" || (asked.inView === "home" && homeShown),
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

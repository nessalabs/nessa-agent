import type { Action } from "@reduxjs/toolkit"
import type { WorkspaceState } from "../../../workspace/application/workspace-state"
import { selectInFront } from "../../../workspace/adapters/store/selectors"
import type { IssuesState } from "./issues-store"
import { closesChat, placesActions } from "./places-slice"

type Root = { workspace: WorkspaceState; issues: IssuesState }

const leavesChat = (action: Action) =>
  closesChat(action) ||
  placesActions.shown.match(action) ||
  placesActions.agentsBack.match(action)

type RootReducer = (state: Root | undefined, action: Action) => Root

function agentsChat(reducer: RootReducer): RootReducer {
  return (state, action) => {
    const next = reducer(state, action)
    const places = next.issues.places
    if (state === undefined || places.shown.kind !== "agents" || places.agentsChat)
      return next
    if (leavesChat(action) || selectInFront(state) === selectInFront(next)) return next
    return {
      ...next,
      issues: { ...next.issues, places: { ...places, agentsChat: true } },
    }
  }
}

export function withAgentsChat<R>(reducer: R): R {
  return agentsChat(reducer as unknown as RootReducer) as unknown as R
}

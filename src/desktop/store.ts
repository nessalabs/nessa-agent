import { combineReducers, configureStore } from "@reduxjs/toolkit"
import {
  carryOutWindowChange,
  initialWorkspaceFrom,
  terminalsById,
  terminalsListed,
  workspaceActions,
  workspaceEffects,
  workspaceReducer,
  type WorkspaceDependencies,
} from "./workspace"
import { issuesReducer, selectOpenPages, withProjectTabs } from "./issues"

export function makeDesktopStore(dependencies: WorkspaceDependencies) {
  const effects = workspaceEffects(dependencies)
  const store = configureStore({
    reducer: withProjectTabs(
      combineReducers({ workspace: workspaceReducer, issues: issuesReducer }),
    ),
    preloadedState: { workspace: initialWorkspaceFrom(dependencies) },
    middleware: (getDefaultMiddleware) =>
      getDefaultMiddleware({ thunk: { extraArgument: dependencies } }).prepend(
        effects.middleware,
      ),
  })
  dependencies.windowCommands?.listen((change) =>
    carryOutWindowChange(store, change, after),
  )
  const { browserPages } = dependencies
  if (browserPages) {
    const show = () => browserPages.show(selectOpenPages(store.getState().issues))
    store.subscribe(show)
    show()
  }
  dependencies.terminals?.follow((terminals) =>
    store.dispatch(terminalsListed({ terminals: terminalsById(terminals) })),
  )
  dependencies.gatewayRegistry?.subscribe((gateways) =>
    store.dispatch(workspaceActions.gatewaysUpdated({ gateways })),
  )
  dependencies.activeWorkspace?.subscribe((snapshot) =>
    store.dispatch(
      workspaceActions.activeWorkspaceChanged({
        gatewayId: snapshot.activeWorkspaceId,
        organizationGatewayIds: snapshot.workspaces
          .filter((gateway) => !gateway.isLocal)
          .map((gateway) => gateway.gatewayId),
      }),
    ),
  )
  return store
}

function after(ms: number, run: () => void): () => void {
  const timer = setTimeout(run, ms)
  return () => clearTimeout(timer)
}

export type DesktopStore = ReturnType<typeof makeDesktopStore>
export type DesktopState = ReturnType<DesktopStore["getState"]>
export type DesktopDispatch = DesktopStore["dispatch"]

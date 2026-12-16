import {
  createContext,
  useCallback,
  useContext,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type {
  ActiveWorkspacePort,
  ActiveWorkspaceSnapshot,
} from "../application/active-workspace"

export const ActiveWorkspaceContext = createContext<ActiveWorkspacePort | undefined>(
  undefined,
)

export function ActiveWorkspaceProvider({
  controller,
  children,
}: {
  controller: ActiveWorkspacePort | undefined
  children: ReactNode
}) {
  return (
    <ActiveWorkspaceContext.Provider value={controller}>
      {children}
    </ActiveWorkspaceContext.Provider>
  )
}

/** The active workspace controller, for triggering workspace actions (switch, join, sign out). */
export function useActiveWorkspaceController(): ActiveWorkspacePort | undefined {
  return useContext(ActiveWorkspaceContext)
}

/**
 * Live snapshot of the active workspace (active ID, label, workspaces list,
 * and first-launch `chosen` flag). `undefined` when running without a gateway
 * registry (e.g. sample or unit-test fixtures).
 */
export function useActiveWorkspace(): ActiveWorkspaceSnapshot | undefined {
  const controller = useContext(ActiveWorkspaceContext)
  const subscribe = useCallback(
    (onStoreChange: () => void) => {
      if (!controller) return () => {}
      let ready = false
      const unsubscribe = controller.subscribe(() => {
        if (ready) onStoreChange()
      })
      ready = true
      return unsubscribe
    },
    [controller],
  )
  const getSnapshot = useCallback(
    () => (controller ? controller.snapshot() : undefined),
    [controller],
  )
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot)
}

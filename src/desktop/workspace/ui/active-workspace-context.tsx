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

export function useActiveWorkspaceController(): ActiveWorkspacePort | undefined {
  return useContext(ActiveWorkspaceContext)
}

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

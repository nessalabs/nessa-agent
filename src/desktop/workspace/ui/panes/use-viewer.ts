import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import type { Viewer } from "../../model/viewer"

export function useViewer(sessionId: string): Viewer | "ended" {
  return useWorkspaceSelector(
    (state) => selectSession(state, sessionId)?.access ?? "owner",
  )
}

export function useAway(sessionId: string): string | undefined {
  return useWorkspaceSelector((state) => selectSession(state, sessionId)?.away)
}

export function useOwnerName(sessionId: string): string | undefined {
  return useWorkspaceSelector((state) => selectSession(state, sessionId)?.ownerName)
}

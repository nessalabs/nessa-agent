import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import type { Viewer } from "../../model/viewer"

/**
 * Who views a chat: its owner, or the access the newest share gives the
 * person it is shared with (`model/viewer.ts`), or that the share ended.
 */
export function useViewer(sessionId: string): Viewer | "ended" {
  return useWorkspaceSelector(
    (state) => selectSession(state, sessionId)?.access ?? "owner",
  )
}

/** The name of the personal gateway a shared chat is on, while that gateway is away. */
export function useAway(sessionId: string): string | undefined {
  return useWorkspaceSelector((state) => selectSession(state, sessionId)?.away)
}

export function useOwnerName(sessionId: string): string | undefined {
  return useWorkspaceSelector((state) => selectSession(state, sessionId)?.ownerName)
}

import { useMemo } from "react"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { sessionOf } from "../../workspace/application/workspace-state"
import type { SessionSummary } from "../../workspace/model/workspace-index"

export type ThreadOf = (sessionId: string) => SessionSummary | undefined

export function useThreadOf(): ThreadOf {
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  const guests = useWorkspaceSelector((state) => state.workspace.guests)
  const sideChats = useWorkspaceSelector((state) => state.workspace.sideChats)
  return useMemo(
    () => (sessionId: string) => sessionOf({ sessions, guests, sideChats }, sessionId),
    [sessions, guests, sideChats],
  )
}

export function useThread(sessionId: string | undefined): SessionSummary | undefined {
  return useWorkspaceSelector((state) =>
    sessionId === undefined ? undefined : sessionOf(state.workspace, sessionId),
  )
}

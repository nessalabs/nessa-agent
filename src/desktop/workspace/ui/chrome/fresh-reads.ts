import { useEffect, useRef } from "react"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectAtWork, selectGateway } from "../../adapters/store/selectors"
import { chatGateway } from "../../application/workspace-state"

export interface ChatReads {
  look(sessionId: string): void
  refresh(sessionId: string): void
}

export function useFreshReads(sessionId: string, reads: ChatReads | null) {
  const gatewayId = useWorkspaceSelector((state) =>
    chatGateway(state.workspace, sessionId),
  )
  const isAway = useWorkspaceSelector((state) => {
    const status = selectGateway(state, gatewayId)?.status
    return status !== undefined && status !== "connected"
  })
  const isWorking = useWorkspaceSelector((state) => selectAtWork(state, sessionId))
  useEffect(() => {
    if (!isAway) reads?.look(sessionId)
  }, [reads, sessionId, gatewayId, isAway])
  useEffect(() => {
    if (isAway) return
    const comesBack = () => reads?.refresh(sessionId)
    window.addEventListener("focus", comesBack)
    return () => window.removeEventListener("focus", comesBack)
  }, [reads, sessionId, isAway])
  const was = useRef({ sessionId, isWorking })
  useEffect(() => {
    const before = was.current
    was.current = { sessionId, isWorking }
    if (before.sessionId === sessionId && before.isWorking && !isWorking)
      reads?.look(sessionId)
  }, [reads, sessionId, isWorking])
  return { isAway, isWorking }
}

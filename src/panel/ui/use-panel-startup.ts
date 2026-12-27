import * as React from "react"
import type { SessionPhase } from "../../session"
import { useGatewayStartup } from "../../startup"

export function usePanelStartup(session: { phase: SessionPhase; retry: () => void }) {
  const startup = useGatewayStartup()
  const ready = startup.status?.state === "ready"
  const wasReady = React.useRef(ready)
  const retryOwed = React.useRef(false)
  const retrySession = React.useRef(session.retry)
  retrySession.current = session.retry
  const sessionFailed = session.phase === "error"
  const sessionReady = session.phase === "ready"
  React.useEffect(() => {
    if (ready && !wasReady.current) retryOwed.current = true
    if (!ready || sessionReady) retryOwed.current = false
    wasReady.current = ready
    if (retryOwed.current && sessionFailed) {
      retryOwed.current = false
      retrySession.current()
    }
  }, [ready, sessionFailed, sessionReady])
  return startup
}

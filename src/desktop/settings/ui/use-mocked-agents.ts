import { useContext, useEffect, useState } from "react"
import { runsMock } from "../adapters/launch-sources-gateway"
import { LaunchSourcesContext } from "./settings-wiring"

const none: ReadonlySet<string> = new Set()

/**
 * The agents this run of the gateway starts from their mocks, so the window
 * can say so wherever it names the agent. The gateway reads the choice once
 * at start; a restart is a new connection, so this reads again when that
 * connection comes back, and when the window regains focus or becomes
 * visible. Unread, nothing is a mock.
 */
export function useMockedAgents(): ReadonlySet<string> {
  const gateway = useContext(LaunchSourcesContext)
  const [mocked, setMocked] = useState<ReadonlySet<string>>(none)
  useEffect(() => {
    if (!gateway) {
      setMocked(none)
      return
    }
    let current = true
    let newest = 0
    const read = () => {
      const mine = ++newest
      void gateway.read().then((outcome) => {
        if (!current || mine !== newest || !outcome.ok) return
        const next = outcome.rows.filter(runsMock).map((row) => row.agent)
        setMocked((was) =>
          was.size === next.length && next.every((agent) => was.has(agent))
            ? was
            : new Set(next),
        )
      })
    }
    read()
    const stopReconnected = gateway.onReconnected(read)
    const onVisible = () => {
      if (document.visibilityState === "visible") read()
    }
    window.addEventListener("focus", read)
    document.addEventListener("visibilitychange", onVisible)
    return () => {
      current = false
      stopReconnected()
      window.removeEventListener("focus", read)
      document.removeEventListener("visibilitychange", onVisible)
    }
  }, [gateway])
  return mocked
}

import { useMemo } from "react"
import { acquireForward } from "../../../../host/browser-forward"
import type { BrowserForwardSource } from "../../../browser/browser-forwards"
import { useGatewayRegistry } from "../../../settings/ui/settings-wiring"
import { parseRemoteQualifiedId } from "../../model/gateway-id"

/** Bind the portable browser to this conversation's authenticated gateway. */
export function useCloudBrowserSource(sessionId: string | null) {
  const registry = useGatewayRegistry()
  return useMemo((): BrowserForwardSource | undefined => {
    const remote = sessionId && parseRemoteQualifiedId(sessionId)
    if (!remote) return undefined
    return {
      async acquire(port) {
        const lease = acquireForward(JSON.stringify([sessionId, port]), port, () => {
          if (!registry?.openPreview) throw Error("Cloud gateway is unavailable")
          return registry.openPreview(remote.gatewayId, remote.rawId, port)
        })
        try {
          return {
            localPort: await lease.local,
            release: lease.release,
            closed: lease.closed,
          }
        } catch (error) {
          lease.release()
          if (typeof error === "object" && error && "code" in error) {
            switch (error.code) {
              case "preview_service_unavailable":
                throw Error(
                  `No HTTP service owned by this conversation answered on port ${port}.`,
                  { cause: error },
                )
              case "preview_unavailable":
                throw Error("Start a dev server in this conversation and try again.", {
                  cause: error,
                })
              case "preview_limit":
                throw Error("Close an open cloud preview and try again.", {
                  cause: error,
                })
            }
          }
          throw error
        }
      },
    }
  }, [sessionId, registry])
}

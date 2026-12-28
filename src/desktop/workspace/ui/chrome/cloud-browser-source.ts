import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { chatGateway } from "../../application/workspace-state"
import { useMemo } from "react"
import { useBrowserRuntime } from "../../../browser/browser-runtime"
import type { BrowserForwardSource } from "../../../browser/browser-forwards"
import { useGatewayRegistry } from "../../../settings/ui/settings-wiring"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../model/gateway-id"

export function useCloudBrowserSource(sessionId: string | null) {
  const { forwards } = useBrowserRuntime()
  const registry = useGatewayRegistry()
  const gatewayId = useWorkspaceSelector((state) =>
    sessionId === null ? LOCAL_GATEWAY_ID : chatGateway(state.workspace, sessionId),
  )
  return useMemo((): BrowserForwardSource | undefined => {
    if (sessionId === null || gatewayId === LOCAL_GATEWAY_ID) return undefined
    const { rawId } = parseQualifiedId(sessionId)
    return {
      async acquire(port) {
        const lease = forwards.acquire(
          JSON.stringify([gatewayId, sessionId, port]),
          port,
          () => {
            if (!registry?.openPreview) throw Error("Cloud gateway is unavailable")
            return registry.openPreview(gatewayId, rawId, port)
          },
        )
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
                  `No HTTP service owned by this chat answered on port ${port}.`,
                  { cause: error },
                )
              case "preview_unavailable":
                throw Error("Start a dev server in this chat and try again.", {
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
  }, [forwards, sessionId, gatewayId, registry])
}

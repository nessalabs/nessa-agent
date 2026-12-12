import { useMemo } from "react"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectGateways } from "../../workspace/adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"

const ownOnly: readonly string[] = [LOCAL_GATEWAY_ID]

export function useConnectedGateways(): readonly string[] {
  const gateways = useWorkspaceSelector(selectGateways)
  return useMemo(
    () =>
      gateways.length === 0
        ? ownOnly
        : gateways
            .filter((gateway) => gateway.status === "connected")
            .map((gateway) => gateway.gatewayId),
    [gateways],
  )
}

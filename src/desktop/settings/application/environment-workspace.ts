import {
  LOCAL_GATEWAY_ID,
  type ActiveWorkspacePort,
  type ActiveWorkspaceSnapshot,
  type GatewayRegistryPort,
} from "../../workspace"

export function workspaceSeenAs(
  base: ActiveWorkspacePort,
  registry: Pick<GatewayRegistryPort, "list" | "subscribe">,
  id: string,
): ActiveWorkspacePort {
  let from: ActiveWorkspaceSnapshot | undefined
  let gateways = registry.list()
  let seen: ActiveWorkspaceSnapshot | undefined
  const snapshot = (): ActiveWorkspaceSnapshot => {
    const now = base.snapshot()
    const listed = registry.list()
    if (seen && from === now && gateways === listed) return seen
    const gateway = listed.find((each) => each.gatewayId === id)
    const known = seen?.activeGateway
    from = now
    gateways = listed
    if (
      seen &&
      seen.chosen === now.chosen &&
      seen.workspaces === now.workspaces &&
      known?.label === gateway?.label &&
      known?.status === gateway?.status
    )
      return seen
    seen = {
      activeWorkspaceId: id,
      chosen: now.chosen,
      activeGateway: gateway,
      workspaces: now.workspaces,
      isLocal: id === LOCAL_GATEWAY_ID,
      activeLabel: gateway?.label ?? id,
    }
    return seen
  }
  return {
    ...base,
    snapshot,
    subscribe(listener) {
      const tell = () => listener(snapshot())
      const stops = [base.subscribe(tell), registry.subscribe(tell)]
      return () => {
        for (const stop of stops) stop()
      }
    },
    dispose() {},
  }
}

import {
  LOCAL_GATEWAY_ID,
  readsFrom,
  type GatewayConnectionState,
  type GatewaySnapshot,
} from "./gateway-id"

export interface ActiveWorkspaceState {
  readonly activeWorkspaceId: string
  readonly chosen: boolean
}

export const initialActiveWorkspaceState: ActiveWorkspaceState = {
  activeWorkspaceId: LOCAL_GATEWAY_ID,
  chosen: false,
}

export type WorkspaceConnectionLabel =
  "Connected" | "Signing in" | "Signed out" | "Unreachable"

const WORKSPACE_CONNECTION_LABELS = {
  connected: "Connected",
  connecting: "Signing in",
  reconnecting: "Signing in",
  waking: "Signing in",
  "auth-refused": "Signed out",
  disconnected: "Unreachable",
  refused: "Unreachable",
} as const satisfies Record<GatewayConnectionState, WorkspaceConnectionLabel>

export function workspaceConnectionLabel(
  status: GatewayConnectionState,
): WorkspaceConnectionLabel {
  return WORKSPACE_CONNECTION_LABELS[status]
}

export function isWorkspaceGateway(
  gateway: GatewaySnapshot,
  orgIds: ReadonlySet<string>,
): boolean {
  return gateway.isLocal || orgIds.has(gateway.gatewayId)
}

export function workspaceGateways(
  gateways: readonly GatewaySnapshot[],
  orgIds: ReadonlySet<string>,
): readonly GatewaySnapshot[] {
  const local: GatewaySnapshot[] = []
  const orgs: GatewaySnapshot[] = []
  for (const gateway of gateways) {
    if (gateway.isLocal) {
      local.push(gateway)
    } else if (orgIds.has(gateway.gatewayId)) {
      orgs.push(gateway)
    }
  }
  return [...local, ...orgs]
}

export function resolveInitialActiveWorkspace(
  stored: ActiveWorkspaceState,
  validOrgIds: ReadonlySet<string>,
  initialChosen?: boolean,
): ActiveWorkspaceState {
  const chosen = stored.chosen || validOrgIds.size > 0 || initialChosen === true
  return reconcileActiveWorkspace(
    { activeWorkspaceId: stored.activeWorkspaceId, chosen },
    validOrgIds,
  )
}

export function reconcileActiveWorkspace(
  state: ActiveWorkspaceState,
  validIds: ReadonlySet<string>,
): ActiveWorkspaceState {
  if (
    state.activeWorkspaceId === LOCAL_GATEWAY_ID ||
    validIds.has(state.activeWorkspaceId)
  ) {
    return state
  }
  return { ...state, activeWorkspaceId: LOCAL_GATEWAY_ID }
}

export type ActiveWorkspaceEvent =
  | { readonly type: "choose-local" }
  | { readonly type: "switch"; readonly gatewayId: string }
  | { readonly type: "join-succeeded"; readonly gatewayId: string }
  | { readonly type: "gateways-updated" }
  | { readonly type: "sign-out"; readonly gatewayId: string }

export function stepActiveWorkspace(
  state: ActiveWorkspaceState,
  event: ActiveWorkspaceEvent,
  validIds: ReadonlySet<string>,
): ActiveWorkspaceState {
  switch (event.type) {
    case "choose-local":
      return { activeWorkspaceId: LOCAL_GATEWAY_ID, chosen: true }
    case "switch":
      if (event.gatewayId === LOCAL_GATEWAY_ID || validIds.has(event.gatewayId)) {
        return { activeWorkspaceId: event.gatewayId, chosen: true }
      }
      return state
    case "join-succeeded":
      return { activeWorkspaceId: event.gatewayId, chosen: true }
    case "gateways-updated":
      return reconcileActiveWorkspace(state, validIds)
    case "sign-out":
      if (state.activeWorkspaceId === event.gatewayId) {
        return { ...state, activeWorkspaceId: LOCAL_GATEWAY_ID }
      }
      return state
  }
}

export function gatewaysReadIn(
  activeGatewayId: string,
  gateways: readonly GatewaySnapshot[],
  organizationIds: ReadonlySet<string>,
): readonly string[] {
  const readable = gateways
    .filter(
      (gateway) =>
        gateway.gatewayId !== activeGatewayId &&
        readsFrom(gateway) &&
        belongsToActiveWorkspace(gateway.gatewayId, activeGatewayId, organizationIds),
    )
    .map((gateway) => gateway.gatewayId)
  return [activeGatewayId, ...readable]
}

export function belongsToActiveWorkspace(
  entityGatewayId: string | undefined,
  activeGatewayId: string,
  organizationIds: ReadonlySet<string>,
  knownGatewayIds?: ReadonlySet<string>,
): boolean {
  const owner = entityGatewayId ?? LOCAL_GATEWAY_ID
  if (activeGatewayId === LOCAL_GATEWAY_ID) {
    if (owner === LOCAL_GATEWAY_ID) return true
    if (organizationIds.has(owner)) return false
    return knownGatewayIds === undefined || knownGatewayIds.has(owner)
  }
  return owner === activeGatewayId
}

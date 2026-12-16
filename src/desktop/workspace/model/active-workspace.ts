/**
 * Pure active-workspace selection model (issue #2242).
 *
 * Each gateway a person works in — This Mac (`LOCAL_GATEWAY_ID`) or a joined
 * organization — is a workspace. The model enforces the invariant that
 * `activeWorkspaceId` is either `LOCAL_GATEWAY_ID` or an existing organization
 * gateway in `validIds` (`active-workspace.test.ts`, WORKSP-001), and maps
 * `GatewayConnectionState` exhaustively to user-facing connection labels.
 */
import {
  LOCAL_GATEWAY_ID,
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

/**
 * Exhaustive mapping from `GatewayConnectionState` to the workspace switcher's
 * plain-language status label (enforced at compile time by `satisfies Record`).
 */
export function workspaceConnectionLabel(
  status: GatewayConnectionState,
): WorkspaceConnectionLabel {
  return WORKSPACE_CONNECTION_LABELS[status]
}

/** Whether `gateway` is a selectable workspace (This Mac or a joined organization). */
export function isWorkspaceGateway(
  gateway: GatewaySnapshot,
  orgIds: ReadonlySet<string>,
): boolean {
  return gateway.isLocal || orgIds.has(gateway.gatewayId)
}

/**
 * Workspace gateways in display order: local ("This Mac") first, then joined
 * organizations in registry order. Non-organization remote gateways (e.g.
 * Cloud Boxes, SSH hosts, paired devices) are excluded.
 */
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

/**
 * Resolve persisted startup state against the currently joined organization
 * IDs. Existing joined users (`validOrgIds.size > 0`) or explicit
 * `initialChosen` bypass the first-launch picker; an unknown persisted
 * workspace ID falls back to `LOCAL_GATEWAY_ID`.
 */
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

/**
 * Reconcile `state` against `validIds`, falling back to `LOCAL_GATEWAY_ID`
 * when `activeWorkspaceId` is neither `LOCAL_GATEWAY_ID` nor in `validIds`.
 */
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

/**
 * Pure transition for active-workspace selection (design/features/desktop/workspaces.md).
 */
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

/**
 * Whether an entity owned by `entityGatewayId` belongs to the active workspace.
 * On `LOCAL_GATEWAY_ID`, local entities and non-organization remote gateways
 * remain visible while joined organization workspaces are hidden. On an
 * organization workspace, only that organization's entities are visible.
 */
export function belongsToActiveWorkspace(
  entityGatewayId: string | undefined,
  activeGatewayId: string,
  organizationIds: ReadonlySet<string>,
): boolean {
  const owner = entityGatewayId ?? LOCAL_GATEWAY_ID
  if (activeGatewayId === LOCAL_GATEWAY_ID) {
    return owner === LOCAL_GATEWAY_ID || !organizationIds.has(owner)
  }
  return owner === activeGatewayId
}

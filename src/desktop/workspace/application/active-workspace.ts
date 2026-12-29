import {
  PERSONAL_SPACE,
  reconcileActiveWorkspace,
  spaceName,
  stepActiveWorkspace,
  workspaceGateways,
  type ActiveWorkspaceEvent,
  type ActiveWorkspaceState,
} from "../model/active-workspace"
import { LOCAL_GATEWAY_ID, type GatewaySnapshot } from "../model/gateway-id"

export interface ActiveWorkspaceStore {
  read(): ActiveWorkspaceState
  write(state: ActiveWorkspaceState): void
}

export interface ActiveWorkspaceRegistry {
  list(): readonly GatewaySnapshot[]
  organizations(): readonly GatewaySnapshot[]
  subscribe(listener: (gateways: readonly GatewaySnapshot[]) => void): () => void
  remove(gatewayId: string): Promise<void>
  reconnect(gatewayId: string): void
}

export interface ActiveWorkspaceSnapshot {
  readonly activeWorkspaceId: string
  readonly activeGateway: GatewaySnapshot | undefined
  readonly workspaces: readonly GatewaySnapshot[]
  readonly isLocal: boolean
  readonly activeLabel: string
}

export interface ActiveWorkspacePort {
  snapshot(): ActiveWorkspaceSnapshot
  subscribe(listener: (snapshot: ActiveWorkspaceSnapshot) => void): () => void
  switchWorkspace(gatewayId: string): void
  joinSucceeded(gatewayId: string): void
  reconnectOrganization(gatewayId: string): void
  signOutOrganization(gatewayId: string): Promise<void>
  dispose(): void
}

export interface ActiveWorkspaceControllerOptions {
  readonly registry: ActiveWorkspaceRegistry
  readonly store: ActiveWorkspaceStore
}

function sameState(a: ActiveWorkspaceState, b: ActiveWorkspaceState): boolean {
  return a.activeWorkspaceId === b.activeWorkspaceId
}

function buildSnapshot(
  state: ActiveWorkspaceState,
  gateways: readonly GatewaySnapshot[],
  orgIds: ReadonlySet<string>,
): ActiveWorkspaceSnapshot {
  const workspaces = workspaceGateways(gateways, orgIds)
  const activeGateway = workspaces.find(
    (gateway) => gateway.gatewayId === state.activeWorkspaceId,
  )
  const isLocal = state.activeWorkspaceId === LOCAL_GATEWAY_ID
  const activeLabel = isLocal
    ? PERSONAL_SPACE
    : activeGateway
      ? spaceName(activeGateway)
      : state.activeWorkspaceId
  return {
    activeWorkspaceId: state.activeWorkspaceId,
    activeGateway,
    workspaces,
    isLocal,
    activeLabel,
  }
}

export function createActiveWorkspaceController({
  registry,
  store,
}: ActiveWorkspaceControllerOptions): ActiveWorkspacePort {
  const listeners = new Set<(snapshot: ActiveWorkspaceSnapshot) => void>()
  let disposed = false
  let generation = 0

  const readOrgIds = () =>
    new Set(registry.organizations().map((gateway) => gateway.gatewayId))

  const stored = store.read()
  let latestGateways = registry.list()
  let state: ActiveWorkspaceState = reconcileActiveWorkspace(stored, readOrgIds())
  if (!sameState(state, stored)) {
    store.write(state)
  }
  let current = buildSnapshot(state, latestGateways, readOrgIds())

  function emit(): void {
    for (const listener of [...listeners]) {
      listener(current)
    }
  }

  function apply(event: ActiveWorkspaceEvent, gateways = latestGateways): void {
    if (disposed) return
    const orgIds = readOrgIds()
    const nextState = stepActiveWorkspace(state, event, orgIds)
    const stateChanged = !sameState(nextState, state)
    if (stateChanged) {
      state = nextState
      store.write(state)
    }
    latestGateways = gateways
    current = buildSnapshot(state, latestGateways, orgIds)
    emit()
  }

  let initializing = true
  const unsubscribeRegistry = registry.subscribe((gateways) => {
    latestGateways = gateways
    if (initializing) return
    apply({ type: "gateways-updated" }, gateways)
  })
  initializing = false
  current = buildSnapshot(state, latestGateways, readOrgIds())

  return {
    snapshot: () => current,

    subscribe(listener) {
      if (disposed) return () => {}
      listeners.add(listener)
      listener(current)
      return () => {
        listeners.delete(listener)
      }
    },

    switchWorkspace(gatewayId) {
      generation += 1
      apply({ type: "switch", gatewayId })
    },

    joinSucceeded(gatewayId) {
      generation += 1
      apply({ type: "join-succeeded", gatewayId })
    },

    reconnectOrganization(gatewayId) {
      registry.reconnect(gatewayId)
    },

    async signOutOrganization(gatewayId) {
      const op = ++generation
      await registry.remove(gatewayId)
      if (op !== generation) return
      apply({ type: "sign-out", gatewayId }, registry.list())
    },

    dispose() {
      if (disposed) return
      disposed = true
      unsubscribeRegistry()
      listeners.clear()
    },
  }
}

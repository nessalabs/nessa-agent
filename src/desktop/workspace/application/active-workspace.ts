/**
 * Application-layer port and controller for active workspace selection (issue #2242).
 *
 * Single owner of which workspace is active (`LOCAL_GATEWAY_ID` or a joined
 * organization) and whether the user has completed the first-launch workspace
 * choice. Subscribes to `GatewayRegistryPort` so additions, updates, and
 * removals keep the snapshot reconciled without opening a second gateway stream.
 */
import {
  resolveInitialActiveWorkspace,
  stepActiveWorkspace,
  workspaceGateways,
  type ActiveWorkspaceEvent,
  type ActiveWorkspaceState,
} from "../model/active-workspace"
import { LOCAL_GATEWAY_ID, type GatewaySnapshot } from "../model/gateway-id"

/** Persistence seam for active-workspace choice between launches (Gate 9). */
export interface ActiveWorkspaceStore {
  read(): ActiveWorkspaceState
  write(state: ActiveWorkspaceState): void
}

/** Narrow registry surface consumed by `createActiveWorkspaceController`. */
export interface ActiveWorkspaceRegistry {
  list(): readonly GatewaySnapshot[]
  organizations(): readonly GatewaySnapshot[]
  subscribe(listener: (gateways: readonly GatewaySnapshot[]) => void): () => void
  remove(gatewayId: string): Promise<void>
}

export interface ActiveWorkspaceSnapshot {
  readonly activeWorkspaceId: string
  readonly chosen: boolean
  readonly activeGateway: GatewaySnapshot | undefined
  readonly workspaces: readonly GatewaySnapshot[]
  readonly isLocal: boolean
  readonly activeLabel: string
}

export interface ActiveWorkspacePort {
  snapshot(): ActiveWorkspaceSnapshot
  subscribe(listener: (snapshot: ActiveWorkspaceSnapshot) => void): () => void
  chooseLocal(): void
  switchWorkspace(gatewayId: string): void
  joinSucceeded(gatewayId: string): void
  signOutOrganization(gatewayId: string): Promise<void>
  dispose(): void
}

export interface ActiveWorkspaceControllerOptions {
  readonly registry: ActiveWorkspaceRegistry
  readonly store: ActiveWorkspaceStore
  /** Override `chosen` on init (e.g. `true` for sample/seeded fixtures). */
  readonly initialChosen?: boolean
}

function sameState(a: ActiveWorkspaceState, b: ActiveWorkspaceState): boolean {
  return a.activeWorkspaceId === b.activeWorkspaceId && a.chosen === b.chosen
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
  const activeLabel =
    activeGateway?.label ?? (isLocal ? "This Mac" : state.activeWorkspaceId)
  return {
    activeWorkspaceId: state.activeWorkspaceId,
    chosen: state.chosen,
    activeGateway,
    workspaces,
    isLocal,
    activeLabel,
  }
}

export function createActiveWorkspaceController({
  registry,
  store,
  initialChosen,
}: ActiveWorkspaceControllerOptions): ActiveWorkspacePort {
  const listeners = new Set<(snapshot: ActiveWorkspaceSnapshot) => void>()
  let disposed = false
  let generation = 0

  const readOrgIds = () =>
    new Set(registry.organizations().map((gateway) => gateway.gatewayId))

  const stored = store.read()
  let latestGateways = registry.list()
  let state: ActiveWorkspaceState = resolveInitialActiveWorkspace(
    stored,
    readOrgIds(),
    initialChosen,
  )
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
  // Ensure initial snapshot reflects any synchronous snapshot delivered by subscribe.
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

    chooseLocal() {
      generation += 1
      apply({ type: "choose-local" })
    },

    switchWorkspace(gatewayId) {
      generation += 1
      apply({ type: "switch", gatewayId })
    },

    joinSucceeded(gatewayId) {
      generation += 1
      apply({ type: "join-succeeded", gatewayId })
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

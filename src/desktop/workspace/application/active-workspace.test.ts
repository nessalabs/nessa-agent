import { describe, expect, it, vi } from "vitest"
import {
  createActiveWorkspaceController,
  type ActiveWorkspaceRegistry,
  type ActiveWorkspaceStore,
} from "./active-workspace"
import {
  initialActiveWorkspaceState,
  workspaceConnectionLabel,
  type ActiveWorkspaceState,
} from "../model/active-workspace"
import { LOCAL_GATEWAY_ID, type GatewaySnapshot } from "../model/gateway-id"

function gateway(
  gatewayId: string,
  overrides: Partial<GatewaySnapshot> = {},
): GatewaySnapshot {
  return {
    gatewayId,
    label: gatewayId === LOCAL_GATEWAY_ID ? "This Mac" : gatewayId,
    url: gatewayId === LOCAL_GATEWAY_ID ? "local" : `wss://${gatewayId}.example.com`,
    isLocal: gatewayId === LOCAL_GATEWAY_ID,
    status: "connected",
    updatedAtMs: 1,
    ...overrides,
  }
}

function fakeStore(initial: Partial<ActiveWorkspaceState> = {}): ActiveWorkspaceStore & {
  saved: ActiveWorkspaceState[]
} {
  let current: ActiveWorkspaceState = { ...initialActiveWorkspaceState, ...initial }
  const saved: ActiveWorkspaceState[] = []
  return {
    saved,
    read: () => current,
    write: (next) => {
      current = next
      saved.push(next)
    },
  }
}

function fakeRegistry(
  initial: readonly GatewaySnapshot[],
  orgIds: readonly string[] = [],
): ActiveWorkspaceRegistry & {
  setGateways(next: readonly GatewaySnapshot[], nextOrgIds?: readonly string[]): void
  removed: string[]
} {
  let gateways = [...initial]
  let orgs = new Set(orgIds)
  const listeners = new Set<(g: readonly GatewaySnapshot[]) => void>()
  const removed: string[] = []
  return {
    removed,
    list: () => gateways,
    organizations: () => gateways.filter((g) => !g.isLocal && orgs.has(g.gatewayId)),
    subscribe(listener) {
      listeners.add(listener)
      listener(gateways)
      return () => listeners.delete(listener)
    },
    reconnect: () => {},
    async remove(gatewayId) {
      removed.push(gatewayId)
      gateways = gateways.filter((g) => g.gatewayId !== gatewayId)
      orgs.delete(gatewayId)
      for (const listener of [...listeners]) listener(gateways)
    },
    setGateways(next, nextOrgIds) {
      gateways = [...next]
      if (nextOrgIds !== undefined) orgs = new Set(nextOrgIds)
      for (const listener of [...listeners]) listener(gateways)
    },
  }
}

describe("createActiveWorkspaceController", () => {
  it("[WORKSP-002|test|starts-in-personal] starts in Personal the first time, with nothing to choose", () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const registry = fakeRegistry([local])
    const controller = createActiveWorkspaceController({ registry, store: fakeStore() })

    expect(controller.snapshot()).toEqual({
      activeWorkspaceId: LOCAL_GATEWAY_ID,
      activeGateway: local,
      workspaces: [local],
      isLocal: true,
      activeLabel: "Personal",
    })
    controller.dispose()
  })

  it("starts in the team the person left off in", () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const org = gateway("org-acme", { label: "Acme" })
    const registry = fakeRegistry([local, org], ["org-acme"])
    const store = fakeStore({ activeWorkspaceId: "org-acme" })
    const controller = createActiveWorkspaceController({ registry, store })

    expect(controller.snapshot()).toMatchObject({
      activeWorkspaceId: "org-acme",
      isLocal: false,
      activeLabel: "Acme",
      workspaces: [local, org],
    })
    controller.dispose()
  })

  it("switches workspaces, ignores unknown IDs, and keeps non-org gateways out of workspaces", () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const org = gateway("org-acme", { label: "Acme" })
    const ssh = gateway("ssh-1", {
      label: "devbox",
      sshHost: { alias: "devbox", registrationId: "r1" },
    })
    const registry = fakeRegistry([local, org, ssh], ["org-acme"])
    const store = fakeStore()
    const controller = createActiveWorkspaceController({ registry, store })

    expect(controller.snapshot().workspaces).toEqual([local, org])

    controller.switchWorkspace("ssh-1")
    expect(controller.snapshot().activeWorkspaceId).toBe(LOCAL_GATEWAY_ID)

    controller.switchWorkspace("org-acme")
    expect(controller.snapshot().activeWorkspaceId).toBe("org-acme")
    expect(controller.snapshot().activeLabel).toBe("Acme")
    expect(controller.snapshot().isLocal).toBe(false)

    controller.switchWorkspace(LOCAL_GATEWAY_ID)
    expect(controller.snapshot().activeWorkspaceId).toBe(LOCAL_GATEWAY_ID)
    expect(controller.snapshot().isLocal).toBe(true)
    controller.dispose()
  })

  it("reconciles back to local when active org is removed or signed out", async () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const org = gateway("org-acme", { label: "Acme" })
    const registry = fakeRegistry([local, org], ["org-acme"])
    const store = fakeStore({ activeWorkspaceId: "org-acme" })
    const controller = createActiveWorkspaceController({ registry, store })

    await controller.signOutOrganization("org-acme")
    expect(registry.removed).toEqual(["org-acme"])
    expect(controller.snapshot().activeWorkspaceId).toBe(LOCAL_GATEWAY_ID)
    expect(controller.snapshot().workspaces).toEqual([local])

    const org2 = gateway("org-globex", { label: "Globex" })
    registry.setGateways([local, org2], ["org-globex"])
    controller.joinSucceeded("org-globex")
    expect(controller.snapshot().activeWorkspaceId).toBe("org-globex")

    registry.setGateways([local], [])
    expect(controller.snapshot().activeWorkspaceId).toBe(LOCAL_GATEWAY_ID)
    controller.dispose()
  })

  it("ignores stale signOutOrganization completion if the user switched workspaces while remove was in flight", async () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const acme = gateway("org-acme", { label: "Acme" })
    const globex = gateway("org-globex", { label: "Globex" })
    let gateways = [local, acme, globex]
    const orgs = new Set(["org-acme", "org-globex"])
    const listeners = new Set<(g: readonly GatewaySnapshot[]) => void>()
    let resolveRemove!: () => void
    const registry: ActiveWorkspaceRegistry = {
      list: () => gateways,
      organizations: () => gateways.filter((g) => !g.isLocal && orgs.has(g.gatewayId)),
      subscribe(listener) {
        listeners.add(listener)
        listener(gateways)
        return () => listeners.delete(listener)
      },
      reconnect: () => {},
      remove(gatewayId) {
        return new Promise<void>((resolve) => {
          resolveRemove = () => {
            gateways = gateways.filter((g) => g.gatewayId !== gatewayId)
            orgs.delete(gatewayId)
            for (const listener of [...listeners]) listener(gateways)
            resolve()
          }
        })
      },
    }
    const store = fakeStore({ activeWorkspaceId: "org-acme" })
    const controller = createActiveWorkspaceController({ registry, store })

    const pendingSignOut = controller.signOutOrganization("org-acme")
    controller.switchWorkspace("org-globex")
    expect(controller.snapshot().activeWorkspaceId).toBe("org-globex")

    resolveRemove()
    await pendingSignOut

    expect(controller.snapshot().activeWorkspaceId).toBe("org-globex")
    expect(controller.snapshot().workspaces).toEqual([local, globex])
    controller.dispose()
  })

  it("retains a signed-out persisted organization as selected across restart", () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const org = gateway("org-acme", {
      label: "Acme",
      isOrganization: true,
      status: "auth-refused",
    })
    const registry = fakeRegistry([local, org], ["org-acme"])
    const store = fakeStore({ activeWorkspaceId: "org-acme" })
    const controller = createActiveWorkspaceController({ registry, store })

    const snap = controller.snapshot()
    expect(snap.activeWorkspaceId).toBe("org-acme")
    expect(snap.activeGateway?.isOrganization).toBe(true)
    expect(snap.activeGateway?.status).toBe("auth-refused")
    expect(snap.workspaces).toEqual([local, org])
    expect(workspaceConnectionLabel(snap.activeGateway!.status)).toBe("Signed out")
    controller.dispose()
  })

  it("stops notifying listeners after dispose", () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const registry = fakeRegistry([local])
    const store = fakeStore()
    const controller = createActiveWorkspaceController({ registry, store })
    const listener = vi.fn()
    controller.subscribe(listener)
    expect(listener).toHaveBeenCalledTimes(1)

    controller.dispose()
    controller.switchWorkspace(LOCAL_GATEWAY_ID)
    expect(listener).toHaveBeenCalledTimes(1)
  })
})

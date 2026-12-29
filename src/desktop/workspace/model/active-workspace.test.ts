import { describe, expect, it } from "vitest"
import {
  belongsToActiveWorkspace,
  gatewaysReadIn,
  initialActiveWorkspaceState,
  isWorkspaceGateway,
  reconcileActiveWorkspace,
  spaceName,
  stepActiveWorkspace,
  workspaceConnectionLabel,
  workspaceGateways,
  type ActiveWorkspaceEvent,
  type ActiveWorkspaceState,
  type WorkspaceConnectionLabel,
} from "./active-workspace"
import {
  LOCAL_GATEWAY_ID,
  type GatewayConnectionState,
  type GatewaySnapshot,
} from "./gateway-id"

function snapshot(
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

describe("workspaceConnectionLabel", () => {
  it("maps every GatewayConnectionState to its workspace label", () => {
    const expected: Record<GatewayConnectionState, WorkspaceConnectionLabel> = {
      connected: "Connected",
      connecting: "Signing in",
      reconnecting: "Signing in",
      waking: "Signing in",
      "auth-refused": "Signed out",
      disconnected: "Unreachable",
      refused: "Unreachable",
    }
    for (const [status, label] of Object.entries(expected) as [
      GatewayConnectionState,
      WorkspaceConnectionLabel,
    ][]) {
      expect(workspaceConnectionLabel(status)).toBe(label)
    }
  })
})

it("[WORKSP-003|test|personal-and-teams] names this device's space Personal and a team by its own name", () => {
  expect(spaceName(snapshot(LOCAL_GATEWAY_ID, { label: "Studio Mac" }))).toBe("Personal")
  expect(spaceName(snapshot("org-a", { label: "Acme" }))).toBe("Acme")
})

describe("isWorkspaceGateway & workspaceGateways", () => {
  it("includes local first, then joined organizations in registry order, excluding non-org remotes", () => {
    const orgA = snapshot("org-a", { label: "Acme" })
    const ssh = snapshot("ssh-box", {
      label: "dev-box",
      sshHost: { alias: "dev-box", registrationId: "r1" },
    })
    const cloud = snapshot("cloud-1", {
      label: "Boat VM",
      cloudBox: { boxId: "b1", cloud: "boat" },
    })
    const local = snapshot(LOCAL_GATEWAY_ID)
    const orgB = snapshot("org-b", { label: "Globex" })
    const orgIds = new Set(["org-a", "org-b"])

    expect(isWorkspaceGateway(local, orgIds)).toBe(true)
    expect(isWorkspaceGateway(orgA, orgIds)).toBe(true)
    expect(isWorkspaceGateway(ssh, orgIds)).toBe(false)
    expect(isWorkspaceGateway(cloud, orgIds)).toBe(false)

    expect(workspaceGateways([orgA, ssh, local, cloud, orgB], orgIds)).toEqual([
      local,
      orgA,
      orgB,
    ])
  })
})

describe("reconcileActiveWorkspace & stepActiveWorkspace", () => {
  it("opens where the person left off, and in Personal the first time", () => {
    expect(reconcileActiveWorkspace(initialActiveWorkspaceState, new Set())).toEqual({
      activeWorkspaceId: LOCAL_GATEWAY_ID,
    })
    expect(
      reconcileActiveWorkspace({ activeWorkspaceId: "org-1" }, new Set(["org-1"])),
    ).toEqual({ activeWorkspaceId: "org-1" })
  })

  it("falls back to local when stored activeWorkspaceId is no longer in registry", () => {
    const state = reconcileActiveWorkspace(
      { activeWorkspaceId: "removed-org" },
      new Set(["org-1"]),
    )
    expect(state).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })
  })

  it("handles switch, join-succeeded, sign-out, and gateways-updated", () => {
    const orgs = new Set(["org-1", "org-2"])
    let state = stepActiveWorkspace(
      initialActiveWorkspaceState,
      { type: "switch", gatewayId: "unknown" },
      orgs,
    )
    expect(state).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })

    state = stepActiveWorkspace(state, { type: "switch", gatewayId: "org-1" }, orgs)
    expect(state).toEqual({ activeWorkspaceId: "org-1" })

    state = stepActiveWorkspace(
      state,
      { type: "sign-out", gatewayId: "org-2" },
      new Set(["org-1"]),
    )
    expect(state).toEqual({ activeWorkspaceId: "org-1" })

    state = stepActiveWorkspace(
      state,
      { type: "sign-out", gatewayId: "org-1" },
      new Set(),
    )
    expect(state).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })

    state = stepActiveWorkspace(
      initialActiveWorkspaceState,
      { type: "join-succeeded", gatewayId: "org-3" },
      new Set(["org-3"]),
    )
    expect(state).toEqual({ activeWorkspaceId: "org-3" })

    state = stepActiveWorkspace(state, { type: "gateways-updated" }, new Set())
    expect(state).toEqual({ activeWorkspaceId: LOCAL_GATEWAY_ID })
  })

  it("scopes entities via belongsToActiveWorkspace and excludes removed organizations from This Mac", () => {
    const orgs = new Set(["org-1", "org-2"])
    const knownGateways = new Set([
      LOCAL_GATEWAY_ID,
      "ssh-host",
      "cloud-box",
      "org-1",
      "org-2",
    ])
    expect(
      belongsToActiveWorkspace(undefined, LOCAL_GATEWAY_ID, orgs, knownGateways),
    ).toBe(true)
    expect(
      belongsToActiveWorkspace(LOCAL_GATEWAY_ID, LOCAL_GATEWAY_ID, orgs, knownGateways),
    ).toBe(true)
    expect(
      belongsToActiveWorkspace("ssh-host", LOCAL_GATEWAY_ID, orgs, knownGateways),
    ).toBe(true)
    expect(
      belongsToActiveWorkspace("cloud-box", LOCAL_GATEWAY_ID, orgs, knownGateways),
    ).toBe(true)
    expect(belongsToActiveWorkspace("org-1", LOCAL_GATEWAY_ID, orgs, knownGateways)).toBe(
      false,
    )
    expect(
      belongsToActiveWorkspace("removed-org", LOCAL_GATEWAY_ID, orgs, knownGateways),
    ).toBe(false)

    expect(belongsToActiveWorkspace("org-1", "org-1", orgs, knownGateways)).toBe(true)
    expect(belongsToActiveWorkspace("org-2", "org-1", orgs, knownGateways)).toBe(false)
    expect(belongsToActiveWorkspace(LOCAL_GATEWAY_ID, "org-1", orgs, knownGateways)).toBe(
      false,
    )
    expect(belongsToActiveWorkspace(undefined, "org-1", orgs, knownGateways)).toBe(false)
  })

  it("[WORKSP-001|property] every state x event transition preserves the active-workspace invariant", () => {
    const candidateIds = [LOCAL_GATEWAY_ID, "org-a", "org-b", "org-c", "unknown"]
    const orgSubsets: ReadonlySet<string>[] = [
      new Set(),
      new Set(["org-a"]),
      new Set(["org-a", "org-b"]),
      new Set(["org-b", "org-c"]),
    ]

    const assertInvariant = (
      state: ActiveWorkspaceState,
      validIds: ReadonlySet<string>,
    ) => {
      const valid =
        state.activeWorkspaceId === LOCAL_GATEWAY_ID ||
        validIds.has(state.activeWorkspaceId)
      expect(valid).toBe(true)
    }

    for (const initialOrgs of orgSubsets) {
      for (const storedId of candidateIds) {
        {
          const initial = reconcileActiveWorkspace(
            { activeWorkspaceId: storedId },
            initialOrgs,
          )
          assertInvariant(initial, initialOrgs)

          const events: { event: ActiveWorkspaceEvent; nextOrgs: ReadonlySet<string> }[] =
            [
              ...candidateIds.map((gatewayId) => ({
                event: { type: "switch", gatewayId } as const,
                nextOrgs: initialOrgs,
              })),
              ...["org-a", "org-b", "org-c"].map((gatewayId) => {
                const nextOrgs = new Set(initialOrgs)
                nextOrgs.add(gatewayId)
                return {
                  event: { type: "join-succeeded", gatewayId } as const,
                  nextOrgs,
                }
              }),
              ...candidateIds.map((gatewayId) => {
                const nextOrgs = new Set(initialOrgs)
                nextOrgs.delete(gatewayId)
                return {
                  event: { type: "sign-out", gatewayId } as const,
                  nextOrgs,
                }
              }),
              ...orgSubsets.map((nextOrgs) => ({
                event: { type: "gateways-updated" } as const,
                nextOrgs,
              })),
            ]

          for (const { event, nextOrgs } of events) {
            const next = stepActiveWorkspace(initial, event, nextOrgs)
            assertInvariant(next, nextOrgs)
            expect(reconcileActiveWorkspace(next, nextOrgs)).toEqual(next)
          }
        }
      }
    }
  })
})

it("reads the active gateway and only the connected ones its workspace holds", () => {
  const gateways = [
    snapshot(LOCAL_GATEWAY_ID),
    snapshot("ssh"),
    snapshot("asleep", { status: "disconnected" }),
    snapshot("org"),
  ]
  const orgs = new Set(["org"])
  expect(gatewaysReadIn(LOCAL_GATEWAY_ID, gateways, orgs)).toEqual([
    LOCAL_GATEWAY_ID,
    "ssh",
  ])
  expect(gatewaysReadIn("org", gateways, orgs)).toEqual(["org"])
})

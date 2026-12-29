import {
  pairedReaderPermissions,
  type PairingOwnerStatus,
  type PairingWaiting,
  type ConnectionReady,
} from "@nessa/client/internal"
import { answeringClient, losing, type Answers } from "@nessa/client/testing"
import { describe, expect, it, vi } from "vitest"
import vectors from "../../../../protocol/fixtures/device-fingerprint-vectors.json"
import { hexToBytes } from "../../settings/model/device-key"
import type { IntroducedPhone } from "../model/introduced-phones"
import { devicesGateway, type PairingNews } from "./devices-gateway"

const unused = {
  approve: async () => {
    throw new Error("not asked")
  },
  setAccountDevices: async () => {
    throw new Error("not asked")
  },
  deny: async () => {
    throw new Error("not asked")
  },
}

const machine = {
  hostname: "studio",
  os: "macos",
  osVersion: "26.1",
  arch: "aarch64",
  cpus: 8,
  cpuPermille: 100,
  memoryTotalBytes: 2,
  memoryUsedBytes: 1,
  diskTotalBytes: 2,
  diskUsedBytes: 1,
}

const session: ConnectionReady = {
  version: 1,
  gatewayId: "gateway",
  buildVersion: "1",
  principalId: "person",
  organizationId: "personal",
  membershipId: "m",
  credentialId: "own",
  audienceId: "gateway",
  expiresAtSeconds: null,
  complete: true,
  grants: [],
  methods: [],
}
const credential = (id: string, over: { revokedAtSeconds?: number } = {}) => ({
  id,
  principalId: "person",
  organizationId: "personal",
  audienceId: "gateway",
  grants: pairedReaderPermissions.map((action) => ({
    action,
    resource: { organizationId: "personal", id: "gateway" },
  })),
  issuedAtSeconds: 1,
  expiresAtSeconds: null,
  revokedAtSeconds: null,
  ...over,
})

function reading(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  return {
    gateway: devicesGateway({
      connected: async () => calls,
      machinesOn: async () => calls,
      pairing: unused,
    }),
    asked,
  }
}

describe("devicesGateway list", () => {
  it("reads the hub once: there are no workers to page through", async () => {
    const { gateway, asked } = reading({
      "machines.getOverview": () => ({ hub: machine, listening: "0.0.0.0:47650" }),
    })
    expect(await gateway.list()).toEqual({
      ok: true,
      value: { hub: machine, listening: "0.0.0.0:47650" },
    })
    expect(asked).toEqual([{ method: "machines.getOverview", params: {} }])
  })

  it("reads a hub it could not read as none, and a failed read as unanswered", async () => {
    const empty = reading({ "machines.getOverview": () => ({}) })
    expect(await empty.gateway.list()).toEqual({ ok: true, value: {} })
    const failing = reading({
      "machines.getOverview": () => {
        throw losing()
      },
    })
    expect(await failing.gateway.list()).toEqual({ ok: false })
  })

  it("reads a machine from its own gateway, and one that is gone as unanswered", async () => {
    const box = { ...machine, hostname: "box" }
    const far = answeringClient({ "machines.getOverview": () => ({ hub: box }) })
    const near = answeringClient({})
    const gateway = devicesGateway({
      connected: async () => near.calls,
      machinesOn: async (gatewayId) => {
        if (gatewayId !== "gw-box") throw losing()
        return far.calls
      },
      pairing: unused,
    })
    expect(await gateway.load("gw-box")).toEqual({ ok: true, value: box })
    expect(await gateway.load("gw-gone")).toEqual({ ok: false })
    expect(near.asked).toEqual([])
  })

  it("lists every page of linked devices, without the window's own and the revoked", async () => {
    const { gateway, asked } = reading({
      "connection.get": () => session,
      "credentials.list": ({ after }) =>
        after === undefined
          ? { items: [credential("own"), credential("phone")], next: "phone" }
          : {
              items: [
                credential("revoked", { revokedAtSeconds: 2 }),
                credential("tablet"),
              ],
              outdated: ["tablet"],
            },
    })
    expect(await gateway.linked()).toEqual({
      ok: true,
      value: [
        { credentialId: "phone", issuedAt: 1, access: "shared" },
        { credentialId: "tablet", issuedAt: 1, access: "outdated" },
      ],
    })
    expect(asked.filter(({ method }) => method === "credentials.list")).toEqual([
      { method: "credentials.list", params: {} },
      { method: "credentials.list", params: { after: "phone" } },
    ])
  })
})

const phoneKey = hexToBytes(vectors.deviceKey) ?? []
const invitationId = Array.from({ length: 16 }, (_, index) => index)

function waitingStatus(overrides: Partial<PairingOwnerStatus> = {}): PairingOwnerStatus {
  return {
    invitationId,
    consentId: Array.from({ length: 16 }, () => 9),
    generation: 1,
    class: "gateway-conversation-read",
    grant: {
      action: "sessions.history",
      resource: { organizationId: "personal", id: "gateway" },
    },
    createdAtMs: 1_000,
    expiresAtMs: 901_000,
    phase: "claimed",
    claimedDeviceKey: phoneKey,
    cleanupPending: false,
    introduction: {
      source: "nessaCloud",
      deviceName: "Saurav’s iPhone",
      platform: "ios",
      phoneKey: Array.from({ length: 32 }, () => 3),
    },
    ...overrides,
  }
}

function followed(options: Pick<Parameters<typeof devicesGateway>[0], "pairing">) {
  return {
    ...options,
    connected: async () => answeringClient({}).calls,
    machinesOn: async () => answeringClient({}).calls,
    followClient: (listener: (client: PairingNews) => void) => {
      listener({
        on: (_event, handler) => {
          handler({ items: [waitingStatus()] })
          return () => {}
        },
      })
      return () => {}
    },
  }
}

const heardBy = (gateway: ReturnType<typeof devicesGateway>) =>
  new Promise<readonly IntroducedPhone[]>((resolve) => gateway.onWaiting(resolve))

describe("devicesGateway introduced phones", () => {
  it("reads the waiting phones the gateway pushed, with the short fingerprint the phone shows", async () => {
    const phones = await heardBy(devicesGateway(followed({ pairing: unused })))
    expect(phones).toEqual([
      {
        invitationId: "000102030405060708090a0b0c0d0e0f",
        deviceKey: vectors.deviceKey,
        deviceName: "Saurav’s iPhone",
        platform: "iPhone",
        fingerprint: vectors.fingerprint,
        shortFingerprint: vectors.shortFingerprint,
        requestedAtMs: 1_000,
        expiresAtMs: 901_000,
      },
    ])
  })

  it("[NINTRO-002|test|allow-approves-claimed-key] Allow approves exactly the claimed key through Settings' pairing gateway", async () => {
    const asked: unknown[] = []
    const gateway = devicesGateway(
      followed({
        pairing: {
          ...unused,
          approve: async (...args) => {
            asked.push(args)
            return {
              ok: true,
              value: {
                enrollment: { invitationId: args[0], phase: "active", expiresAtMs: 0 },
              },
            }
          },
        },
      }),
    )
    const [asking] = await heardBy(gateway)
    if (!asking) throw new Error("no phone")
    expect((await gateway.allow(asking)).ok).toBe(true)
    expect(asked).toEqual([["000102030405060708090a0b0c0d0e0f", vectors.deviceKey]])
  })

  it("[NINTRO-003|test|decline-denies] Decline denies the request", async () => {
    const asked: unknown[] = []
    const gateway = devicesGateway(
      followed({
        pairing: {
          ...unused,
          deny: async (...args) => {
            asked.push(args)
            return {
              ok: true,
              value: { invitationId: args[0], phase: "terminal", expiresAtMs: 0 },
            }
          },
        },
      }),
    )
    const [asking] = await heardBy(gateway)
    if (!asking) throw new Error("no phone")
    expect((await gateway.decline(asking)).ok).toBe(true)
    expect(asked).toEqual([["000102030405060708090a0b0c0d0e0f"]])
  })

  it("hears each client's waiting snapshots, lets the last client go, and ignores one it cannot read", async () => {
    const listeners = new Map<string, (payload: PairingWaiting) => void>()
    const clientNamed = (name: string) =>
      ({
        on: (event: string, handler: (payload: PairingWaiting) => void) => {
          expect(event).toBe("pairings.waitingChanged")
          listeners.set(name, handler)
          return () => listeners.delete(name)
        },
      }) as unknown as PairingNews
    let follow: (client: PairingNews) => void = () => {}
    const gateway = devicesGateway({
      connected: async () => answeringClient({}).calls,
      machinesOn: async () => answeringClient({}).calls,
      pairing: unused,
      followClient: (listener) => {
        follow = listener
        return () => {
          follow = () => {}
        }
      },
    })
    const heard: string[][] = []
    const stop = gateway.onWaiting((phones) =>
      heard.push(phones.map((p) => p.deviceName)),
    )
    follow(clientNamed("first"))
    follow(clientNamed("second"))
    expect([...listeners.keys()]).toEqual(["second"])
    listeners.get("second")?.({ items: [waitingStatus()] })
    await vi.waitFor(() => expect(heard).toEqual([["Saurav’s iPhone"]]))
    listeners.get("second")?.({ items: [{ broken: true }] } as unknown as PairingWaiting)
    listeners.get("second")?.({ items: [] })
    await vi.waitFor(() => expect(heard).toEqual([["Saurav’s iPhone"], []]))
    stop()
    expect(listeners.size).toBe(0)
  })

  it("fans one subscription out to every listener and hands a late one the latest snapshot", async () => {
    let subscribed = 0
    let push: (payload: PairingWaiting) => void = () => {}
    const client = {
      on: (_event: string, handler: (payload: PairingWaiting) => void) => {
        subscribed += 1
        push = handler
        return () => {
          subscribed -= 1
        }
      },
    } as unknown as PairingNews
    const gateway = devicesGateway({
      connected: async () => answeringClient({}).calls,
      machinesOn: async () => answeringClient({}).calls,
      pairing: unused,
      followClient: (listener) => {
        listener(client)
        return () => {}
      },
    })
    const page: string[][] = []
    const notice: string[][] = []
    const stopPage = gateway.onWaiting((phones) =>
      page.push(phones.map((p) => p.deviceName)),
    )
    const stopNotice = gateway.onWaiting((phones) =>
      notice.push(phones.map((p) => p.deviceName)),
    )
    expect(subscribed).toBe(1)
    push({ items: [waitingStatus()] })
    await vi.waitFor(() => expect(page).toEqual([["Saurav’s iPhone"]]))
    expect(notice).toEqual([["Saurav’s iPhone"]])
    const badge: string[][] = []
    const stopBadge = gateway.onWaiting((phones) =>
      badge.push(phones.map((p) => p.deviceName)),
    )
    expect(badge).toEqual([["Saurav’s iPhone"]])
    expect(subscribed).toBe(1)
    stopPage()
    stopNotice()
    expect(subscribed).toBe(1)
    stopBadge()
    expect(subscribed).toBe(0)
  })
})

import type { PairingOwnerStatus, PairingWaiting } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import vectors from "../../../../protocol/fixtures/nessa-cloud-devices-vectors.json"
import { hexToBytes } from "../../settings/model/device-key"
import { devicesGateway, type DevicesClient } from "./devices-gateway"

const unused = {
  approve: async () => {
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

describe("devicesGateway list", () => {
  it("reads the hub once: there are no workers to page through", async () => {
    const asked: unknown[] = []
    const devices = {
      list: async (...args: unknown[]) => {
        asked.push(args)
        return { hub: machine, listening: "0.0.0.0:47650" }
      },
    }
    const connected = { devices } as unknown as DevicesClient
    const read = await devicesGateway({
      connected: async () => connected,
      pairing: unused,
    }).list()
    expect(read).toEqual({
      ok: true,
      value: { hub: machine, listening: "0.0.0.0:47650" },
    })
    expect(asked).toEqual([[]])
  })

  it("reads a hub it could not read as none, and a failed read as unanswered", async () => {
    const empty = { devices: { list: async () => ({}) } } as unknown as DevicesClient
    expect(
      await devicesGateway({ connected: async () => empty, pairing: unused }).list(),
    ).toEqual({
      ok: true,
      value: {},
    })
    const failing = {
      devices: {
        list: async () => {
          throw new Error("down")
        },
      },
    } as unknown as DevicesClient
    expect(
      await devicesGateway({ connected: async () => failing, pairing: unused }).list(),
    ).toEqual({
      ok: false,
    })
  })
})

const phoneKey = hexToBytes(vectors.publicKeys.phoneDeviceKey) ?? []
const invitationId = Array.from({ length: 16 }, (_, index) => index)

function waitingStatus(overrides: Partial<PairingOwnerStatus> = {}): PairingOwnerStatus {
  return {
    invitationId,
    consentId: Array.from({ length: 16 }, () => 9),
    generation: 1,
    class: "gateway-conversation-read",
    grant: {
      action: "conversation.read",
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

describe("devicesGateway introduced phones", () => {
  it("reads the waiting phones from pairing.pending, with the short fingerprint the phone shows", async () => {
    const client = {
      pairing: { pending: async () => ({ complete: true, items: [waitingStatus()] }) },
    } as unknown as DevicesClient
    const read = await devicesGateway({
      connected: async () => client,
      pairing: unused,
    }).introduced()
    expect(read).toEqual({
      ok: true,
      value: [
        {
          invitationId: "000102030405060708090a0b0c0d0e0f",
          deviceKey: vectors.publicKeys.phoneDeviceKey,
          deviceName: "Saurav’s iPhone",
          platform: "iPhone",
          fingerprint: vectors.fingerprint.phoneDeviceFingerprint,
          shortFingerprint: vectors.fingerprint.phoneDeviceShortFingerprint,
          requestedAtMs: 1_000,
          expiresAtMs: 901_000,
        },
      ],
    })
  })

  it("[NINTRO-002|test|allow-approves-claimed-key] Allow approves exactly the claimed key through Settings' pairing gateway", async () => {
    const asked: unknown[] = []
    const client = {
      pairing: { pending: async () => ({ complete: true, items: [waitingStatus()] }) },
    } as unknown as DevicesClient
    const gateway = devicesGateway({
      connected: async () => client,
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
    })
    const read = await gateway.introduced()
    if (!read.ok || !read.value[0]) throw new Error("no phone")
    expect((await gateway.allow(read.value[0])).ok).toBe(true)
    expect(asked).toEqual([
      ["000102030405060708090a0b0c0d0e0f", vectors.publicKeys.phoneDeviceKey],
    ])
  })

  it("[NINTRO-003|test|decline-denies] Decline denies the request", async () => {
    const asked: unknown[] = []
    const client = {
      pairing: { pending: async () => ({ complete: true, items: [waitingStatus()] }) },
    } as unknown as DevicesClient
    const gateway = devicesGateway({
      connected: async () => client,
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
    })
    const read = await gateway.introduced()
    if (!read.ok || !read.value[0]) throw new Error("no phone")
    expect((await gateway.decline(read.value[0])).ok).toBe(true)
    expect(asked).toEqual([["000102030405060708090a0b0c0d0e0f"]])
  })

  it("hears each client's waiting snapshots, lets the last client go, and ignores one it cannot read", async () => {
    const listeners = new Map<string, (payload: PairingWaiting) => void>()
    const clientNamed = (name: string) =>
      ({
        on: (event: string, handler: (payload: PairingWaiting) => void) => {
          expect(event).toBe("pairing.waiting")
          listeners.set(name, handler)
          return () => listeners.delete(name)
        },
      }) as unknown as DevicesClient
    let follow: (client: DevicesClient) => void = () => {}
    const gateway = devicesGateway({
      connected: async () => clientNamed("unused"),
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
    } as unknown as DevicesClient
    const gateway = devicesGateway({
      connected: async () => client,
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

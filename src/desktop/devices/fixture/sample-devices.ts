import type { PairingOwnerStatus } from "@nessa/client/internal"
import type { GatewaySnapshot } from "../../workspace"
import type { DevicesGateway } from "../adapters/devices-gateway"
import type { GatewayPairing } from "../adapters/gateway-pairing"
import type { DeviceMachine } from "../model/devices"
import type { IntroducedPhone } from "../model/introduced-phones"

const params = new URLSearchParams(window.location.search)
const answer = params.get("answer")
export const sampleNow = 1_700_086_400_000
const GB = 1024 ** 3

const phone: IntroducedPhone = {
  invitationId: "000102030405060708090a0b0c0d0e0f",
  deviceKey: "d759793bbc13a2819a827c76adb6fba8a49aee007f49f2d0992d99b825ad2c48",
  deviceName: "Saurav’s iPhone",
  platform: "iPhone",
  fingerprint: "f98d04c078515fd84c171fd3bb49a676cf3731d990aca999176b4f8796bac3a4",
  shortFingerprint: "F98D 04C0 7851 5FD8",
  requestedAtMs: sampleNow - 120_000,
  expiresAtMs: params.has("expired") ? sampleNow - 1 : sampleNow + 780_000,
}

const pending = () => new Promise<never>(() => {})

type Waiting = (phones: readonly IntroducedPhone[]) => void
const listeners = new Set<Waiting>()
let waiting: readonly IntroducedPhone[] = params.has("quiet") ? [] : [phone]
const leaves = () => {
  waiting = []
  for (const listener of listeners) listener(waiting)
}

const invitation = (extra: Partial<PairingOwnerStatus> = {}): PairingOwnerStatus => ({
  invitationId: Array(16).fill(1),
  consentId: Array(16).fill(2),
  generation: 1,
  class: "peer-gateway-conversation-read",
  grant: {
    action: "sessions.history",
    resource: { organizationId: "org", id: "gateway" },
  },
  createdAtMs: sampleNow - 120_000,
  expiresAtMs: sampleNow + 480_000,
  phase: "available",
  cleanupPending: false,
  samePerson: false,
  ...extra,
})
const claimed = invitation({ phase: "claimed", claimedDeviceKey: Array(32).fill(7) })
const pairing = params.get("pairing")

const gatewayPairing: GatewayPairing = {
  after: () => () => {},
  open: async () => ({
    close: () => {},
    pairing: {
      pending: async () => ({
        complete: true,
        items:
          pairing === "unfinished"
            ? [claimed, invitation({ invitationId: Array(16).fill(3), samePerson: true })]
            : [],
      }),
      create: async ({ samePerson }) => ({
        code: "ABCD-EFGH",
        status: invitation({ samePerson: samePerson ?? false }),
      }),
      status: async () => claimed,
      approve: async () => ({ status: invitation({ phase: "active" }) }),
      cancel: async () => invitation({ phase: "terminal" }),
    },
  }),
}

const studio: DeviceMachine = {
  hostname: "Studio",
  os: "macos",
  osVersion: "26.1",
  arch: "aarch64",
  cpus: 16,
  cpuPermille: 240,
  memoryTotalBytes: 64 * GB,
  memoryUsedBytes: 21 * GB,
  diskTotalBytes: 1024 * GB,
  diskUsedBytes: 312 * GB,
}
const devbox: DeviceMachine = {
  hostname: "devbox",
  os: "linux",
  osVersion: "24.04",
  arch: "x86_64",
  cpus: 8,
  cpuPermille: 710,
  memoryTotalBytes: 32 * GB,
  memoryUsedBytes: 27 * GB,
  diskTotalBytes: 512 * GB,
  diskUsedBytes: 190 * GB,
}

const thisMac: GatewaySnapshot = {
  gatewayId: "local",
  label: "This Mac",
  url: "local",
  isLocal: true,
  status: "connected",
  updatedAtMs: sampleNow,
}
export const sampleMachines: readonly GatewaySnapshot[] = [
  thisMac,
  {
    ...thisMac,
    gatewayId: "devbox",
    label: "devbox",
    url: "ws://127.0.0.1:47700",
    isLocal: false,
    sshHost: { alias: "devbox", registrationId: "devbox" },
  },
  {
    ...thisMac,
    gatewayId: "build-arm",
    label: "build-arm",
    url: "wss://build-arm.example.com",
    isLocal: false,
    status: "disconnected",
  },
]

export const sampleDevices: DevicesGateway = {
  gatewayPairing,
  pollMs: 60_000,
  list: async () => ({
    ok: true,
    value: {
      ...(pairing === "off" ? {} : { listening: "0.0.0.0:47650" }),
      hub: studio,
    },
  }),
  load: async (gatewayId) => ({
    ok: true,
    value: gatewayId === "devbox" ? devbox : studio,
  }),
  linked: async () => ({
    ok: true,
    value: [{ credentialId: "c1", issuedAt: 1_700_000_000, access: "full" }],
  }),
  allow: async () => {
    if (answer === "failed") return { ok: false, failure: { kind: "ineligible" } }
    if (answer !== "unsaved") return pending()
    leaves()
    return {
      ok: true,
      value: {
        enrollment: {
          invitationId: phone.invitationId,
          phase: "active",
          expiresAtMs: phone.expiresAtMs,
        },
      },
    }
  },
  decline: pending,
  alwaysAllow: () =>
    answer === "unsaved"
      ? Promise.resolve({ ok: false, failure: { kind: "unavailable" } })
      : pending(),
  onWaiting: (listener) => {
    listeners.add(listener)
    listener(waiting)
    return () => listeners.delete(listener)
  },
}

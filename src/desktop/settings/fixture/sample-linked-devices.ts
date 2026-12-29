import type { LinkedDevicesGateway } from "../adapters/linked-devices-gateway"
import type { AccountDevices } from "../model/account-devices"

const pending = () => new Promise<never>(() => {})

export const sampleLinkedDevices = (
  introduced: boolean,
  choiceUnread = false,
): LinkedDevicesGateway => {
  let saved: AccountDevices = "ask"
  return {
    pollMs: 0,
    switchWaitMs: 60_000,
    follow(handler) {
      handler({ type: "connected" })
      return () => {}
    },
    read: async () => ({
      ok: true,
      value: {
        kind: "on",
        enrollments: introduced
          ? [
              {
                invitationId: "000102030405060708090a0b0c0d0e0f",
                phase: "claimed",
                expiresAtMs: 1_700_087_200_000,
                deviceKey:
                  "d759793bbc13a2819a827c76adb6fba8a49aee007f49f2d0992d99b825ad2c48",
                fingerprint:
                  "f98d04c078515fd84c171fd3bb49a676cf3731d990aca999176b4f8796bac3a4",
                introduced: {
                  invitationId: "000102030405060708090a0b0c0d0e0f",
                  deviceKey:
                    "d759793bbc13a2819a827c76adb6fba8a49aee007f49f2d0992d99b825ad2c48",
                  deviceName: "Saurav’s iPhone",
                  platform: "iPhone",
                  fingerprint:
                    "f98d04c078515fd84c171fd3bb49a676cf3731d990aca999176b4f8796bac3a4",
                  shortFingerprint: "F98D 04C0 7851 5FD8",
                  requestedAtMs: 1_700_086_280_000,
                  expiresAtMs: 1_700_087_200_000,
                },
              },
            ]
          : [],
        devices: [
          { credentialId: "device-phone-1", issuedAt: 1_700_000_000, access: "full" },
        ],
      },
    }),
    tunnel: async () => ({
      ok: true,
      value: {
        enabled: false,
        mode: "quick",
        hasToken: false,
        ingress: "127.0.0.1:47651",
        status: "off",
      },
    }),
    setTunnel: pending,
    accountDevices: async () =>
      choiceUnread
        ? { ok: false, failure: { kind: "unavailable" } }
        : { ok: true, value: saved },
    setAccountDevices: async (value) => {
      saved = value
      return { ok: true, value }
    },
    create: pending,
    cancel: pending,
    refresh: pending,
    approve: pending,
    deny: pending,
    status: pending,
    revoke: pending,
    setLinking: pending,
  }
}

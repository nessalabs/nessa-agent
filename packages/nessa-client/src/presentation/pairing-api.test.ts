import { describe, expect, it, vi } from "vitest"

import { NessaPairingError, PairingRefusalCode } from "../application/pairing-error.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  PairingActivationStop,
  PairingEnrollee,
  PairingOwnerPhase,
} from "../generated/product.js"
import { pairingWaiting } from "../protocol/pairing-validate.js"
import { createPairingApi } from "./pairing-api.js"

const invitationId = Array.from({ length: 16 }, (_, index) => index)
const deviceKey = Array.from({ length: 32 }, (_, index) => index + 1)
const consentId = Array.from({ length: 16 }, (_, index) => 200 - index)

const status = {
  invitationId,
  consentId,
  generation: 1,
  class: "gateway-conversation-read",
  grant: {
    action: "conversation.read",
    resource: { organizationId: "personal", id: "gateway" },
  },
  createdAtMs: 1_000,
  expiresAtMs: 61_000,
  phase: PairingOwnerPhase.Available,
  cleanupPending: false,
}

function session(answer: (method: string, params: unknown) => unknown) {
  const calls: { method: string; params: unknown }[] = []
  const request = vi.fn(async (method: string, params: unknown) => {
    calls.push({ method, params })
    return answer(method, params)
  })
  return { api: createPairingApi({ request }), calls }
}

describe("client.pairing", () => {
  it("creates with an empty object and returns the code once", async () => {
    const { api, calls } = session(() => ({ code: "ABCD-2345", status }))
    const created = await api.create()
    expect(calls).toEqual([{ method: "pairing.create", params: {} }])
    expect(created.code).toBe("ABCD-2345")
    expect(created.status.phase).toBe("available")
  })

  it("passes the peer gateway and immutable same-person choice", async () => {
    const { api, calls } = session(() => ({
      code: "ABCD-2345",
      status: { ...status, class: "peer-gateway-conversation-read" },
    }))
    const created = await api.create({
      enrollee: PairingEnrollee.Gateway,
      samePerson: true,
    })
    expect(calls).toEqual([
      { method: "pairing.create", params: { enrollee: "gateway", samePerson: true } },
    ])
    expect(created.status.class).toBe("peer-gateway-conversation-read")
  })

  it("retains the canonical peer choice on every owner-status response", async () => {
    for (const choice of [false, true]) {
      for (const consentClass of [
        "peer-gateway-conversation-read",
        "peer-gateway-environment-serve",
      ]) {
        const saved = { ...status, class: consentClass, samePerson: choice }
        const { api } = session((method) => {
          if (method === "pairing.create") return { code: "ABCD-2345", status: saved }
          if (method === "pairing.pending")
            return { complete: true as const, items: [saved] }
          if (method === "pairing.approve") return { status: saved }
          return saved
        })
        // An environment credential paired by an older build is still read.
        const enrollee = PairingEnrollee.Gateway
        expect((await api.create({ enrollee })).status).toMatchObject({
          samePerson: choice,
        })
        expect((await api.pending()).items[0]).toMatchObject({ samePerson: choice })
        expect(await api.status(invitationId)).toMatchObject({ samePerson: choice })
        expect((await api.approve(invitationId, deviceKey)).status).toMatchObject({
          samePerson: choice,
        })
        expect(await api.cancel(invitationId)).toMatchObject({ samePerson: choice })
        expect(await api.deny(invitationId)).toMatchObject({ samePerson: choice })
      }
    }
  })

  it("keeps an absent legacy choice unknown and refuses malformed or non-peer choices", async () => {
    const legacy = session(() => ({ ...status, class: "peer-gateway-conversation-read" }))
    expect(await legacy.api.status(invitationId)).not.toHaveProperty("samePerson")
    for (const value of [null, "false", 0, {}]) {
      const malformed = session(() => ({
        ...status,
        class: "peer-gateway-conversation-read",
        samePerson: value,
      }))
      await expect(malformed.api.status(invitationId)).rejects.toBeInstanceOf(
        NessaPairingError,
      )
    }
    for (const consentClass of [
      "gateway-conversation-read",
      "gateway-owner-conversation-read-write",
    ]) {
      for (const value of [false, true]) {
        const nonPeer = session(() => ({
          ...status,
          class: consentClass,
          samePerson: value,
        }))
        await expect(nonPeer.api.status(invitationId)).rejects.toBeInstanceOf(
          NessaPairingError,
        )
      }
    }
  })

  it("lists pending enrollments and reads one by its invitation", async () => {
    const claimed = {
      ...status,
      phase: PairingOwnerPhase.Claimed,
      claimedDeviceKey: deviceKey,
    }
    const { api, calls } = session((method) =>
      method === "pairing.pending"
        ? { complete: true as const, items: [claimed] }
        : claimed,
    )
    expect((await api.pending()).items).toHaveLength(1)
    const read = await api.status(invitationId)
    expect(read.claimedDeviceKey).toEqual(deviceKey)
    expect(calls[1]).toEqual({
      method: "pairing.status",
      params: { invitationId },
    })
  })

  it("keeps a phone's introduction on a pending enrollment and on the waiting push", async () => {
    const introduction = {
      source: "nessaCloud" as const,
      deviceName: "Saurav’s iPhone",
      platform: "ios" as const,
      phoneKey: Array.from({ length: 32 }, () => 7),
    }
    const introduced = {
      ...status,
      class: "gateway-conversation-read",
      phase: PairingOwnerPhase.Claimed,
      claimedDeviceKey: deviceKey,
      introduction,
    }
    const { api } = session(() => ({ complete: true as const, items: [introduced] }))
    expect((await api.pending()).items[0]?.introduction).toEqual(introduction)
    expect(pairingWaiting({ items: [introduced] })).toEqual({ items: [introduced] })
    expect(pairingWaiting({ items: [] })).toEqual({ items: [] })
    expect(() =>
      pairingWaiting({
        items: [
          { ...introduced, introduction: { ...introduction, platform: "android" } },
        ],
      }),
    ).toThrow()
    expect(() =>
      pairingWaiting({ items: Array.from({ length: 5 }, () => introduced) }),
    ).toThrow()
  })

  it("approves the exact key and keeps a typed activation stop", async () => {
    const { api, calls } = session(() => ({
      status: { ...status, phase: PairingOwnerPhase.Staging },
      activationStopped: PairingActivationStop.Retryable,
    }))
    const approved = await api.approve(invitationId, deviceKey)
    expect(calls[0]?.params).toEqual({ invitationId, deviceKey })
    expect(approved.activationStopped).toBe("retryable")
    expect(approved.status.phase).toBe("staging")
  })

  it("turns linking on and keeps how it applies; a malformed answer is not believed", async () => {
    const { api, calls } = session(() => ({ enabled: true, applies: "restarting" }))
    expect(await api.setLinking(true)).toEqual({ enabled: true, applies: "restarting" })
    expect(calls).toEqual([{ method: "pairing.setLinking", params: { enabled: true } }])
    for (const applies of ["later", "restartRequired"]) {
      const odd = session(() => ({ enabled: true, applies }))
      await expect(odd.api.setLinking(true)).rejects.toBeInstanceOf(NessaPairingError)
    }
    const refused = session(() => {
      throw new NessaRpcError("pairing_address_in_use", "taken")
    })
    const error = await refused.api.setLinking(true).catch((cause: unknown) => cause)
    expect(error).toBeInstanceOf(NessaPairingError)
    expect((error as NessaPairingError).refusal).toBe(
      PairingRefusalCode.PairingAddressInUse,
    )
  })

  it("sets the tunnel with only the fields given; the token is never read back", async () => {
    const { api, calls } = session(() => ({
      enabled: true,
      mode: "named",
      applies: "restarting",
    }))
    expect(
      await api.setTunnel({
        enabled: true,
        mode: "named",
        hostname: "https://gw.example.com",
        token: "eyJh",
      }),
    ).toEqual({ enabled: true, mode: "named", applies: "restarting" })
    expect(calls[0]).toEqual({
      method: "pairing.setTunnel",
      params: {
        enabled: true,
        mode: "named",
        hostname: "https://gw.example.com",
        token: "eyJh",
      },
    })
    const odd = session(() => ({ enabled: true, mode: "mesh", applies: "unchanged" }))
    await expect(odd.api.setTunnel({ enabled: true })).rejects.toBeInstanceOf(
      NessaPairingError,
    )
    const off = session(() => {
      throw new NessaRpcError("pairing_linking_off", "linking is off")
    })
    const error = await off.api
      .setTunnel({ enabled: true })
      .catch((cause: unknown) => cause)
    expect((error as NessaPairingError).refusal).toBe(
      PairingRefusalCode.PairingLinkingOff,
    )
  })

  it("reads the tunnel, believing an address only while it is ready", async () => {
    const ready = {
      enabled: true,
      mode: "quick",
      hasToken: false,
      ingress: "127.0.0.1:47651",
      status: "ready",
      address: "https://a-b-c.trycloudflare.com",
    }
    const { api, calls } = session(() => ready)
    expect(await api.tunnel()).toEqual(ready)
    expect(calls).toEqual([{ method: "pairing.tunnel", params: {} }])
    for (const answer of [
      { ...ready, status: "starting" },
      { ...ready, address: undefined },
      { ...ready, status: "ready", failure: "start" },
      { ...ready, hasToken: "no" },
    ]) {
      const odd = session(() => answer)
      await expect(odd.api.tunnel()).rejects.toBeInstanceOf(NessaPairingError)
    }
    const failed = session(() => ({
      ...ready,
      status: "failed",
      address: undefined,
      failure: "not_ready",
    }))
    expect((await failed.api.tunnel()).failure).toBe("not_ready")
    const relayed = session(() => ({ ...ready, relay: "relay.example:7444" }))
    expect((await relayed.api.tunnel()).relay).toBe("relay.example:7444")
    const blank = session(() => ({ ...ready, relay: "" }))
    await expect(blank.api.tunnel()).rejects.toBeInstanceOf(NessaPairingError)
  })

  it("refuses a code this build knows, and leaves an unknown code untyped", async () => {
    const refused = session(() => {
      throw new NessaRpcError(PairingRefusalCode.PairingNotConfigured, "no")
    })
    const error = await refused.api.pending().then(
      () => undefined,
      (cause: unknown) => cause,
    )
    expect(error).toBeInstanceOf(NessaPairingError)
    expect((error as NessaPairingError).refusal).toBe("pairing_not_configured")

    const unknown = session(() => {
      throw new NessaRpcError("made_up", "no")
    })
    const other = await unknown.api.create().then(
      () => undefined,
      (cause: unknown) => cause,
    )
    expect((other as NessaPairingError).refusal).toBeUndefined()
  })

  it("does not believe a code of the wrong length", async () => {
    const { api } = session(() => ({ code: "ABCD", status }))
    const error = await api.create().then(
      () => undefined,
      (cause: unknown) => cause,
    )
    expect(error).toBeInstanceOf(NessaPairingError)
    expect((error as NessaPairingError).refusal).toBeUndefined()
  })
})

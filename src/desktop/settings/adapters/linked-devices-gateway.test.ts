import {
  PairingEnrollee,
  PairingRefusalCode,
  nessaRelay,
  ownerPhonePermissions,
  pairedReaderPermissions,
  managePermissions,
  readPermissions,
  workPermissions,
  type ConnectionState,
  type PairingsGetTunnelResult,
} from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import {
  failureOf,
  linkedDevicesGateway,
  type LinkedDevicesClient,
} from "./linked-devices-gateway"

const invitationId = Array.from({ length: 16 }, (_, index) => index)
const deviceKey = Array.from({ length: 32 }, () => 1)
const invitation = invitationId.map((byte) => byte.toString(16).padStart(2, "0")).join("")

const status = {
  invitationId,
  consentId: Array.from({ length: 16 }, () => 2),
  generation: 1,
  class: "gateway-conversation-read",
  grant: {
    action: "sessions.history",
    resource: { organizationId: "personal", id: "gateway" },
  },
  createdAtMs: 1_000,
  expiresAtMs: 61_000,
  phase: "available" as const,
  cleanupPending: false,
}

function credential(id: string, actions: string[], revokedAt: number | null = null) {
  return {
    id,
    principalId: "owner",
    organizationId: "personal",
    audienceId: "gateway",
    issuedAtSeconds: 1_700_000_000,
    expiresAtSeconds: null,
    revokedAtSeconds: revokedAt,
    grants: actions.map((action) => ({
      action,
      resource: { organizationId: "personal", id: "gateway" },
    })),
  }
}

const session = {
  version: 1 as const,
  gatewayId: "gateway",
  buildVersion: "0.2.1",
  principalId: "owner",
  organizationId: "personal",
  membershipId: "membership",
  credentialId: "session-credential",
  audienceId: "gateway",
  expiresAtSeconds: null,
  grants: [],
  complete: true as const,
  methods: [],
}

const refuses = (code: string) => () => {
  throw refusing(code)
}

function over(answers: Answers) {
  const { calls, asked } = answeringClient({
    "connection.get": () => session,
    "credentials.list": () => ({ items: [] }),
    "pairings.list": () => ({ complete: true, items: [] }),
    ...answers,
  })
  const client: LinkedDevicesClient = {
    ...calls,
    connectionState: { status: "connected" } as ConnectionState,
    onConnectionStateChange: () => () => {},
  }
  const gateway = linkedDevicesGateway({
    connected: async () => client,
    after: () => () => {},
    newId: () => "attempt",
    pollMs: 0,
  })
  return {
    gateway,
    sent: (method: string) =>
      asked.filter((each) => each.method === method).map(({ params }) => params),
  }
}

describe("failureOf", () => {
  it("L18: maps every pairing refusal, and an unknown code stays unanswered", () => {
    for (const code of Object.values(PairingRefusalCode)) {
      const failure = failureOf(refusing(code))
      expect(failure.kind).not.toBe("unanswered")
      expect(failure.kind).not.toContain("_")
    }
    expect(failureOf(refusing("made_up"))).toEqual({ kind: "unanswered" })
    expect(failureOf(new Error("lost"))).toEqual({ kind: "unanswered" })
  })

  it("maps a missing credential, and an unknown credential code stays unanswered", () => {
    expect(failureOf(refusing("credential_not_found"))).toEqual({
      kind: "credentialMissing",
    })
    expect(failureOf(refusing("made_up"))).toEqual({ kind: "unanswered" })
  })
})

describe("linkedDevicesGateway", () => {
  it("L2 and L3: linking off and a refused owner are successful reads", async () => {
    const off = over({ "pairings.list": refuses("not_supported") })
    await expect(off.gateway.read()).resolves.toEqual({
      ok: true,
      value: { kind: "off" },
    })
    expect(off.sent("credentials.list")).toEqual([])
    const refused = over({ "pairings.list": refuses("not_allowed") })
    await expect(refused.gateway.read()).resolves.toEqual({
      ok: true,
      value: { kind: "refused" },
    })
  })

  it("L20: lists only a non-revoked paired device credential that is not this session", async () => {
    const listed = [
      credential("session-credential", [...pairedReaderPermissions]),
      credential("owner", [...pairedReaderPermissions, ...managePermissions]),
      credential("revoked", [...pairedReaderPermissions], 10),
      credential("device-1", [...pairedReaderPermissions]),
      credential("phone", [...ownerPhonePermissions]),
      credential("everything", [...workPermissions, ...readPermissions]),
      credential("reordered", [...ownerPhonePermissions].reverse()),
      credential("made-again", ["nobody.used"]),
    ]
    const { gateway } = over({
      "credentials.list": () => ({
        items: [...listed].sort((a, b) => (a.id < b.id ? -1 : 1)),
        outdated: ["made-again"],
      }),
    })
    const read = await gateway.read()
    expect(read.ok && read.value.kind === "on" && read.value.devices).toEqual([
      { credentialId: "device-1", issuedAt: 1_700_000_000, access: "shared" },
      { credentialId: "made-again", issuedAt: 1_700_000_000, access: "outdated" },
      { credentialId: "phone", issuedAt: 1_700_000_000, access: "full" },
    ])
  })

  it("does not list devices when the session cannot be read", async () => {
    const { gateway } = over({
      "connection.get": () => {
        throw losing()
      },
      "credentials.list": () => ({
        items: [credential("device-1", [...pairedReaderPermissions])],
      }),
    })
    await expect(gateway.read()).resolves.toEqual({
      ok: false,
      failure: { kind: "unanswered" },
    })
  })

  it("keeps what the screen shows when only the device list is refused", async () => {
    const { gateway } = over({ "credentials.list": refuses("not_allowed") })
    await expect(gateway.read()).resolves.toEqual({
      ok: false,
      failure: { kind: "unanswered" },
    })
  })

  it("hashes the claimed key before the reducer sees it", async () => {
    const { gateway } = over({
      "pairings.list": () => ({
        complete: true,
        items: [{ ...status, phase: "claimed", claimedDeviceKey: deviceKey }],
      }),
    })
    const read = await gateway.read()
    expect(
      read.ok && read.value.kind === "on" && read.value.enrollments[0],
    ).toMatchObject({
      invitationId: invitation,
      phase: "claimed",
      fingerprint: "182ff9da701fd144e2fd2cd41da8ddba979eb01b2bf7fcc3376f4b1b2ecee4e7",
    })
  })

  it("reads the tunnel in the window's words; a failure this build does not know is other", async () => {
    const answer = {
      enabled: true,
      mode: "quick" as const,
      hasToken: false,
      ingress: "127.0.0.1:47651",
      status: "failed" as const,
      failure: "not_ready",
    }
    let answered: PairingsGetTunnelResult = answer
    const { gateway } = over({ "pairings.getTunnel": () => answered })
    const tunnel = () => gateway.tunnel()
    expect(await tunnel()).toEqual({
      ok: true,
      value: { ...answer, failure: "notReady" },
    })
    answered = { ...answer, failure: "quota" }
    expect(await tunnel()).toMatchObject({
      value: { failure: "other" },
    })
  })

  it("tells the Nessa relay from another relay the gateway serves through", async () => {
    const answer = {
      enabled: false,
      mode: "quick" as const,
      hasToken: false,
      ingress: "127.0.0.1:47651",
      status: "off" as const,
    }
    let answered: PairingsGetTunnelResult = { ...answer, relay: nessaRelay }
    const { gateway } = over({ "pairings.getTunnel": () => answered })
    const tunnel = () => gateway.tunnel()
    expect(await tunnel()).toEqual({
      ok: true,
      value: { ...answer, relay: { kind: "nessa" } },
    })
    answered = {
      ...answer,
      relay: "relay.example:7444",
    }
    expect(await tunnel()).toEqual({
      ok: true,
      value: { ...answer, relay: { kind: "other", address: "relay.example:7444" } },
    })
    answered = answer
    expect(await tunnel()).toEqual({ ok: true, value: answer })
  })

  it("sends a tunnel change as given, and a refusal is one of the model's", async () => {
    const change = {
      enabled: true,
      mode: "named" as const,
      hostname: "https://n.example",
    }
    const { gateway, sent } = over({
      "pairings.setTunnel": () => ({
        enabled: true,
        mode: "named",
        applies: "restarting",
      }),
    })
    expect(await gateway.setTunnel(change)).toEqual({
      ok: true,
      value: { enabled: true, mode: "named", applies: "restarting" },
    })
    expect(sent("pairings.setTunnel")).toEqual([change])
    const refused = over({ "pairings.setTunnel": refuses("pairing_tunnel_incomplete") })
    expect(await refused.gateway.setTunnel(change)).toEqual({
      ok: false,
      failure: { kind: "tunnelIncomplete" },
    })
  })

  it("L8: a failed cancel does not create", async () => {
    const { gateway, sent } = over({ "pairings.cancel": refuses("busy") })
    expect(await gateway.refresh(invitation)).toEqual({
      ok: false,
      failure: { kind: "busy" },
    })
    expect(sent("pairings.create")).toEqual([])
  })

  const ended = { ...status, phase: "terminal" as const }

  it("every code enrolls the owner's phone, on create and on refresh", async () => {
    const { gateway, sent } = over({
      "pairings.create": () => ({ code: "ABCD-2345", status }),
      "pairings.cancel": () => ended,
    })
    expect(await gateway.create()).toMatchObject({ ok: true })
    expect(await gateway.refresh(invitation)).toMatchObject({ ok: true })
    expect(sent("pairings.create")).toEqual([
      { enrollee: PairingEnrollee.OwnerPhone },
      { enrollee: PairingEnrollee.OwnerPhone },
    ])
    expect(sent("pairings.cancel")).toEqual([{ invitationId }])
  })

  it("a create that fails after cancel says the invitation was cancelled", async () => {
    const { gateway } = over({
      "pairings.cancel": () => ended,
      "pairings.create": refuses("unavailable"),
    })
    await expect(gateway.refresh(invitation)).resolves.toEqual({
      ok: false,
      failure: { kind: "unavailable" },
      cancelled: true,
    })
  })

  it("names the invitation and the key in each answer to a phone, and the credential in a removal", async () => {
    const { gateway, sent } = over({
      "pairings.approve": () => ({ status }),
      "pairings.deny": () => ended,
      "pairings.get": () => status,
      "pairings.setLinking": () => ({ enabled: true, applies: "unchanged" }),
      "credentials.revoke": ({ credentialId }) => ({ credentialId, revision: 2 }),
    })
    const key = deviceKey.map((byte) => byte.toString(16).padStart(2, "0")).join("")
    expect(await gateway.approve(invitation, key)).toMatchObject({ ok: true })
    expect(await gateway.deny(invitation)).toMatchObject({ ok: true })
    expect(await gateway.status(invitation)).toMatchObject({ ok: true })
    expect(await gateway.setLinking(true)).toMatchObject({ ok: true })
    expect(await gateway.revoke("device-1")).toEqual({
      ok: true,
      value: { credentialId: "device-1" },
    })
    expect(sent("pairings.approve")).toEqual([{ invitationId, deviceKey }])
    expect(sent("pairings.deny")).toEqual([{ invitationId }])
    expect(sent("pairings.get")).toEqual([{ invitationId }])
    expect(sent("pairings.setLinking")).toEqual([{ enabled: true }])
    expect(sent("credentials.revoke")).toMatchObject([{ credentialId: "device-1" }])
  })

  it("[NDEV-079|test|a-choice-carries-its-request-id] saving the choice names the request", async () => {
    const { gateway, sent } = over({
      "pairings.setAccountDevices": ({ allow }) => ({ allow }),
    })
    expect(await gateway.setAccountDevices("always")).toEqual({
      ok: true,
      value: "always",
    })
    expect(sent("pairings.setAccountDevices")).toEqual([
      { requestId: "attempt", allow: "always" },
    ])
  })
})

import { expect, it, vi } from "vitest"
import {
  credentialBounds,
  readPermissions,
  workPermissions,
} from "@nessa/client/internal"
import { outsideKeysGateway, type OutsideKeysClient } from "./outside-keys-gateway"

function client(answer: object) {
  const issue = vi.fn(async (_params: unknown) => answer)
  const fake = {
    auth: {
      session: vi.fn(async () => ({ organizationId: "org", gatewayId: "gw" })),
    },
    credentials: { issue, list: vi.fn(), revoke: vi.fn() },
  } as unknown as OutsideKeysClient
  return { fake, issue }
}

it("issues an integration key on this gateway with the scope's grants", async () => {
  const { fake, issue } = client({ credential: { id: "c1" }, secret: "s" })
  const made = await outsideKeysGateway(async () => fake).make("Board", "chats", "req")
  expect(made).toEqual({ credentialId: "c1", secret: "s" })
  expect(issue).toHaveBeenCalledWith({
    requestId: "req",
    principal: { id: "outside-app:req:Board", kind: "integration" },
    membership: {
      id: "outside-app:req:Board",
      principalId: "outside-app:req:Board",
      organizationId: "org",
      role: "member",
      state: "active",
    },
    expiresAt: null,
    grants: [
      ...[...readPermissions, ...workPermissions].map((action) => ({
        action,
        resource: { organizationId: "org", id: "gw" },
      })),
    ],
  })
})

it("says no secret when the gateway answered this request before", async () => {
  const { fake } = client({ credential: { id: "c1" }, secretUnavailable: true })
  expect(
    await outsideKeysGateway(async () => fake).make("Board", "health", "req"),
  ).toEqual({
    credentialId: "c1",
  })
})

it("sends the same issue for a retry of the same request", async () => {
  const { fake, issue } = client({ credential: { id: "c1" }, secret: "s" })
  const gateway = outsideKeysGateway(async () => fake)
  await gateway.make("Board", "chats", "req")
  await gateway.make("Board", "chats", "req")
  expect(issue.mock.calls[1]).toEqual(issue.mock.calls[0])
})

it("keeps a long many-byte name inside the gateway's identifier limit", async () => {
  const { fake, issue } = client({ credential: { id: "c1" }, secret: "s" })
  const requestId = "0b4c8a52-1d7e-4f8a-9c3b-5e6f7a8b9c0d"
  await outsideKeysGateway(async () => fake).make("🦊".repeat(60), "health", requestId)
  const sent = issue.mock.calls[0]![0] as { principal: { id: string } }
  expect(new TextEncoder().encode(sent.principal.id).length).toBeLessThanOrEqual(
    credentialBounds.principalIdBytes,
  )
  expect(sent.principal.id.startsWith(`outside-app:${requestId}:🦊`)).toBe(true)
})

it("lists a key the gateway names as one to make again", async () => {
  const { fake } = client({})
  const listed = {
    id: "c1",
    principalId: "outside-app:req:Board",
    grants: [{ action: "nobody.used" }],
    issuedAt: 1,
    revokedAt: null,
  }
  const list = vi.fn(async () => ({ credentials: [listed], outdated: new Set(["c1"]) }))
  const old = {
    ...fake,
    credentials: { ...fake.credentials, list },
  } as unknown as OutsideKeysClient
  expect(await outsideKeysGateway(async () => old).list()).toEqual([
    { credentialId: "c1", name: "Board", scope: "outdated", issuedAt: 1 },
  ])
})

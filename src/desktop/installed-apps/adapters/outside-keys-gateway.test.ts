import { expect, it, vi } from "vitest"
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
  const made = await outsideKeysGateway(
    async () => fake,
    () => "p1",
  ).make("Board", "chats", "req")
  expect(made).toEqual({ credentialId: "c1", secret: "s" })
  expect(issue).toHaveBeenCalledWith({
    requestId: "req",
    principal: { id: "outside-app:p1:Board", kind: "integration" },
    membership: {
      id: "outside-app:p1:Board",
      principalId: "outside-app:p1:Board",
      organizationId: "org",
      role: "member",
      state: "active",
    },
    expiresAt: null,
    grants: [
      { action: "server.read", resource: { organizationId: "org", id: "gw" } },
      { action: "conversation.read", resource: { organizationId: "org", id: "gw" } },
      { action: "conversation.write", resource: { organizationId: "org", id: "gw" } },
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

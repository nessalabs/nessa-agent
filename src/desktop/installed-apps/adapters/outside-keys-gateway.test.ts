import {
  credentialBounds,
  readPermissions,
  workPermissions,
} from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { expect, it } from "vitest"
import { outsideKeysGateway } from "./outside-keys-gateway"

const credential = {
  id: "c1",
  principalId: "outside-app:req:Board",
  organizationId: "org",
  audienceId: "gw",
  issuedAtSeconds: 1,
  expiresAtSeconds: null,
  revokedAtSeconds: null,
  grants: [],
}

function keys(answers: Answers) {
  const { calls, asked } = answeringClient({
    "connection.get": () => ({
      version: 1,
      gatewayId: "gw",
      buildVersion: "0.2.1",
      principalId: "person",
      organizationId: "org",
      membershipId: "membership",
      credentialId: "mine",
      audienceId: "gw",
      expiresAtSeconds: null,
      grants: [],
      complete: true,
      methods: [],
    }),
    ...answers,
  })
  return {
    gateway: outsideKeysGateway(async () => calls),
    issued: () =>
      asked
        .filter(({ method }) => method === "credentials.issue")
        .map((each) => each.params),
    asked,
  }
}

const issues = () => ({ credential, secret: "s" })

it("issues an integration key on this gateway with the scope's grants", async () => {
  const { gateway, issued } = keys({ "credentials.issue": issues })
  expect(await gateway.make("Board", "chats", "req")).toEqual({
    credentialId: "c1",
    secret: "s",
  })
  expect(issued()).toEqual([
    {
      requestId: "req",
      principal: { id: "outside-app:req:Board", kind: "integration" },
      membership: {
        id: "outside-app:req:Board",
        principalId: "outside-app:req:Board",
        organizationId: "org",
        role: "member",
        state: "active",
      },
      expiresAtSeconds: null,
      grants: [
        ...[...readPermissions, ...workPermissions].map((action) => ({
          action,
          resource: { organizationId: "org", id: "gw" },
        })),
      ],
    },
  ])
})

it("says no secret when the gateway answered this request before", async () => {
  const { gateway } = keys({
    "credentials.issue": () => ({ credential, secretUnavailable: true }),
  })
  expect(await gateway.make("Board", "health", "req")).toEqual({ credentialId: "c1" })
})

it("sends the same issue for a retry of the same request", async () => {
  const { gateway, issued } = keys({ "credentials.issue": issues })
  await gateway.make("Board", "chats", "req")
  await gateway.make("Board", "chats", "req")
  expect(issued()).toHaveLength(2)
  expect(issued()[1]).toEqual(issued()[0])
})

it("says plainly why a key was not made or revoked", async () => {
  const { gateway } = keys({
    "credentials.issue": () => {
      throw losing()
    },
    "credentials.revoke": () => {
      throw refusing("credential_not_found")
    },
  })
  await expect(gateway.make("Board", "health", "req")).rejects.toThrow(
    /^the gateway did not answer$/,
  )
  await expect(gateway.revoke("c1", "req")).rejects.toThrow(/^the gateway refused it$/)
  const away = keys({
    "connection.get": () => {
      throw losing()
    },
  })
  await expect(away.gateway.make("Board", "health", "req")).rejects.toThrow(
    /^the gateway did not answer$/,
  )
})

it("keeps a long many-byte name inside the gateway's identifier limit", async () => {
  const { gateway, issued } = keys({ "credentials.issue": issues })
  const requestId = "0b4c8a52-1d7e-4f8a-9c3b-5e6f7a8b9c0d"
  await gateway.make("🦊".repeat(60), "health", requestId)
  const sent = issued()[0] as { principal: { id: string } }
  expect(new TextEncoder().encode(sent.principal.id).length).toBeLessThanOrEqual(
    credentialBounds.principalIdBytes,
  )
  expect(sent.principal.id.startsWith(`outside-app:${requestId}:🦊`)).toBe(true)
})

it("lists every page of keys and revokes one under its request", async () => {
  const { gateway, asked } = keys({
    "credentials.list": ({ after }) =>
      after === undefined
        ? { items: [credential], next: "c1" }
        : {
            items: [{ ...credential, id: "c2", principalId: "outside-app:req2:Clock" }],
          },
    "credentials.revoke": () => ({ credentialId: "c2", revision: 2 }),
  })
  expect((await gateway.list()).map((key) => key.name)).toEqual(["Board", "Clock"])
  await gateway.revoke("c2", "again")
  expect(asked.at(-1)).toEqual({
    method: "credentials.revoke",
    params: { credentialId: "c2", requestId: "again" },
  })
})

it("lists a key the gateway names as one to make again", async () => {
  const { gateway } = keys({
    "credentials.list": () => ({
      items: [
        {
          ...credential,
          grants: [
            { action: "nobody.used", resource: { organizationId: "org", id: "gw" } },
          ],
        },
      ],
      outdated: ["c1"],
    }),
  })
  expect(await gateway.list()).toEqual([
    { credentialId: "c1", name: "Board", scope: "outdated", issuedAt: 1 },
  ])
})

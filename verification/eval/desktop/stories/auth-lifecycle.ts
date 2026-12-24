import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { ServerHealthResult } from "@nessa/client/internal"
import { gateway, mock, story } from "../../src/index.ts"
import { connectPerson } from "../../src/person.ts"
import { everyCredential } from "../../src/client-steps.ts"

export default story(
  {
    rule: "AUTHSMOKE-001",
    scenario: "gateway-auth-session-credential-lifecycle-and-browser-csrf",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const served = world.gateway
    assert.ok(served !== undefined, "local gateway must be running")

    await assert.rejects(
      () => connectPerson(served, "eval-bad", "not-a-valid-gateway-token"),
      "invalid credential must be rejected by gateway",
    )

    const client = await people.owner.client()
    const health =
      (await client.calls.connection.getGatewayHealth()) as ServerHealthResult
    assert.equal(health.ok, true)

    const session = await client.calls.connection.get()
    assert.ok(session.organizationId.length > 0)
    assert.ok(session.gatewayId.length > 0)

    const principalId = `eval-auth-${randomUUID().slice(0, 8)}`
    const issued = await client.calls.organization.issueCredential({
      principal: { id: principalId, kind: "integration" },
      membership: {
        id: `${principalId}-membership`,
        principalId,
        organizationId: session.organizationId,
        role: "member",
        state: "active",
      },
      expiresAt: null,
      grants: [
        {
          action: "sessions.history",
          resource: {
            organizationId: session.organizationId,
            id: session.gatewayId,
          },
        },
      ],
    })
    const listedBefore = await everyCredential(client)
    assert.ok(
      listedBefore.credentials.some((cred) => cred.id === issued.credential.id),
      "issued credential must appear in credential.list",
    )

    assert.ok(
      "secret" in issued && typeof issued.secret === "string",
      "issued credential must return a secret",
    )
    const issuedSecret = issued.secret
    const issuedClient = await connectPerson(served, principalId, issuedSecret)
    try {
      const issuedSession = await issuedClient.calls.connection.get()
      assert.equal(issuedSession.principalId, principalId)
    } finally {
      issuedClient.close()
    }

    await client.calls.organization.revokeCredential({
      credentialId: issued.credential.id,
    })
    const listedAfter = await everyCredential(client)
    const revoked = listedAfter.credentials.find(
      (cred) => cred.id === issued.credential.id,
    )
    assert.ok(
      revoked === undefined || revoked.revokedAt !== null,
      "revoked credential must be absent or marked revoked",
    )

    await assert.rejects(
      () => connectPerson(served, principalId, issuedSecret),
      "revoked credential must be rejected on reconnect",
    )

    const crossOrigin = await fetch(`${served.url}/browser/login`, {
      method: "POST",
      headers: {
        Origin: "https://untrusted.example",
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ token: "fixture-token" }),
    })
    assert.equal(
      crossOrigin.status,
      403,
      `cross-origin browser login without CSRF header must return 403, got ${crossOrigin.status}`,
    )

    await world.server.restart()
    const afterRestart = await people.owner.client()
    const restartedList = await everyCredential(afterRestart)
    const stillRevoked = restartedList.credentials.find(
      (cred) => cred.id === issued.credential.id,
    )
    assert.ok(
      stillRevoked === undefined || stillRevoked.revokedAt !== null,
      "revoked credential state must persist across gateway restart",
    )
  },
)

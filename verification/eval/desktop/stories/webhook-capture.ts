import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

function refusedWith(code: string): (error: unknown) => boolean {
  return (error) =>
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    (error as { code?: unknown }).code === code
}

export default story(
  {
    rule: "WEBHOOK-001",
    scenario: "webhook-credential-secret-once-and-unpaired-share-refused",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, agents, abort }) => {
    const owner = await people.owner.client()
    const client = await people.owner.app()
    const chatId = randomUUID()

    const { organizationId, gatewayId } = await owner.auth.session()
    const principalId = `eval-webhook-${randomUUID().slice(0, 8)}`
    const request = {
      principal: { id: principalId, kind: "integration" as const },
      membership: {
        id: `${principalId}-membership`,
        principalId,
        organizationId,
        role: "member" as const,
        state: "active" as const,
      },
      expiresAt: null,
      grants: [
        { action: "conversation.read", resource: { organizationId, id: gatewayId } },
      ],
    }
    const issued = await owner.credentials.issue(request)
    assert.ok(
      "secret" in issued && typeof issued.secret === "string" && issued.secret.length > 0,
      "a new integration credential answers its secret once",
    )
    const credentialId = issued.credential.id
    const again = await owner.credentials.issue({
      ...request,
      requestId: issued.requestId,
    })
    assert.equal(
      "secretUnavailable" in again && again.secretUnavailable === true,
      true,
      "a retried issue withholds the secret it already answered",
    )
    assert.equal(again.credential.id, credentialId)

    await client.conversation.create({ conversationId: chatId, agent: "codex" })
    await agents.codex.queueTurn({
      steps: [{ do: "text", chunks: ["webhook setup reply"] }, { do: "end" }],
    })
    await client.conversation.submit(
      client.conversation.prepare(chatId, "webhook setup turn"),
    )
    await waitFor(
      async () => {
        const view = await client.conversation.read(chatId)
        return view.messages.some(
          (msg) => msg.userText === "webhook setup turn" && msg.status === "completed",
        )
      },
      (done) => done,
      abort,
      "webhook setup turn to complete",
    )

    await assert.rejects(
      () => client.conversation.share(chatId, credentialId, ["read"]),
      refusedWith("share_target_not_paired"),
      "a credential with no webhook receiver is not a share target",
    )
    await assert.rejects(
      () => client.conversation.webhookCursor(chatId, credentialId),
      refusedWith("conversations_not_configured"),
      "a gateway with no webhook receiver refuses webhookCursor",
    )
  },
)

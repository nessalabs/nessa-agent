import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { sendAndExpectReply } from "../pages/workspace.ts"

export default story(
  {
    rule: "WEBHOOK-001",
    scenario: "webhook-synthetic-credential-withholds-secret-and-shares-conversation",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, agents, abort }) => {
    const window = await people.owner.window("chromium", { host: "desktop" })
    const owner = await people.owner.client()
    const client = await people.owner.app()
    const chatId = randomUUID()
    let credentialId: string | null = null
    let shared = false

    try {
      const { organizationId, gatewayId } = await owner.auth.session()
      const principalId = `eval-webhook-${randomUUID().slice(0, 8)}`
      const issued = await owner.credentials.issue({
        principal: { id: principalId, kind: "integration" },
        membership: {
          id: `${principalId}-membership`,
          principalId,
          organizationId,
          role: "member",
          state: "active",
        },
        expiresAt: null,
        grants: [
          { action: "conversation.read", resource: { organizationId, id: gatewayId } },
        ],
      })
      assert.equal(
        "secretUnavailable" in issued && issued.secretUnavailable === true,
        true,
        "synthetic webhook credential must withhold its secret",
      )
      credentialId = issued.credential.id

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

      await client.conversation.share(chatId, credentialId, ["read"])
      shared = true

      await waitFor(
        () => window.page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before opening shared webhook conversation",
      )
      const row = chatRow(window.page, chatId).first()
      await waitFor(
        () => row.count(),
        (count) => count === 1,
        abort,
        "shared webhook conversation to appear in sidebar",
      )
      await row.click()

      await sendAndExpectReply(
        window.page,
        agents.codex,
        "webhook witness turn",
        "webhook witness reply",
        abort,
      )

      await waitFor(
        async () => {
          const view = await client.conversation.read(chatId)
          return view.messages.some(
            (msg) =>
              msg.userText === "webhook witness turn" && msg.status === "completed",
          )
        },
        (done) => done,
        abort,
        "webhook witness turn to commit on gateway",
      )

      await assert.rejects(
        () => client.conversation.webhookCursor(chatId, credentialId!),
        (error: unknown) =>
          typeof error === "object" &&
          error !== null &&
          "code" in error &&
          (error as { code?: unknown }).code === "invalid_request",
        "unconfigured webhook receiver must refuse webhookCursor with invalid_request",
      )
    } finally {
      if (shared && credentialId) {
        await client.conversation.unshare(chatId, credentialId).catch(() => {})
      }
    }

    assert.deepEqual(window.errors(), [])
  },
)

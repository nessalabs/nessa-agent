import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"
import { issueCredential } from "../../src/person.ts"
import { isEnded, replyText } from "../turns.ts"

const SAID = "Count the open tasks."
const REPLY = "There are three."

export default story(
  {
    rule: "GROUPS-005",
    scenario: "a-program-runs-a-chat",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, agents, abort }) => {
    const { connect, isRefusal } = await nessaClient()
    assert.ok(world.gateway, "the world runs a gateway")
    const owner = await people.owner.app()
    const { secret } = await issueCredential(
      owner,
      await owner.connection.get(),
      "program",
      "member",
    )
    const client = await connect({
      stage: "ci",
      url: world.gateway.url.replace(/^http/, "ws"),
      role: "surface",
      surface: { kind: "cli", instance: "program" },
      client: { id: "program", version: "1.0.0", platform: "node" },
      auth: { credential: secret },
    })
    const conversationId = randomUUID()

    await client.sessions.create({ sessionId: conversationId, agent: "codex" })
    await agents.codex.queueTurn({
      steps: [{ do: "text", chunks: [REPLY] }, { do: "end" }],
    })
    const message = {
      sessionId: conversationId,
      turnId: randomUUID(),
      text: SAID,
      attachments: [],
      files: [],
    }
    const requestId = randomUUID()
    const first = await client.sessions.send(message, { requestId })
    const again = await client.sessions.send(message, { requestId })
    assert.equal(first.turnId, message.turnId)
    assert.equal(again.turnId, message.turnId)

    const view = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      ({ messages }) => messages.some(({ status }) => isEnded(status)),
      abort,
      "the turn to end",
    )
    assert.equal(view.messages.length, 1, "one request ID sent twice is one message")
    assert.equal(view.messages[0].status, "completed")
    assert.equal(view.messages[0].userText, SAID)
    assert.equal(replyText(view.messages[0]), REPLY)

    await client.sessions.rename({ sessionId: conversationId, title: "Open tasks" })
    const { items: conversations } = await client.sessions.list({})
    const row = conversations.find((each) => each.sessionId === conversationId)
    assert.equal(row?.title, "Open tasks")

    const missing = await client.sessions.get({ sessionId: randomUUID() }).then(
      () => undefined,
      (error: unknown) => error,
    )
    assert.ok(isRefusal(missing, "sessions.get"), `refused, not ${String(missing)}`)
    assert.equal(missing.applied, "no")
    client.close()
    assert.equal(client.connectionState.status, "closed")
  },
)

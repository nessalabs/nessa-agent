import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const ACCESS_PREFIX = "Access: "

export default story(
  {
    rule: "ACCESS-005",
    scenario: "thread-starts-at-or-below-its-parent",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId: parentId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed an Auto chat before it starts threads",
      abort,
      "auto",
    )
    const before = new Set(
      (await client.calls.sessions.list()).conversations.map(
        (each) => each.conversationId,
      ),
    )

    const create = (save: string, requestId: string, access?: string) => ({
      do: "tool",
      title: "create_thread",
      call: {
        server: "nessa-agents",
        tool: "create_thread",
        arguments: {
          requestId,
          message: `work asked at ${access ?? "no access"}`,
          ...(access === undefined ? {} : { access }),
        },
      },
      save,
      keepErrors: true,
    })
    await codex.queueTurn({
      steps: [
        create("above", "above", "full"),
        create("kept", "kept", "auto"),
        create("plain", "plain"),
        {
          do: "text",
          chunks: [
            ACCESS_PREFIX,
            "${above.error} | ${kept.threadId} | ${plain.threadId}",
          ],
        },
        { do: "end" },
      ],
    })

    const prompt = "start threads at asked access levels"
    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, parentId)
    const seen = await sendFromDock(client, parentId, dock, prompt)
    const { turn } = await waitForTurn(
      client,
      parentId,
      seen,
      prompt,
      abort,
      "the turn that starts threads to complete",
    )
    assert.equal(turn.status, "completed")
    const said = replyText(turn)
    const match = new RegExp(
      `${ACCESS_PREFIX}(.*?) \\| ([0-9a-f-]{36}) \\| ([0-9a-f-]{36})`,
      "s",
    ).exec(said)
    assert.ok(match !== null, `unexpected reply: ${said}`)
    const [, above, keptId, plainId] = match
    assert.ok(
      above.startsWith("access_above_caller"),
      `a thread asked above its Auto parent was not refused: ${above}`,
    )
    const made = (await client.calls.sessions.list()).conversations
      .map((each) => each.conversationId)
      .filter((id) => !before.has(id))
    assert.deepEqual(
      new Set(made),
      new Set([keptId, plainId]),
      "the refused call made a thread",
    )
    assert.equal(
      (await client.calls.sessions.get({ conversationId: keptId })).approvalMode,
      "auto",
    )
    assert.equal(
      (await client.calls.sessions.get({ conversationId: plainId })).approvalMode,
      "ask",
    )
    assert.equal(
      (await client.calls.sessions.get({ conversationId: parentId })).approvalMode,
      "auto",
    )
    assert.deepEqual(window.errors(), [])
  },
)

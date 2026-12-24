import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const FIRST_PREFIX = "First: "

export default story(
  {
    rule: "THREAD-014",
    scenario: "create-sends-first-message",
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
      "seed before create with a first message",
      abort,
    )

    const create = (save: string, message: string) => ({
      do: "tool",
      title: "create_thread",
      call: {
        server: "nessa-agents",
        tool: "create_thread",
        arguments: { requestId: "first-work", message },
      },
      save,
      keepErrors: true,
    })
    await codex.queueTurn({
      steps: [
        create("thread", "first work for the child"),
        create("again", "first work for the child"),
        create("changed", "other work for the child"),
        {
          do: "tool",
          title: "subscribe",
          call: {
            server: "nessa-agents",
            tool: "subscribe",
            arguments: {
              threadId: "${thread.threadId}",
              executionId: "${thread.executionId}",
            },
          },
          save: "waited",
        },
        {
          do: "text",
          chunks: [
            FIRST_PREFIX,
            "${thread.threadId} ${thread.executionId} ",
            "${again.threadId} ${again.executionId}",
            " | ${changed.error} | ",
            "${waited.turn.reply}",
          ],
        },
        { do: "end" },
      ],
    })

    const prompt = "make a thread and give it work in one call"
    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, parentId)
    const seen = await sendFromDock(client, parentId, dock, prompt)
    const { turn } = await waitForTurn(
      client,
      parentId,
      seen,
      prompt,
      abort,
      "the creating turn to complete",
    )
    assert.equal(turn.status, "completed")
    const said = replyText(turn)
    const match = new RegExp(
      `${FIRST_PREFIX}([0-9a-f-]{36}) ([0-9a-f-]{36}) ([0-9a-f-]{36}) ([0-9a-f-]{36}) \\| (.*?) \\| (.*)`,
      "s",
    ).exec(said)
    assert.ok(match !== null, `unexpected reply: ${said}`)
    const [, childId, executionId, againId, againExecution, changed, reply] = match
    assert.equal(
      againId,
      childId,
      "a retry under the same requestId made a second thread",
    )
    assert.equal(againExecution, executionId, "a retry sent the first message again")
    assert.ok(
      changed.startsWith("request_conflict"),
      `another text under the same requestId was not refused: ${changed}`,
    )
    assert.ok(reply.includes("Mock reply."), `subscribe did not take the reply: ${reply}`)

    const child = await client.calls.sessions.get({ conversationId: childId })
    const firsts = child.messages.filter(
      (each) => each.userText === "first work for the child",
    )
    assert.equal(firsts.length, 1, "the first message is the child's one turn")
    assert.equal(child.messages.length, 1, "nothing else was sent to the child")
    assert.equal(firsts[0].executionId, executionId)
    assert.equal(firsts[0].agent?.conversationId, parentId)
    assert.equal(firsts[0].agent?.executionId, turn.executionId)
    assert.deepEqual(window.errors(), [])
  },
)

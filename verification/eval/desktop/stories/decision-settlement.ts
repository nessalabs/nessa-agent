import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation, waitForTurn } from "../../turns/turns.ts"

const choice = (label: string) => ({
  label,
  consequence: `${label}, then carry on.`,
  undo: "easy" as const,
})

const ask = (question: string) => ({
  question,
  choices: [choice("Add a retry queue"), choice("Retry in place")],
  recommended: 0,
  reason: "Nothing is lost when the handler is down for longer than a retry.",
})

export default story(
  {
    rule: "DSET-004",
    scenario: "by-recorded-for-each-writer",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "chat that asks twice how to retry webhooks",
      abort,
    )
    const seen = async () =>
      new Set(
        (await client.conversation.read(conversationId)).messages.map(
          (each) => each.executionId,
        ),
      )
    const asks = async (question: string) => {
      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask owner for a decision",
            call: { server: "nessa-agents", tool: "ask_owner", arguments: ask(question) },
            save: "asked",
          },
          { do: "text", chunks: ["Waiting on your decision."] },
          { do: "end" },
        ],
      })
      const before = await seen()
      const prompt = `ask: ${question}`
      await client.conversation.submit(
        client.conversation.prepare(conversationId, prompt),
      )
      await waitForTurn(client, conversationId, before, prompt, abort, "the ask turn")
      const found = await waitFor(
        async () =>
          (await client.conversation.list({})).conversations.find(
            (each) => each.conversationId === conversationId,
          )?.ask,
        (current) => current?.question === question,
        abort,
        "the row to carry the ask",
      )
      assert.ok(found)
      return found.askId
    }
    const answers = async (text: string, expectedAskId?: string) => {
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["On it."] }, { do: "end" }],
      })
      const before = await seen()
      await client.conversation.submit(
        client.conversation.prepare(
          conversationId,
          text,
          undefined,
          undefined,
          expectedAskId === undefined ? {} : { expectedAskId },
        ),
      )
      await waitForTurn(client, conversationId, before, text, abort, "the answer turn")
    }
    const outcome = async (askId: string) =>
      waitFor(
        async () =>
          (await client.conversation.decisions(conversationId)).decisions.find(
            (each) => each.ask.askId === askId,
          )?.outcome,
        (found) => found?.state === "decided",
        abort,
        "the ask to be settled",
      )

    const first = await asks("Retry failed webhooks in place, or through a queue?")
    await answers("Retry in place", first)
    const byPill = await outcome(first)
    assert.equal(byPill?.settledBy, "pill")
    assert.equal(byPill?.choice, 1)

    const second = await asks("And for failed emails?")
    await answers("Add a retry queue")
    const byChat = await outcome(second)
    assert.equal(byChat?.settledBy, "chat")
    assert.equal(byChat?.choice, 0)

    await assert.rejects(
      client.conversation.submit(
        client.conversation.prepare(
          conversationId,
          "Add a retry queue",
          undefined,
          undefined,
          {
            expectedAskId: first,
          },
        ),
      ),
    )
    assert.equal((await outcome(first))?.settledBy, "pill")
  },
)

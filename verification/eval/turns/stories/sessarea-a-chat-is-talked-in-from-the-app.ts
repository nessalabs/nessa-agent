import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { replyText, seedConversation, waitForTurn } from "../turns.ts"

const NOBODYS_CHAT = "00000000-0000-4000-8000-000000000000"

const code = (error: unknown) => (error as { readonly code?: unknown }).code

export default story(
  {
    rule: "SESSAREA-096",
    scenario: "a-chat-is-talked-in-from-the-app",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { permissionTargets } = await import("@nessa/client/internal")
    const chats = client.conversation
    const claude = world.agent("claude")
    const { conversationId, firstTurn } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "plan the garden",
      abort,
      "ask",
    )

    const asks = {
      do: "permission",
      title: "Edit the plan",
      kind: "edit",
      rawInput: { file_path: "plan.txt", old_string: "draft", new_string: "final" },
      allow: [{ do: "text", chunks: ["Planted."] }],
      deny: [{ do: "text", chunks: ["Left alone."] }],
    }
    await claude.queueTurn({ steps: [asks, { do: "end" }] })
    const message = chats.prepare(conversationId, "plant the beans")
    const sent = await chats.submit(message)
    assert.equal(sent.executionId, message.target.executionId)
    const { executionId } = message.target
    const asked = await waitFor(
      async () => (await chats.read(conversationId)).permissions[0],
      (found) => found !== undefined,
      abort,
      "the agent to ask",
    )
    assert.ok(asked)
    assert.equal(
      (await client.calls.sessions.getActiveTurn({ conversationId })).executionId,
      executionId,
    )
    const review = await chats.permissionReview(conversationId, asked.review)
    const [target] = permissionTargets({ conversationId, permissions: [review] })
    const allow = review.options.find((option) => option.id.includes("allow"))
    assert.ok(target && allow)
    assert.equal((await chats.answer(target, allow.id)).applied, true)
    await assert.rejects(chats.answer(target, allow.id), (error) => {
      assert.equal(code(error), "stale_permission")
      return true
    })
    const seen = new Set([firstTurn.executionId])
    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      "plant the beans",
      abort,
      "the turn that asked",
    )
    assert.equal(replyText(turn), "Planted.")
    const stopped = await chats.stop(message.target)
    assert.equal(stopped.outcome, "already_final")

    const earlier = await chats.readEarlier(conversationId, 1)
    assert.deepEqual(
      earlier.messages.map((each) => each.userText),
      ["plan the garden"],
    )
    const transcript = await chats.readTranscript(conversationId)
    assert.equal(transcript.turns.length, 2)
    const found = await chats.searchTranscript(conversationId, { query: "beans" })
    assert.equal(found.turns.length, 1)
    const who = await chats.whoami(conversationId)
    assert.equal(who.conversationId, conversationId)
    const listed = (await chats.list()).conversations.map((each) => each.conversationId)
    assert.ok(listed.includes(conversationId))
    const page = (await chats.observe()).conversations.map((each) => each.conversationId)
    assert.ok(page.includes(conversationId))

    const note = await chats.message(conversationId, "it rained", "record_only")
    assert.equal(note.deliveryState, "recorded")
    const kept = await chats.messageStatus(conversationId, note.requestId)
    assert.equal(kept.found, true)

    const copy = await chats.fork(conversationId, { title: "Another garden" })
    assert.notEqual(copy.conversationId, conversationId)
    const copied = await chats.read(copy.conversationId)
    assert.equal(copied.title, "Another garden")
    for (const ask of [
      () => chats.read(NOBODYS_CHAT),
      () => chats.whoami(NOBODYS_CHAT),
      () => chats.fork(NOBODYS_CHAT),
      () => chats.submit(chats.prepare(NOBODYS_CHAT, "hello")),
    ]) {
      await assert.rejects(ask, (error) => {
        assert.equal(code(error), "conversation_not_found")
        return true
      })
    }
  },
)

import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  forkChat,
  preparedMessage,
  sendText,
  stopTurnOf,
} from "../../src/client-steps.ts"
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
    const { chat, sessions } = client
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
    const message = await preparedMessage(conversationId, "plant the beans")
    const sent = await chat.send(message)
    assert.equal(sent.turnId, message.target.turnId)
    const { turnId: executionId } = message.target
    const asked = await waitFor(
      async () => (await sessions.get({ sessionId: conversationId })).permissions?.[0],
      (found) => found !== undefined,
      abort,
      "the agent to ask",
    )
    assert.ok(asked)
    assert.equal(
      (await sessions.getActiveTurn({ sessionId: conversationId })).turnId,
      executionId,
    )
    const review = await chat.readReview({
      sessionId: conversationId,
      reviewId: asked.reviewId,
    })
    const [target] = permissionTargets({
      sessionId: conversationId,
      permissions: [review],
    })
    const allow = review.options.find((option) => option.id.includes("allow"))
    assert.ok(target && allow)
    assert.equal((await chat.answerReview(target, allow.id)).applied, true)
    await assert.rejects(chat.answerReview(target, allow.id), (error) => {
      assert.equal(code(error), "stale_permission")
      return true
    })
    const seen = new Set([firstTurn.turnId])
    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      "plant the beans",
      abort,
      "the turn that asked",
    )
    assert.equal(replyText(turn), "Planted.")
    const stopped = await stopTurnOf(client, message.target)
    assert.equal(stopped.outcome, "already_final")

    const earlier = await sessions.getEarlier({
      sessionId: conversationId,
      beforeTurn: 1,
    })
    assert.deepEqual(
      earlier.messages.map((each) => each.userText),
      ["plan the garden"],
    )
    const transcript = await sessions.getTranscript({ sessionId: conversationId })
    assert.equal(transcript.items.length, 2)
    const found = await sessions.searchTranscript({
      sessionId: conversationId,
      query: "beans",
    })
    assert.equal(found.items.length, 1)
    const who = await sessions.getIdentity({ sessionId: conversationId })
    assert.equal(who.sessionId, conversationId)
    const listed = (await sessions.list({})).items.map((each) => each.sessionId)
    assert.ok(listed.includes(conversationId))
    const all: string[] = []
    let read = await sessions.listAll({})
    all.push(...read.items.map((each) => each.sessionId))
    while (read.next !== undefined) {
      read = await sessions.listAll({ after: read.next })
      all.push(...read.items.map((each) => each.sessionId))
    }
    assert.equal(read.complete, true, "the last page says that nothing is left")
    assert.ok(all.includes(conversationId))

    const noted = {
      sessionId: conversationId,
      text: "it rained",
      delivery: "record_only",
    } as const
    const requestId = crypto.randomUUID()
    const note = await chat.addNote(noted, { requestId })
    assert.equal(note.deliveryState, "recorded")
    const kept = await sessions.getNote({
      sessionId: conversationId,
      ofRequestId: requestId,
    })
    assert.equal(kept.found, true)

    const copy = await forkChat(client, conversationId, { title: "Another garden" })
    assert.notEqual(copy.sessionId, conversationId)
    const copied = await sessions.get({ sessionId: copy.sessionId })
    assert.equal(copied.title, "Another garden")
    for (const ask of [
      () => sessions.get({ sessionId: NOBODYS_CHAT }),
      () => sessions.getIdentity({ sessionId: NOBODYS_CHAT }),
      () => forkChat(client, NOBODYS_CHAT),
      () => sendText(client, NOBODYS_CHAT, "hello"),
    ]) {
      await assert.rejects(ask, (error) => {
        assert.equal(code(error), "session_not_found")
        return true
      })
    }
  },
)

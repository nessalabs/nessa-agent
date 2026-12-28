import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation, waitForTurn } from "../turns.ts"
import { sendText } from "../../src/client-steps.ts"

const REMEMBER_ALLOW = "nessa.remember.allow"

function refusedAs(code: string) {
  return (error: unknown) =>
    typeof error === "object" &&
    error !== null &&
    Object.hasOwn(error, "code") &&
    (error as { readonly code: unknown }).code === code
}

export default story(
  {
    rule: "SESSAREA-014",
    scenario: "a-chat-from-name-to-deletion",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { permissionTargets } = await import("@nessa/client/internal")
    const chats = client.sessions
    const { conversationId } = await seedConversation(
      client,
      (turn) => world.agent("claude").queueTurn(turn),
      "claude",
      "a chat that is named, put away and deleted",
      abort,
      "ask",
    )
    const listed = async (archived: boolean) =>
      (await chats.list({ archived })).items.find(
        (each) => each.sessionId === conversationId,
      )

    for (const [title, applied] of [
      ["Lisbon", true],
      ["Lisbon", false],
      ["Lisbon in May", true],
    ] as const) {
      assert.equal(
        (await chats.rename({ sessionId: conversationId, title })).applied,
        applied,
        title,
      )
      assert.equal((await listed(false))?.title, title)
    }

    assert.equal((await chats.archive({ sessionId: conversationId })).applied, true)
    assert.equal((await chats.archive({ sessionId: conversationId })).applied, false)
    assert.equal(await listed(false), undefined)
    assert.equal((await listed(true))?.title, "Lisbon in May")
    assert.equal((await chats.unarchive({ sessionId: conversationId })).applied, true)
    assert.equal(await listed(true), undefined)

    assert.deepEqual(
      (await chats.listPermissionRules({ requestId: randomUUID() })).items,
      [],
    )
    const seen = new Set(
      (await chats.get({ sessionId: conversationId })).messages.map(
        (each) => each.turnId,
      ),
    )
    await world.agent("claude").queueTurn({
      steps: [
        {
          do: "permission",
          title: "Edit the notes",
          kind: "edit",
          rawInput: { file_path: "notes.txt", old_string: "draft", new_string: "final" },
          allow: [{ do: "text", chunks: ["Done."] }],
          deny: [{ do: "text", chunks: ["Not done."] }],
        },
        { do: "end" },
      ],
    })
    await sendText(client, conversationId, "finish the notes")
    const asked = await waitFor(
      async () => (await chats.get({ sessionId: conversationId })).permissions?.[0],
      (found) => found !== undefined,
      abort,
      "the agent to ask",
    )
    assert.ok(asked)
    const review = await client.chat.readReview({
      sessionId: conversationId,
      reviewId: asked.reviewId,
    })
    assert.ok(review.options.some((option) => option.id === REMEMBER_ALLOW))
    const [target] = permissionTargets({
      sessionId: conversationId,
      permissions: [review],
    })
    assert.ok(target)
    await client.chat.answerReview(target, REMEMBER_ALLOW)
    await waitForTurn(client, conversationId, seen, "finish the notes", abort, "the turn")

    const [remembered, ...others] = (
      await chats.listPermissionRules({ requestId: randomUUID() })
    ).items
    assert.ok(remembered)
    assert.deepEqual(others, [])
    assert.equal(remembered.effect, "allow")
    assert.equal(
      (await chats.revokePermissionRule({ ruleId: "no-such-rule" })).applied,
      false,
    )
    assert.equal(
      (await chats.revokePermissionRule({ ruleId: remembered.ruleId })).applied,
      true,
    )
    assert.equal(
      (await chats.revokePermissionRule({ ruleId: remembered.ruleId })).applied,
      false,
    )
    assert.deepEqual(
      (await chats.listPermissionRules({ requestId: randomUUID() })).items,
      [],
    )

    const chosen = await client.projects.setReplyStyle({
      role: "session",
      mode: "off",
    })
    assert.equal(chosen.nessa.session?.mode, "off")
    assert.equal((await client.projects.getReplyStyle()).effective.session.mode, "off")
    const cleared = await client.projects.setReplyStyle({
      role: "session",
      mode: "default",
    })
    assert.equal(cleared.nessa.session, undefined)

    await chats.delete({ sessionId: conversationId })
    assert.equal(await listed(false), undefined)
    await assert.rejects(
      chats.rename({ sessionId: conversationId, title: "After the end" }),
      refusedAs("session_deleted"),
    )
  },
)

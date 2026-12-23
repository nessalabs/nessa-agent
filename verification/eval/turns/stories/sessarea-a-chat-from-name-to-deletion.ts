import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation, waitForTurn } from "../turns.ts"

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
    const chats = client.conversation
    const { conversationId } = await seedConversation(
      client,
      (turn) => world.agent("claude").queueTurn(turn),
      "claude",
      "a chat that is named, put away and deleted",
      abort,
      "ask",
    )
    const listed = async (archived: boolean) =>
      (await chats.list({ archived })).conversations.find(
        (each) => each.conversationId === conversationId,
      )

    for (const [title, applied] of [
      ["Lisbon", true],
      ["Lisbon", false],
      ["Lisbon in May", true],
    ] as const) {
      assert.equal((await chats.rename(conversationId, title)).applied, applied, title)
      assert.equal((await listed(false))?.title, title)
    }

    assert.equal((await chats.archive(conversationId)).applied, true)
    assert.equal((await chats.archive(conversationId)).applied, false)
    assert.equal(await listed(false), undefined)
    assert.equal((await listed(true))?.title, "Lisbon in May")
    assert.equal((await chats.unarchive(conversationId)).applied, true)
    assert.equal(await listed(true), undefined)

    assert.deepEqual((await chats.permissionRules()).rules, [])
    const seen = new Set(
      (await chats.read(conversationId)).messages.map((each) => each.executionId),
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
    await chats.submit(chats.prepare(conversationId, "finish the notes"))
    const asked = await waitFor(
      async () => (await chats.read(conversationId)).permissions?.[0],
      (found) => found !== undefined,
      abort,
      "the agent to ask",
    )
    assert.ok(asked)
    const review = await chats.permissionReview(conversationId, asked.review)
    assert.ok(review.options.some((option) => option.id === REMEMBER_ALLOW))
    const [target] = permissionTargets({ conversationId, permissions: [review] })
    assert.ok(target)
    await chats.answer(target, REMEMBER_ALLOW)
    await waitForTurn(client, conversationId, seen, "finish the notes", abort, "the turn")

    const [remembered, ...others] = (await chats.permissionRules()).rules
    assert.ok(remembered)
    assert.deepEqual(others, [])
    assert.equal(remembered.effect, "allow")
    assert.equal((await chats.revokePermissionRule("no-such-rule")).applied, false)
    assert.equal((await chats.revokePermissionRule(remembered.id)).applied, true)
    assert.equal((await chats.revokePermissionRule(remembered.id)).applied, false)
    assert.deepEqual((await chats.permissionRules()).rules, [])

    const chosen = await client.replyStyle.set("thread", { mode: "off" })
    assert.equal(chosen.nessa.thread?.mode, "off")
    assert.equal((await client.replyStyle.read()).effective.thread.mode, "off")
    const cleared = await client.replyStyle.set("thread", undefined)
    assert.equal(cleared.nessa.thread, undefined)

    await chats.delete(conversationId)
    assert.equal(await listed(false), undefined)
    await assert.rejects(
      chats.rename(conversationId, "After the end"),
      refusedAs("conversation_deleted"),
    )
  },
)

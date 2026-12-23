import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../../desktop/artifacts.ts"
import { publish, writeFile } from "../../desktop/steps/artifacts.ts"
import { refusalCode } from "../group-turns.ts"

export default story(
  {
    rule: "ARTIFACT-009",
    scenario: "comment-share-holder-comments",
    needs: ["world.local", "people.many", "agent.mock", "artifact.comments"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }), commenter: person(), reader: person() },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const commenter = await people.commenter.client()
    const reader = await people.reader.client()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\\n\\nOne.\\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const resource = { kind: "conversation" as const, id: chat }
    for (const [who, access] of [
      [people.commenter, "comment"],
      [people.reader, "read"],
    ] as const) {
      await owner.calls.sharing.setShare(
        { resource, subject: { kind: "person", id: who.principalId }, access },
        { requestId: randomUUID() },
      )
    }
    const ask = {
      conversationId: chat,
      artifactId: plan.artifactId,
      version: 1,
      text: "From a comment share.",
    }
    const written = await commenter.calls.artifacts.addComment(
      { ...ask },
      { requestId: "same" },
    )
    assert.equal(
      written.comment.author.person,
      people.commenter.principalId,
      "the comment is the share holder's",
    )
    const theirs = await owner.calls.artifacts.addComment(
      { ...ask },
      { requestId: "same" },
    )
    assert.notEqual(
      theirs.comment.commentId,
      written.comment.commentId,
      "one request id from two people makes two threads",
    )
    assert.equal(
      await refusalCode(
        reader.calls.artifacts.addComment({ ...ask }, { requestId: randomUUID() }),
      ),
      "forbidden",
      "a read share does not comment",
    )
    const { comments } = await reader.calls.artifacts.listComments({
      conversationId: chat,
      artifactId: plan.artifactId,
    })
    assert.equal(comments.length, 2, "a read share reads the comments")
  },
)

import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { sameAsk } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ARTIFACT-009",
    scenario: "comment-thread-retry-makes-one",
    needs: ["world.local", "agent.mock", "artifact.comments"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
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
    const asked = {
      conversationId: chat,
      requestId: randomUUID(),
      artifactId: plan.artifactId,
      version: 1,
      anchor: { quote: "One.", prefix: "", suffix: "" },
      text: "Why one?",
    }
    const first = await owner.calls.artifacts.addComment(...sameAsk(asked))
    assert.deepEqual(
      await owner.calls.artifacts.addComment(...sameAsk(asked)),
      first,
      "a retry writes nothing",
    )
    const replyId = randomUUID()
    const reply = {
      conversationId: chat,
      requestId: replyId,
      artifactId: plan.artifactId,
      commentId: first.comment.commentId,
      text: "Because.",
    }
    await owner.calls.artifacts.addReply(...sameAsk(reply))
    await owner.calls.artifacts.addReply(...sameAsk(reply))
    assert.equal(
      await refusal(
        owner.calls.artifacts.addReply(
          { ...reply, commentId: "c".repeat(32) },
          { requestId: randomUUID() },
        ),
      ),
      "comment_target_gone",
      "a reply names an existing thread",
    )
    const { comments } = await owner.calls.artifacts.listComments({
      conversationId: chat,
      artifactId: plan.artifactId,
    })
    assert.equal(comments.length, 1, "one thread")
    assert.equal(comments[0]?.replies.length, 1, "one reply")
    assert.equal(
      await refusal(
        owner.calls.artifacts.addComment(
          { ...asked, artifactId: "d".repeat(32) },
          { requestId: randomUUID() },
        ),
      ),
      "artifact_not_found",
      "a comment names a listed artifact",
    )
  },
)

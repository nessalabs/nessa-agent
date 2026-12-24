import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { editArtifact, publish, replyToComment, writeFile } from "../steps/artifacts.ts"
import { everyVersion } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ARTIFACT-018",
    scenario: "edit-for-thread-records-cause",
    needs: [
      "world.local",
      "agent.mock",
      "artifact.versions",
      "artifact.comments",
      "artifact.agent",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    await runTurn(
      owner,
      agent,
      chat,
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\n\nOne.\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const written = await owner.calls.artifacts.addComment(
      {
        conversationId: chat,
        artifactId: plan.artifactId,
        version: 1,
        text: "Say more.",
      },
      { requestId: randomUUID() },
    )
    const thread = written.comment.commentId
    const said = await runTurn(
      owner,
      agent,
      chat,
      "answer the comment",
      [
        editArtifact(
          plan.artifactId,
          [{ old: "One.", new: "One, and more." }],
          { save: "edit" },
          thread,
        ),
        editArtifact(
          plan.artifactId,
          [{ old: "more", new: "less" }],
          { save: "gone", keepErrors: true },
          "0".repeat(32),
        ),
        replyToComment(plan.artifactId, thread, "Added more.", { save: "reply" }),
      ],
      "edited ${edit.version}, ${gone.error}, replies ${reply.replyCount}",
      abort,
    )
    assert.equal(said, "edited 2, comment_target_gone, replies 1")
    const versions = await artifactsNamed(owner, chat, "plan.md")
    assert.equal(versions.length, 1, "the chat lists one artifact")
    assert.equal(versions[0]?.version, 2, "the refused edit recorded nothing")
    const { versions: every } = await everyVersion(owner, {
      conversationId: chat,
      artifactId: plan.artifactId,
    })
    assert.equal(every.find((each) => each.version === 2)?.commentId, thread)
    assert.equal(every.find((each) => each.version === 1)?.commentId, undefined)
  },
)

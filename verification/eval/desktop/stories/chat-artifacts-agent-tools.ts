import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import {
  listComments,
  publish,
  readArtifact,
  replyToComment,
  writeFile,
} from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-015",
    scenario: "agent-reads-and-replies",
    needs: ["world.local", "agent.mock", "artifact.comments", "artifact.agent"],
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
    await owner.calls.artifacts.addComment(
      {
        conversationId: chat,
        artifactId: plan.artifactId,
        version: 1,
        anchor: { quote: "One.", prefix: "", suffix: "" },
        text: "Why one?",
      },
      { requestId: randomUUID() },
    )
    const answer = await runTurn(
      owner,
      agent,
      chat,
      "answer the comment",
      [
        readArtifact(plan.artifactId, { version: 1 }, { save: "read" }),
        listComments(plan.artifactId, { save: "list" }),
        replyToComment(
          plan.artifactId,
          "${list.threads.0.commentId}",
          "Because it is first.",
          {
            save: "reply",
          },
        ),
      ],
      "read ${read.version} of ${read.name} by ${list.threads.0.by}, replies ${reply.replyCount}",
      abort,
    )
    assert.equal(answer, "read 1 of plan.md by person, replies 1")
    const { comments } = await owner.calls.artifacts.listComments({
      conversationId: chat,
      artifactId: plan.artifactId,
    })
    assert.equal(comments.length, 1, "one thread")
    const [reply] = comments[0]?.replies ?? []
    assert.equal(reply?.text, "Because it is first.")
    assert.equal(reply?.author.kind, "agent", "the agent replied as the agent")
    assert.ok(reply?.author.executionId, "for the turn it ran in")
    assert.deepEqual(
      await artifactsNamed(owner, chat, "plan.md"),
      [plan],
      "reading changed nothing",
    )
  },
)

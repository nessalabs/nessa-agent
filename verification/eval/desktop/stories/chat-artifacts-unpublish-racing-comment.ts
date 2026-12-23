import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, deleteArtifact, openChat, runTurn } from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-008",
    scenario: "unpublish-racing-comment",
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
    const comment = (text: string) =>
      owner.calls.artifacts.addComment(
        { conversationId: chat, artifactId: plan.artifactId, version: 1, text },
        { requestId: randomUUID() },
      )
    await comment("before")
    const [racing, removed] = await Promise.all([
      refusal(comment("racing")),
      refusal(deleteArtifact(owner, plan.artifactId)),
    ])
    assert.equal(removed, "allowed")
    assert.ok(
      ["allowed", "artifact_not_found", "comment_target_gone"].includes(racing),
      racing,
    )
    assert.equal(
      await refusal(comment("after")),
      "artifact_not_found",
      "no comment is written once its artifact is gone",
    )
    assert.equal(
      await refusal(
        owner.calls.artifacts.listComments({
          conversationId: chat,
          artifactId: plan.artifactId,
        }),
      ),
      "artifact_not_found",
      "the artifact's comments went with it",
    )
  },
)

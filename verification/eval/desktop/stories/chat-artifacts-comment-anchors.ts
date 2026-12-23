import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PATH = "outputs/plan.md"

export default story(
  {
    rule: "ARTIFACT-009",
    scenario: "anchors-follow-the-newest-version",
    needs: ["world.local", "agent.mock", "artifact.comments"],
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
      [writeFile(PATH, "# Plan\nKeep this line.\nDrop this line.\n"), publish(PATH)],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const comment = (quote: string) =>
      owner.calls.artifacts.addComment(
        {
          conversationId: chat,
          artifactId: plan.artifactId,
          version: 1,
          anchor: { quote, prefix: "", suffix: "" },
          text: `about ${quote}`,
        },
        { requestId: randomUUID() },
      )
    assert.equal(
      await refusal(comment("Not in the plan.")),
      "invalid_request",
      "an anchor quotes the version it is on",
    )
    const kept = await comment("Keep this line.")
    const dropped = await comment("Drop this line.")
    assert.equal(kept.comment.outdated, false)
    await runTurn(
      owner,
      agent,
      chat,
      "publish the plan again",
      [
        writeFile(PATH, "# Plan\nKeep this line.\n"),
        publish(PATH, { artifactId: plan.artifactId, baseVersion: 1, replace: true }),
      ],
      "published again",
      abort,
    )
    const { comments } = await owner.calls.artifacts.listComments({
      conversationId: chat,
      artifactId: plan.artifactId,
    })
    const shown = new Map(comments.map((each) => [each.commentId, each.outdated]))
    assert.equal(
      shown.get(kept.comment.commentId),
      false,
      "a quote still there is current",
    )
    assert.equal(
      shown.get(dropped.comment.commentId),
      true,
      "a quote the newest version dropped is outdated",
    )
  },
)

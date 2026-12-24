import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { publish, say, writeFile } from "../steps/artifacts.ts"
import { stopTurnOf } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ARTIFACT-020",
    scenario: "ask-from-reply-by-name",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifact.comments",
      "artifact.agent",
      "artifact.window",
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
    const { comment } = await owner.calls.artifacts.addComment(
      {
        conversationId: chat,
        artifactId: plan.artifactId,
        version: 1,
        text: "Is this right?",
      },
      { requestId: randomUUID() },
    )
    const thread = comment.commentId
    await agent.queueTurn({
      steps: [say("Looking."), { do: "wait-cancel" }],
    })

    const window = await people.owner.window("chromium")
    const page = window.page
    await openArtifactInWindow(page, chat, "plan.md", abort)
    const artifact = page.locator("[data-artifact-view]")
    await artifact.getByRole("button", { name: "Comments", exact: true }).click()
    const rail = artifact.getByRole("complementary", { name: "Comments" })
    const row = rail.locator(`[data-thread="${thread}"]`)
    await row.getByRole("button", { name: "Reply", exact: true }).click()
    const ask = rail.getByRole("button", { name: "Ask agent", exact: true })
    assert.equal(await ask.getAttribute("aria-pressed"), "false")
    await rail.getByRole("textbox", { name: "Comment" }).fill("@agent check this")
    assert.equal(
      await ask.getAttribute("aria-pressed"),
      "true",
      "typing @agent turns Ask on, in a reply too",
    )
    await rail.getByRole("button", { name: "Send" }).click()

    await row.getByText("is working…").waitFor()
    const { executionTargets } = await nessaClient()
    const view = await owner.calls.sessions.get({ conversationId: chat })
    const asked = view.messages.find((message) =>
      message.userText?.includes("@agent check this"),
    )
    assert.equal(asked?.artifact?.commentId, thread, "the reply's ask names the thread")
    const target = executionTargets(view).find(
      (each) => each.executionId === asked?.executionId,
    )
    assert.ok(target, "the ask's turn can be stopped")
    await stopTurnOf(owner, target)
    await row.getByText("No reply").waitFor()
    await waitFor(
      () => row.getByText("is working…").count(),
      (count) => count === 0,
      abort,
      "the thread to stop showing the agent working",
    )
    assert.deepEqual(window.errors(), [])
  },
)

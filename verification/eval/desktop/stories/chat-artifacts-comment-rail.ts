import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-009",
    scenario: "window-rail-reads-every-page",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifact.comments",
      "artifact.window",
    ],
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
      [writeFile("outputs/plan.md", "# Plan\n\nOne.\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const long = (mark: string) => mark.repeat(4096)
    const threads: string[] = []
    for (let n = 0; n < 9; n += 1) {
      const { comment } = await owner.calls.artifacts.addComment(
        {
          conversationId: chat,
          artifactId: plan.artifactId,
          version: 1,
          text: long(String(n)),
        },
        { requestId: randomUUID() },
      )
      threads.push(comment.commentId)
    }
    for (let n = 0; n < 10; n += 1)
      await owner.calls.artifacts.addReply(
        {
          conversationId: chat,
          artifactId: plan.artifactId,
          commentId: threads[0] ?? "",
          text: long("r"),
        },
        { requestId: randomUUID() },
      )
    const firstPage = await owner.calls.artifacts.listComments({
      conversationId: chat,
      artifactId: plan.artifactId,
    })
    assert.ok(firstPage.next, "the threads take more than one page")
    assert.ok(firstPage.comments[0]?.earlier, "the busy thread names older replies")

    const window = await people.owner.window("chromium")
    const page = window.page
    await openArtifactInWindow(page, chat, "plan.md", abort)
    const artifact = page.locator("[data-artifact-view]")
    await artifact.getByRole("button", { name: "Comments", exact: true }).click()
    const rail = artifact.getByRole("complementary", { name: "Comments" })
    await rail.locator("[data-thread]").nth(8).waitFor()
    assert.equal(await rail.locator("[data-thread]").count(), 9, "every page shows")
    const busy = rail.locator(`[data-thread="${threads[0]}"]`)
    assert.equal(
      await busy.locator(".artifact-comment").count(),
      11,
      "the thread and every reply show",
    )

    const field = rail.getByRole("textbox", { name: "Comment" })
    const refusal = rail.getByRole("status")
    await field.fill("   ")
    await rail.getByRole("button", { name: "Send" }).click()
    await refusal.getByText("Write something first.").waitFor()

    await field.fill("  A window comment  ")
    await rail.getByRole("button", { name: "Send" }).click()
    await waitFor(
      async () => {
        const listed = rail
          .locator("[data-thread]")
          .filter({ hasText: "A window comment" })
        return (
          (await listed.count()) + (await rail.locator("[data-pending]").count()) * 10
        )
      },
      (shown) => shown === 1,
      abort,
      "the sent comment to show as a listed thread, with no pending row left",
    )
    const written: string[] = []
    let cursor: string | undefined
    do {
      const next = await owner.calls.artifacts.listComments({
        conversationId: chat,
        artifactId: plan.artifactId,
        ...(cursor === undefined ? {} : { cursor }),
      })
      written.push(...next.comments.map((comment) => comment.text))
      cursor = next.next
    } while (cursor !== undefined)
    assert.equal(written.at(-1), "A window comment", "the text is sent trimmed")
    assert.equal(written.length, 10, "blank text was never sent")
    assert.deepEqual(window.errors(), [])
  },
)

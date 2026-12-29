import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-021",
    scenario: "rail-closes-before-the-view",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.webkit",
      "agent.mock",
      "artifacts.listComments",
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
      [
        writeFile("outputs/plan.md", "# Plan\n\nOne.\n\nMarked words here.\n"),
        publish("outputs/plan.md"),
      ],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    await owner.artifacts.addComment(
      {
        sessionId: chat,
        artifactId: plan.artifactId,
        version: 1,
        anchor: {
          quote: "Marked words",
          prefix: "# Plan\n\nOne.\n\n",
          suffix: " here.\n",
        },
        text: "about the marked words",
      },
      { requestId: randomUUID() },
    )
    for (const engine of ["chromium", "webkit"] as const) {
      const window = await people.owner.window(engine)
      const page = window.page
      await openArtifactInWindow(page, chat, "plan.md", abort)
      const artifact = page.locator("[data-artifact-view]")
      const toggle = artifact.getByRole("button", { name: "Comments", exact: true })
      const rail = artifact.getByRole("complementary", { name: "Comments" })
      const plain = artifact.getByText("One.")

      await toggle.click()
      await rail.waitFor()
      await page.keyboard.press("Escape")
      await rail.waitFor({ state: "detached" })
      assert.equal(await artifact.count(), 1, "the first Esc leaves the artifact open")

      await toggle.click()
      await rail.waitFor()
      const marked = artifact.getByText("Marked words here.")
      const box = await marked.boundingBox()
      assert.ok(box, "the marked line is on screen")
      await page.mouse.click(box.x + 8, box.y + box.height / 2)
      assert.equal(await rail.count(), 1, "a click on a comment highlight keeps the rail")
      await plain.click()
      await rail.waitFor({ state: "detached" })
      assert.equal(await artifact.count(), 1, "a click outside the rail closes only it")

      await toggle.click()
      const field = rail.getByRole("textbox", { name: "Comment" })
      await field.fill("Not sent yet")
      await plain.click()
      await page.keyboard.press("Escape")
      assert.equal(
        await rail.count(),
        1,
        "unsent text keeps the rail through a click and Esc",
      )
      assert.equal(await field.inputValue(), "Not sent yet")
      await field.fill("")
      await page.keyboard.press("Escape")
      await rail.waitFor({ state: "detached" })

      await page.locator('[data-slot="focus-view-menu-trigger"]').click()
      await page.getByRole("menuitem", { name: "Show in outputs" }).click()
      const outputs = page.locator("[data-outputs-view]")
      await outputs.waitFor()
      await outputs.getByRole("button", { name: "Comments", exact: true }).click()
      const outputsRail = outputs.getByRole("complementary", { name: "Comments" })
      await outputsRail.waitFor()
      await page.keyboard.press("Escape")
      await outputsRail.waitFor({ state: "detached" })
      assert.equal(await outputs.count(), 1, "in Outputs too, Esc closes the rail first")
      await page.keyboard.press("Escape")
      await outputs.waitFor({ state: "detached" })
      assert.deepEqual(window.errors(), [], `${engine}: the window logged no errors`)
    }
  },
)

import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  artifactsNamed,
  openArtifactInWindow,
  openChat,
  readText,
  runTurn,
} from "../artifacts.ts"
import { typeInDocument } from "../pages/live-doc.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PLAN = "# Plan\n\nFirst day.\n\nLast day.\n"

async function comment(page: Page, letters: number, words: string) {
  for (let at = 0; at < letters; at += 1) await page.keyboard.press("Shift+ArrowLeft")
  await page
    .locator(".artifact-selection-actions")
    .getByRole("button", { name: "Comment" })
    .click()
  const rail = page.getByRole("complementary", { name: "Comments" })
  await rail.getByRole("textbox", { name: "Comment" }).fill(words)
  await rail.getByRole("button", { name: "Send" }).click()
  await rail.locator("[data-thread]").filter({ hasText: words }).waitFor()
}

export default story(
  {
    rule: "LIVEUI-007",
    scenario: "comment-while-editing",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifacts.listComments",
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
      [writeFile("outputs/plan.md", PLAN), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const window = await people.owner.window("chromium")
    const { page } = window
    await openArtifactInWindow(page, chat, "plan.md", abort)
    await typeInDocument(page, " We land at nine.", abort, "First day.")
    await comment(page, "at nine.".length, "Which airport?")

    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.equal(plan?.version, 2, "the comment saved a version")
    assert.equal(
      await readText(owner, chat, "plan.md"),
      "# Plan\n\nFirst day. We land at nine.\n\nLast day.\n",
    )
    const listed = await owner.artifacts.listComments({
      sessionId: chat,
      artifactId: plan.artifactId,
    })
    assert.equal(listed.items[0]?.version, 2)
    assert.equal(listed.items[0]?.anchor?.quote, "at nine.")

    const content = page.locator(".nessa-document-content")
    assert.equal(await content.getAttribute("contenteditable"), "true", "still editing")
    await content.locator("p", { hasText: "Last day." }).click()
    await page.keyboard.press("End")
    await comment(page, "day.".length, "Friday?")
    const both = await waitFor(
      () =>
        owner.artifacts.listComments({ sessionId: chat, artifactId: plan.artifactId }),
      ({ items }) => items.length === 2,
      abort,
      "both comments to be kept",
    )
    assert.ok(both.items.every((one) => one.version === 2 && !one.outdated))
    assert.equal((await artifactsNamed(owner, chat, "plan.md"))[0]?.version, 2)
    assert.deepEqual(window.errors(), [])
  },
)

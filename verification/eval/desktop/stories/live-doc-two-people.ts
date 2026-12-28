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
import { publish, writeFile } from "../steps/artifacts.ts"

const PLAN = "# Plan\n\nFirst day.\n\nLast day.\n"

const text = (page: Page) => page.locator(".nessa-document-content")

export default story(
  {
    rule: "LIVEUI-004",
    scenario: "two-windows-on-a-gateway",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifacts.listVersions",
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
    const says = (page: Page, words: string) =>
      waitFor(
        () => text(page).textContent(),
        (shown) => shown?.includes(words) ?? false,
        abort,
        `the window to show "${words}"`,
      )
    const typeAfter = async (page: Page, words: string, typed: string) => {
      await page.locator('[data-artifact-action="edit"]').click()
      await waitFor(
        () => text(page).getAttribute("contenteditable"),
        (editable) => editable === "true",
        abort,
        "the text to take typing",
      )
      await text(page).locator("p", { hasText: words }).click()
      await page.keyboard.press("End")
      await page.keyboard.type(typed)
    }

    const one = await people.owner.window("chromium")
    const two = await people.owner.window("chromium")
    for (const { page } of [one, two]) {
      await openArtifactInWindow(page, chat, "plan.md", abort)
      await waitFor(
        () => page.locator("[data-artifact-live]").getAttribute("data-artifact-live"),
        (at) => at === "shared",
        abort,
        "the document to be shared",
      )
    }
    for (const { page } of [one, two])
      await waitFor(
        () => page.locator("[data-artifact-people]").count(),
        (count) => count === 1,
        abort,
        "each window to show the other one",
      )

    await Promise.all([
      typeAfter(one.page, "First day.", " We land at nine."),
      typeAfter(two.page, "Last day.", " We fly at noon."),
    ])
    for (const { page } of [one, two]) {
      await says(page, "First day. We land at nine.")
      await says(page, "Last day. We fly at noon.")
    }
    assert.equal((await artifactsNamed(owner, chat, "plan.md"))[0]?.version, 1)

    await two.page.getByRole("button", { name: "Close", exact: true }).first().click()
    await one.page.keyboard.type(" Really.")
    await one.page.getByRole("button", { name: "Close", exact: true }).first().click()
    await waitFor(
      () => readText(owner, chat, "plan.md"),
      (saved) =>
        saved ===
        "# Plan\n\nFirst day. We land at nine. Really.\n\nLast day. We fly at noon.\n",
      abort,
      "a version with everything both windows typed",
    )
    assert.deepEqual([...one.errors(), ...two.errors()], [])
  },
)

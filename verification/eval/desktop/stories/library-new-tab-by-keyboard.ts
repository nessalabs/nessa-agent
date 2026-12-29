import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { installFakeBrowser } from "../../issues/window/fake-browser.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { openChat, runTurn } from "../artifacts.ts"
import {
  frontName,
  libraryCard,
  openLibraryPlace,
  reopenByPointer,
  tabNames,
  tabTo,
} from "../pages/library-tabs.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBTAB-005",
    scenario: "library-new-tab-by-keyboard",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifacts.list",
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
      "publish plan.md",
      [writeFile("outputs/plan.md", "# The plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    await chooseLayout(page, "Issues")
    await openLibraryPlace(page)
    await installFakeBrowser(page)
    await libraryCard(page, "plan.md").waitFor()
    await reopenByPointer(page)
    assert.equal(
      await page.evaluate(() => document.activeElement === document.body),
      true,
      "opening the Library puts the focus on no tab",
    )

    await page.keyboard.press("ControlOrMeta+t")
    const tiles = page.locator(".library-new-tab button")
    await tiles.first().waitFor()
    assert.deepEqual(await tiles.allInnerTexts(), ["Artifacts", "Web browser"])
    await page.keyboard.press("Enter")
    await waitFor(
      () => frontName(page),
      (name) => name === "Artifacts",
      abort,
      "Artifacts to take the New tab's place",
    )
    const card = '[data-library-card="plan.md"] .library-card-open'
    await waitFor(
      () => page.locator(card).filter({ visible: true }).count(),
      (drawn) => drawn > 0,
      abort,
      "the plan's card to be drawn",
    )
    await tabTo(page, card)
    await page.keyboard.press("Enter")
    await waitFor(
      () => tabNames(page),
      (names) => names.join() === "Library,The plan",
      abort,
      "the plan to take that place in turn",
    )
    await page
      .locator('.project-tabs [role="tab"][aria-selected="true"]:focus-visible')
      .waitFor()

    await page.keyboard.press("ControlOrMeta+t")
    await tiles.first().waitFor()
    await page.keyboard.press("Tab")
    await page.keyboard.press("Enter")
    const address = page.locator(
      '.project-tab-body .workspace-browser:not([hidden]) input[aria-label="Web address"]',
    )
    await address.waitFor()
    await address.fill("example.test")
    await address.press("Enter")
    await waitFor(
      () => tabNames(page),
      (names) => names.length === 3 && names[2] === "Page at example.test",
      abort,
      "the web page to stand beside the plan",
    )

    await tabTo(page, '.project-tabs [role="tab"][aria-selected="true"]', "Shift+Tab")
    await page.keyboard.press("ArrowLeft")
    await page
      .locator(".artifact-tab")
      .getByRole("heading", { name: "The plan" })
      .waitFor()
    await tabTo(page, ".artifact-chat-bubble")
    await page.keyboard.press("Enter")
    await page
      .getByRole("button", { name: "Hide chat" })
      .and(page.locator('[aria-expanded="true"]'))
      .waitFor()
    assert.deepEqual(window.errors(), [])
  },
)

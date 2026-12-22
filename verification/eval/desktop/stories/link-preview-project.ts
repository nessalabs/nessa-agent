import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  clickLinkInPage,
  keyInPage,
  livePages,
  noLivePages,
  projectChatInWindow,
  shownPage,
  stripTabs,
  yieldedPages,
} from "../linked-pages.ts"

const NOTES = "https://notes.test/read"
const NEXT = "https://other.test/next"

export default story(
  {
    rule: "LINKPOP-005",
    scenario: "link-preview-project-view",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    const reply = `It is in [the notes](${NOTES}).`
    await projectChatInWindow(page, owner, world.agent("codex"), reply, abort)
    const link = page.getByRole("link", { name: "the notes" })
    const preview = page.locator("[data-link-preview]")
    const before = await stripTabs(page)

    const open = async () => {
      await link.click()
      const shown = await shownPage(page, NOTES, abort)
      await preview.getByText("Page on notes.test").first().waitFor()
      return shown
    }
    const gone = async (how: string) => {
      await noLivePages(page, abort)
      await preview.waitFor({ state: "detached" })
      assert.deepEqual(await stripTabs(page), before, `${how} leaves the tabs alone`)
      assert.ok(await link.isVisible(), `${how} leaves the chat in front`)
    }

    await open()
    await page.keyboard.press("Escape")
    await gone("Escape")
    await open()
    await preview.getByRole("button", { name: "Close" }).click()
    await gone("Close")
    await open()
    await page.mouse.click(4, 4)
    await gone("a click outside")

    const left = await open()
    await keyInPage(page, left.key, "Escape")
    await gone("Escape inside the page")
    assert.deepEqual(
      await yieldedPages(page),
      [left.key],
      "the page hands the keyboard back to the window",
    )

    const popped = await open()
    await clickLinkInPage(page, popped.key, NEXT)
    const next = await shownPage(page, NEXT, abort)
    assert.equal(next.key, popped.key, "a link in the pop-up stays in the pop-up")
    assert.equal(await preview.count(), 1)

    await keyInPage(page, popped.key, "Enter")
    await preview.waitFor({ state: "detached" })
    const front = page.locator('.project-tabs [role="tab"][aria-selected="true"]')
    await waitFor(
      () => front.getAttribute("data-tab"),
      (tab) => tab?.startsWith("web:") === true,
      abort,
      "the page to be the project's front tab",
    )
    const kept = await shownPage(page, NEXT, abort)
    assert.deepEqual(
      [kept.key, kept.loads, (await livePages(page)).length],
      [popped.key, next.loads, 1],
      "the tab holds the same live page, never loaded again",
    )

    await clickLinkInPage(page, kept.key, NOTES)
    const over = await shownPage(page, NOTES, abort)
    assert.notEqual(over.key, kept.key, "a page's link to another site pops up")
    await waitFor(
      () => livePages(page),
      (each) => each.find((one) => one.key === kept.key)?.bounds === null,
      abort,
      "the page under the pop-up to be taken out of its way",
    )
    await preview.getByRole("button", { name: "Open Beside" }).click()
    await preview.waitFor({ state: "detached" })
    const beside = await waitFor(
      () => livePages(page),
      (each) => {
        const [left, right] = [kept.key, over.key].map(
          (key) => each.find((one) => one.key === key)?.bounds,
        )
        return Boolean(left && right && right.left >= left.left + left.width)
      },
      abort,
      "the kept page to stand right of the page it was opened from",
    )
    assert.deepEqual(
      beside.map((one) => [one.key, one.loads]),
      [
        [kept.key, kept.loads],
        [over.key, 1],
      ],
    )
  },
)

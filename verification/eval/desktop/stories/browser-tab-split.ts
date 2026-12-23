import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  livePages,
  pressInPage,
  projectChatInWindow,
  shownPage,
  stripTabs,
} from "../linked-pages.ts"

const NOTES = "https://notes.test/"
const CARRYING = "[data-drag-carrying]"

async function openPageTab(page: Page): Promise<string> {
  await page.locator(".project-tabs .issues-add").click()
  const field = page.locator(".project-new-tab-field input")
  await field.fill("notes.test")
  await page.keyboard.press("Enter")
  await page.locator(".project-browser:not([hidden])").waitFor()
  const tab = await page
    .locator('.project-tabs [role="tab"][aria-selected="true"]')
    .getAttribute("data-tab")
  return tab ?? ""
}

async function dragTo(
  page: Page,
  from: Locator,
  target: Locator,
  across: number,
  abort: AbortSignal,
) {
  const boxOf = async (each: Locator, what: string) => {
    const box = await each.boundingBox()
    assert.ok(box, `the drag's ${what} is drawn`)
    return box
  }
  const grab = async () => {
    const start = await boxOf(from, "tab")
    await page.mouse.move(start.x + 40, start.y + start.height / 2)
    await page.mouse.down()
    await page.mouse.move(start.x + 60, start.y + 60, { steps: 4 })
  }
  await grab()
  const calledOff = async () => (await page.locator(CARRYING).count()) === 0
  const placeholder = page.locator(".split-panes-placeholder")
  await waitFor(
    async () => {
      const end = await boxOf(target, "target")
      const x = end.x + end.width * across
      const y = end.y + end.height / 2
      await page.mouse.move(x - 4, y, { steps: 3 })
      await page.mouse.move(x, y, { steps: 3 })
      if (await placeholder.isVisible()) return true
      if (await calledOff()) {
        await page.mouse.up()
        await grab()
      }
      return false
    },
    (shown) => shown,
    abort,
    "the drag to show where it would drop",
  )
  await page.mouse.up()
}

export default story(
  {
    rule: "TABSPLIT-005",
    scenario: "browser-tab-beside-a-chat",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    const agent = world.agent("codex")
    await projectChatInWindow(page, owner, agent, "In the notes.", abort)
    const chatTab = page.locator('.project-tabs [role="tab"][data-tab^="chat:"]')
    const panes = page.locator(".project-chat [data-pane-key]")
    const browser = page.locator(".workspace-browser-pane .project-browser")
    const count = (panesDrawn: number, what: string) =>
      waitFor(
        () => panes.count(),
        (each) => each === panesDrawn,
        abort,
        what,
      )

    const id = await openPageTab(page)
    const loaded = await shownPage(page, NOTES, abort)
    await chatTab.click()
    await page.locator('[data-role="agent"]').first().waitFor()
    const tab = page.locator(`.project-tabs [data-tab="${id}"]`)
    await dragTo(page, tab, panes.first(), 0.9, abort)
    await count(2, "the page to open beside the chat")
    await shownPage(page, NOTES, abort)
    assert.ok(
      !(await stripTabs(page)).includes(id),
      "the split page has no tab of its own",
    )
    assert.equal(await browser.locator(".workspace-browser-toolbar").count(), 1)
    await waitFor(
      () =>
        Promise.all([
          page.locator(".project-chat .workspace-session-pane").boundingBox(),
          browser.boundingBox(),
        ]),
      ([chat, web]) => chat !== null && web !== null && web.x >= chat.x + chat.width,
      abort,
      "the page to rest right of the chat",
    )

    await browser.getByRole("button", { name: "Open as a tab" }).click()
    await count(1, "the page to stand alone in its own tab")
    assert.ok((await stripTabs(page)).includes(id), "the page has its tab back")

    await chatTab.click()
    await dragTo(page, tab, panes.first(), 0.5, abort)
    await waitFor(
      () => browser.count(),
      (each) => each === 1,
      abort,
      "a drop on the middle to put the page in the chat's place",
    )
    await count(1, "one pane after the drop on the middle")

    await chatTab.click()
    await dragTo(page, tab, panes.first(), 0.9, abort)
    await count(2, "the page beside the chat again")
    const live = await livePages(page)
    assert.deepEqual(
      live.map((each) => [each.key, each.loads]),
      [[loaded.key, 1]],
      "one live page through every move, never loaded again",
    )
    await page.locator(".project-chat .workspace-session-pane").click()
    await page.locator(".workspace-session-pane[data-pane-focused]").first().waitFor()
    await pressInPage(page, loaded.key)
    await page.locator(".workspace-browser-pane[data-pane-focused]").first().waitFor()
    assert.equal(
      await page.evaluate(() => document.activeElement?.tagName),
      "BODY",
      "the chat gives up the caret, so it cannot take the pane back",
    )
    await page.keyboard.press("ControlOrMeta+w")
    await count(1, "the chat alone once the page's pane closes")
    assert.equal((await livePages(page)).length, 0, "closing the pane closes the page")
    assert.ok(!(await stripTabs(page)).includes(id))
  },
)

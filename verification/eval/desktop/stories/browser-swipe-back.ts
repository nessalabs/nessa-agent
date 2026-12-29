import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { installLivePages, livePages, shownPage } from "../linked-pages.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { drag, installHistory, swipe, swipedPages, watchDrop } from "../swiped-pages.ts"

const START = "https://notes.test/read"
const LIST_TAKES_SCROLL_MS = 150
const TITLES = ["First page", "Second page", "Third page", "Fourth page", "Fifth page"]

export default story(
  {
    rule: "PAGESWIPE-009",
    scenario: "browser-swipe-back",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "columns"),
    )
    await page.reload()
    await installLivePages(page)
    await createChatInWindow(
      page,
      owner,
      world.agent("codex"),
      "Where is it written?",
      START,
      abort,
    )
    await page.locator('[data-role="agent"]').getByRole("link", { name: START }).click()
    const { key } = await shownPage(page, START, abort)
    await installHistory(page, TITLES, 3)
    const drop = page.locator("[data-page-swipe]")
    const back = page.locator("[data-link-preview]").getByRole("button", { name: "Back" })
    await waitFor(() => back.isEnabled(), Boolean, abort, "the page to have a way back")
    const covered = () =>
      waitFor(
        () => livePages(page),
        (pages) => pages.every((each) => each.bounds === null),
        abort,
        "the live page to stand aside for its picture",
      )
    const shown = () =>
      waitFor(
        () => livePages(page),
        (pages) => pages.some((each) => each.key === key && each.bounds !== null),
        abort,
        "the live page to be back",
      )
    const at = (page_: number, why: string) =>
      waitFor(
        () => swipedPages(page),
        (now) => now.at === page_,
        abort,
        why,
      )

    const frames = await watchDrop(page)
    await swipe(page, key, "began", 1, 0)
    await drag(page, key, 30, 0, 30)
    await covered()
    await waitFor(
      () => drop.evaluate((layer) => getComputedStyle(layer).opacity),
      (opacity) => opacity === "1",
      abort,
      "the drop to be seen over the page's picture",
    )
    await swipe(page, key, "lifted")
    await drop.waitFor({ state: "detached" })
    await shown()
    assert.deepEqual(
      await swipedPages(page),
      { at: 3, taps: [], hold: null },
      "a short pull goes nowhere",
    )

    await swipe(page, key, "began", 2, 0)
    await drag(page, key, 80, 0)
    assert.equal((await swipedPages(page)).at, 3, "nothing moves before the fingers lift")
    await swipe(page, key, "lifted")
    await at(2, "one page back")
    await drop.waitFor({ state: "detached" })
    await shown()

    for (const [to, dx] of [
      [1, 80],
      [0, 80],
      [1, -80],
      [2, -80],
      [3, -80],
    ] as const) {
      await swipe(page, key, "began", Math.sign(dx), 0)
      await drag(page, key, dx, 0, 4)
      await swipe(page, key, "lifted")
      await at(to, `page ${to}, by a swipe that did not wait for the last one to leave`)
    }
    await drop.waitFor({ state: "detached" })
    await shown()

    const openList = async () => {
      await swipe(page, key, "began", 2, 0)
      await drag(page, key, 80, 0)
      await covered()
      await drag(page, key, 0, 0, 24)
      await drag(page, key, 60, 0)
      await page.getByRole("listbox", { name: "Pages before" }).waitFor()
      await page.waitForTimeout(LIST_TAKES_SCROLL_MS)
    }
    await openList()
    const rows = page.getByRole("option")
    assert.deepEqual(await rows.allTextContents(), [
      "Third page",
      "Second page",
      "First page",
    ])
    const boxes = await rows.evaluateAll((all) =>
      all.map((each) => each.getBoundingClientRect().top),
    )
    assert.ok(
      boxes.every((top, row) => row === 0 || top < (boxes[row - 1] ?? 0)),
      "the nearest page is at the bottom",
    )
    assert.equal((await swipedPages(page)).hold, "list", "every gesture is the list's")
    await swipe(page, key, "lifted")
    await swipe(page, key, "began")
    await drag(page, key, 0, -44, 6)
    await swipe(page, key, "lifted")
    const chosen = page.getByRole("option", { selected: true })
    await waitFor(
      () => chosen.textContent(),
      (title) => title === "Second page",
      abort,
      "one scroll to choose the next row",
    )
    assert.equal((await swipedPages(page)).at, 3, "letting go of the list opens nothing")
    await page.waitForTimeout(1_200)
    assert.equal((await swipedPages(page)).at, 3, "it waits on that row first")
    await at(1, "the page rested on")
    await drop.waitFor({ state: "detached" })
    await shown()
    const { taps, hold } = await swipedPages(page)
    assert.deepEqual([taps, hold], [[...Array(7).fill("full"), "list", "row"], null])

    await openList()
    await swipe(page, key, "lifted")
    await page.keyboard.press("Escape")
    await drop.waitFor({ state: "detached" })
    assert.ok(await back.isVisible(), "Escape closes the list and not what it is over")
    const address = page.locator("[data-link-preview] .workspace-browser-toolbar")
    await openList()
    await swipe(page, key, "lifted")
    await address.click({ position: { x: 4, y: 4 } })
    await drop.waitFor({ state: "detached" })
    assert.equal((await swipedPages(page)).at, 1, "a click outside changes no page")
    await openList()
    await page.getByRole("option", { name: "First page" }).click()
    await at(0, "the page clicked")
    await drop.waitFor({ state: "detached" })

    const seen = (await frames()).filter(({ arrow }) => arrow.shown > 0.02)
    const outside = seen.filter(
      ({ depth, arrow }) => arrow.left < 0 || arrow.right > depth,
    )
    const uneven = seen.filter(
      ({ depth, arrow }) => Math.abs((arrow.left + arrow.right) / 2 - depth / 2) > 0.5,
    )
    assert.ok(seen.length > 60, `the arrow was measured in ${seen.length} frames`)
    assert.deepEqual([outside.length, uneven.length], [0, 0])
  },
)

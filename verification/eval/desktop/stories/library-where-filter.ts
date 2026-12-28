import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { chooseFilter, openFilter, waitForCards } from "../pages/library.ts"
import { card, menuItem, openSampleLibrary } from "../pages/library-folders.ts"

const published = [
  "trip-planner.html",
  "lisbon-notes.md",
  "sprint-board.html",
  "standup-notes.md",
  "word-duel.html",
  "potluck-sign-up.html",
  "reading-club.md",
]

export default story(
  {
    rule: "LIBACT-006",
    scenario: "where-filter-and-one-menu",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    const origin = new URL(base.page.url()).origin
    const page = await base.page.context().newPage()
    await openSampleLibrary(page, origin, "library-all")
    const line = (name: string) => card(page, name).locator(".library-card-meta")
    await line("trip-planner.html").getByText("Published ·").waitFor()

    await openFilter(page, "type")
    await page.getByRole("menuitemradio", { name: "Any type" }).waitFor()
    await page.locator('[data-library-filter="where"]').click()
    await page.getByRole("menuitemradio", { name: "Synced" }).waitFor()
    assert.equal(
      await page.locator('[role="menu"]:visible').count(),
      2,
      "one press on another filter closes the first and opens the second",
    )
    await page.getByRole("menuitemradio", { name: "Synced" }).dispatchEvent("contextmenu")
    assert.equal(
      await menuItem(page, "New folder").count(),
      0,
      "a right-click on an open menu is not a right-click on the page",
    )
    await page.keyboard.press("Escape")
    await page.getByRole("menu").first().waitFor({ state: "detached" })

    await chooseFilter(page, "where", "Published")
    await waitForCards(page, published, abort, "published ones, folders or not")
    assert.doesNotMatch(
      await line("trip-planner.html").innerText(),
      /Published/,
      "the filter already says so",
    )
    await card(page, "trip-planner.html").click({ button: "right" })
    await menuItem(page, "Copy link").waitFor()
    await page.keyboard.press("Escape")

    await page.locator(".library-search input").fill("nothing is called this")
    await page.getByText("Nothing matches.").waitFor()
    await page.locator(".library-search input").fill("")
    await waitForCards(page, published, abort, "published ones after search cleared")

    for (const [scene, folders] of [
      ["library-all&cloudWeather=offline", 1],
      ["library-all&cloudWeather=absent", 0],
    ] as const) {
      await openSampleLibrary(page, origin, scene)
      const note = page.getByText("Couldn’t read your folders.")
      if (folders === 1) await note.waitFor()
      else await page.locator("[data-library-add]").waitFor({ state: "detached" })
      assert.equal(await note.count(), folders)
      await card(page, "standup-notes.md").waitFor()
      if (folders === 0) {
        await page.locator("[data-library-filters]").click()
        await page.locator('[data-library-filter="from"]').waitFor()
        assert.equal(await page.locator('[data-library-filter="where"]').count(), 0)
        await page.keyboard.press("Escape")
      } else {
        await chooseFilter(page, "where", "Synced")
        await page.getByText("Couldn’t read where your artifacts are.").waitFor()
        await chooseFilter(page, "where", "Anywhere")
        await card(page, "standup-notes.md").waitFor()
      }
      assert.doesNotMatch(
        await line("trip-planner.html").innerText(),
        /Published/,
        "nothing is said about a place that was not read",
      )
    }
  },
)

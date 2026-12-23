import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  card,
  glow,
  menuItem,
  nameField,
  openSampleLibrary,
  tile,
  tilesShown,
  waitForFocus,
} from "../pages/library-folders.ts"

export default story(
  {
    rule: "LIBACT-004",
    scenario: "folders-by-pointer-and-keyboard",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    const origin = new URL(base.page.url()).origin
    const page = await base.page.context().newPage()
    await openSampleLibrary(page, origin, "library-all")
    assert.deepEqual(await tilesShown(page), ["Team", "Games"])
    assert.equal(
      await card(page, "standup-notes.md").count(),
      0,
      "an artifact in a folder drawn here is inside it",
    )

    const [team, games] = await Promise.all([glow(page, "Team"), glow(page, "Games")])
    assert.ok(team && games && team !== games, "each folder glows in its name's hue")

    await page.locator(".library-title").click({ button: "right" })
    await menuItem(page, "New folder").click()
    await nameField(page).waitFor()
    await waitForFocus(page, "Folder name", abort, "the name is ready to type")
    await nameField(page).fill("Trips")
    await page.keyboard.press("Enter")
    await tile(page, "Trips").waitFor()
    const trips = await glow(page, "Trips")
    await waitForFocus(page, "Trips", abort, "focus stays on the folder just made")

    await card(page, "trip-planner.html").dragTo(tile(page, "Trips"))
    await card(page, "trip-planner.html").waitFor({ state: "detached" })

    await tile(page, "Trips").focus()
    await page.keyboard.press("F2")
    await nameField(page).fill("Lisbon 2027")
    await page.keyboard.press("Enter")
    await tile(page, "Lisbon 2027").waitFor()
    assert.notEqual(await glow(page, "Lisbon 2027"), trips, "the glow follows the name")
    await waitForFocus(page, "Lisbon 2027", abort, "focus stays on the renamed folder")

    await page.keyboard.press("Enter")
    await card(page, "trip-planner.html").waitFor()
    assert.equal(await page.locator(".library-title").innerText(), "Lisbon 2027")
    await card(page, "trip-planner.html").locator(".library-card-open").focus()
    await page.keyboard.press("Shift+F10")
    const out = menuItem(page, "Move out of Lisbon 2027")
    await out.waitFor()
    for (let at = 0; at < 12; at += 1) {
      if (await out.evaluate((item) => item === document.activeElement)) break
      const before = await page.evaluateHandle(() => document.activeElement)
      await page.keyboard.press("ArrowDown")
      await page.waitForFunction((was) => document.activeElement !== was, before)
    }
    await page.keyboard.press("Enter")
    await card(page, "trip-planner.html").waitFor({ state: "detached" })
    assert.equal(
      await page.locator(".library-empty").innerText(),
      "This folder is empty.",
    )

    await page.locator(".library-crumb-back").click()
    await card(page, "trip-planner.html").waitFor()
    await tile(page, "Games").focus()
    await page.keyboard.press("Delete")
    await tile(page, "Games").waitFor({ state: "detached" })
    await card(page, "word-duel.html").waitFor()
    await waitForFocus(page, "Lisbon 2027", abort, "focus moves to the next folder")
    await page.keyboard.press("Delete")
    await tile(page, "Lisbon 2027").waitFor({ state: "detached" })
    await waitForFocus(page, "Team", abort, "focus moves to the folder that is left")
    await page.keyboard.press("Delete")
    await tile(page, "Team").waitFor({ state: "detached" })
    await waitForFocus(
      page,
      "Open Trip planner",
      abort,
      "with no folder left, focus moves to the first artifact",
    )

    await card(page, "trip-planner.html").locator(".library-card-open").click()
    await page.locator("[data-artifact-view]").waitFor()
    await page.keyboard.press("Escape")
    await page.locator("[data-artifact-view]").waitFor({ state: "detached" })
    await page.locator(".library-entry").first().click()
    await page.locator('[role="tab"][aria-selected="true"]').waitFor()
    assert.equal(
      await page.locator('[role="tab"][aria-selected="true"]').innerText(),
      "Recents",
      "coming back opens Recents",
    )

    await page.getByRole("tab", { name: "Projects" }).click()
    await page.locator('[data-library-folder="trips"]').click()
    await card(page, "trip-planner.html").click({ button: "right" })
    await menuItem(page, "Move to Lisbon").click()
    await card(page, "trip-planner.html").waitFor({ state: "detached" })
    await tile(page, "Lisbon").click()
    await page.setViewportSize({ width: 390, height: 844 })
    await card(page, "trip-planner.html").locator(".library-card-open").focus()
    await page.keyboard.press("Shift+F10")
    await menuItem(page, "Move out of Lisbon").press("Enter")
    await card(page, "trip-planner.html").waitFor({ state: "detached" })
    await waitForFocus(
      page,
      "trips",
      abort,
      "on a narrow page focus goes to the way back",
    )
  },
)

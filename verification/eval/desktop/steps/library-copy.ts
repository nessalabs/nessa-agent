import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../../src/index.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { menuItem, openSampleLibrary, waitForFocus } from "../pages/library-folders.ts"
import {
  frontName,
  libraryCard,
  openLibraryPlace,
  tabNames,
} from "../pages/library-tabs.ts"

const link = "https://sprint-board-sam.nessa.page"

export async function copyFromALink(
  { people, abort }: Pick<CheckContext, "people" | "abort">,
  engine: "chromium" | "webkit",
) {
  const base = await people.owner.window(engine, { host: "desktop" })
  const origin = new URL(base.page.url()).origin
  const page = await base.page.context().newPage()
  await openSampleLibrary(page, origin, "library-all")

  await page.locator(".library-title").click({ button: "right" })
  await menuItem(page, "New folder").waitFor()
  assert.deepEqual(await page.getByRole("menuitem").allInnerTexts(), [
    "Copy from a link…",
    "New folder",
  ])
  await menuItem(page, "Copy from a link…").click()
  const field = page.getByRole("textbox", { name: "Link to the app" })
  await waitForFocus(page, "Link to the app", abort, "the link field")
  await field.fill(link)
  await page.keyboard.press("Enter")
  await page
    .getByRole("dialog")
    .getByText("The owner doesn’t let others copy this.")
    .waitFor()
  await page.keyboard.press("Escape")
  await field.waitFor({ state: "detached" })
  await waitForFocus(page, "New", abort, "back on the button that adds things")

  await page.keyboard.press("Enter")
  await menuItem(page, "Copy from a link…").waitFor()
  await waitForFocus(page, "Copy from a link…", abort, "the first item")
  await page.keyboard.press("Enter")
  await field.waitFor()
  await page.getByRole("button", { name: "Not now" }).click()
  await field.waitFor({ state: "detached" })

  await page.locator("[data-library-own-folder]").first().click()
  await page.locator(".library-crumb-back").waitFor()
  assert.equal(
    await page.locator("[data-library-add]").count(),
    0,
    "a copy goes to no folder, so a folder does not offer it",
  )

  await page.getByRole("button", { name: "Library", exact: true }).last().click()
  await copyOpensInATab(page, abort)
}

async function copyOpensInATab(page: Page, abort: AbortSignal) {
  await page.locator('[data-library-card="sprint-board.html"]').click({ button: "right" })
  await menuItem(page, "Page settings").click()
  const allow = page.getByRole("switch", { name: "Let others make their own copy" })
  await allow.click()
  await waitFor(
    () => allow.getAttribute("aria-checked"),
    (checked) => checked === "true",
    abort,
    "copies allowed",
  )

  await chooseLayout(page, "Issues")
  await openLibraryPlace(page)
  await page.getByRole("tab", { name: "Artifacts" }).click()
  await libraryCard(page, "sprint-board.html").waitFor()

  await page.locator("[data-library-add]").click()
  await menuItem(page, "Copy from a link…").click()
  await page.getByRole("textbox", { name: "Link to the app" }).fill(link)
  await page.getByRole("button", { name: "Make a copy" }).click()
  await waitFor(
    () => tabNames(page),
    (names) => names.length === 2,
    abort,
    "the copy's own tab",
  )
  assert.notEqual(await frontName(page), "Library", "the copy is in front")
  await page.locator(".artifact-tab:not([hidden])").waitFor()
}

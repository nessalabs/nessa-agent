import assert from "node:assert/strict"
import { openSettings, waitFor, type CheckContext } from "../src/index.ts"
import { closeSettings } from "../src/window-settings.ts"
import { createChatInWindow } from "./pages/workspace.ts"
import { rowActsAsTitlebar } from "./titlebar-row.ts"
import { commandKey } from "../src/command-key.ts"

export async function everyPageActs(
  engine: "chromium" | "webkit",
  { world, people, abort }: CheckContext,
): Promise<void> {
  const client = await people.owner.app()
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page, host } = opened
  assert.ok(host)
  await page.setViewportSize({ width: 1440, height: 900 })
  const holds = (where: string, expected?: { panes?: boolean }) =>
    rowActsAsTitlebar(page, host, where, expected)

  await page.locator("[data-composer-field]").first().waitFor()
  await holds("a new chat's home")
  await createChatInWindow(
    page,
    client,
    world.agent("codex"),
    "open chat for the titlebar",
    "titlebar ready",
    abort,
  )
  await holds("one chat")
  await page.keyboard.press(`${await commandKey(page)}+KeyB`)
  await holds("one chat, no sidebar")
  await page.keyboard.press(`${await commandKey(page)}+KeyB`)
  await page.getByRole("button", { name: /^Show Panel/ }).click()
  await holds("the right panel")
  await page.getByRole("button", { name: /^Hide Panel/ }).click()
  await page.keyboard.press(`${await commandKey(page)}+Shift+KeyN`)
  await waitFor(
    () => page.locator("article[data-pane-key]").count(),
    (count) => count === 2,
    abort,
    "a second pane",
  )
  await holds("two chats side by side", { panes: true })
  await page.keyboard.press(`${await commandKey(page)}+KeyW`)
  await page.keyboard.press(`${await commandKey(page)}+Shift+KeyA`)
  await page.locator(".workspace-overview-layer").waitFor()
  await holds("the Agents overview")
  await page.keyboard.press("Escape")

  await page.locator(".sidebar-view-toggle").click()
  const places = page.locator(".workspace-sidebar .sidebar-place")
  await places.first().waitFor()
  for (let at = 0; at < (await places.count()); at += 1) {
    const place = places.nth(at)
    await place.click()
    await holds(`the place ${(await place.innerText()).trim()}`)
  }
  await page.locator(".sidebar-view-toggle").click()
  await page
    .locator(".workspace-sidebar")
    .getByRole("button", { name: /^Library/ })
    .click()
  await page.locator('.place-view[data-place="library"]:not([hidden])').waitFor()
  await holds("the Library")

  await openSettings(page, abort, "Appearance")
  const tabs = page.locator(".settings-nav-item")
  for (let at = 0; at < (await tabs.count()); at += 1) {
    await tabs.nth(at).click()
    await holds(`Settings, ${(await tabs.nth(at).innerText()).trim()}`)
  }
  await closeSettings(page, abort)

  await page.evaluate(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await page.reload()
  await page.locator(".issues-side .issues-side-new").click()
  const field = page.locator(".project-new-tab-field input")
  await field.waitFor()
  await holds("a project's new tab")
  assert.deepEqual(opened.errors(), [])
}

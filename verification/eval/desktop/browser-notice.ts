import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { reloadSettled } from "./pages/reload.ts"

const BROWSER = ".project-page[data-stripless] .project-browser"

async function installAskingBrowser(page: Page): Promise<void> {
  await page.evaluate(() => {
    const win = window as unknown as Record<string, unknown>
    let url = ""
    win.__fakeBrowser = (_key: string, action: { kind: string; url?: string }) => {
      if (action.kind === "openInBrowser")
        return Promise.reject(new Error("This site is blocked."))
      if (action.kind === "show" || action.kind === "navigate") url = action.url ?? ""
      if (action.kind !== "read") return Promise.resolve(null)
      return Promise.resolve({
        url,
        favicon: null,
        faviconSettled: true,
        title: "Asks for a passkey",
        color: "#751a0c",
        audible: false,
        snapshot: null,
        canGoBack: false,
        canGoForward: false,
        passkeyAsks: 1,
      })
    }
  })
}

const look = (page: Page) =>
  page.evaluate((browser) => {
    const root = document.querySelector(browser)
    const notices = root?.querySelector(".workspace-browser-notices")
    const slot = root?.querySelector(".workspace-browser-page")?.getBoundingClientRect()
    const bar = root?.querySelector(".workspace-browser-toolbar")?.getBoundingClientRect()
    const shown = Array.from(notices?.children ?? []).filter(
      (each) => getComputedStyle(each).display !== "none",
    )
    const style = notices ? getComputedStyle(notices) : null
    return {
      said: shown.map((each) => each.querySelector("[role]")?.textContent ?? ""),
      background: style?.backgroundColor ?? "",
      ink: style?.color ?? "",
      taken: slot && bar ? slot.top - bar.bottom : -1,
      covered: slot && notices ? notices.getBoundingClientRect().bottom - slot.top : -1,
    }
  }, BROWSER)

export async function oneNoticeInPageColor(
  engine: "chromium" | "webkit",
  { people, abort }: CheckContext,
): Promise<void> {
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  await page.evaluate(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await reloadSettled(page)
  await installAskingBrowser(page)
  await page.locator(".issues-side .issues-side-new").click()
  const field = page.locator(".project-new-tab-field input")
  await field.waitFor()
  await field.fill("asks.test")
  await page.keyboard.press("Enter")

  const passkey = await waitFor(
    () => look(page),
    (each) =>
      each.said[0] === "Passkeys aren't available in this build." &&
      each.background === "rgb(117, 26, 12)",
    abort,
    "the passkey notice in the page's color",
  )
  assert.equal(passkey.said.length, 1)
  assert.equal(passkey.ink, "rgb(255, 255, 255)")
  assert.ok(passkey.taken >= 34, `the page starts below the notice: ${passkey.taken}`)
  assert.ok(Math.abs(passkey.covered) < 1, "the notice ends where the page starts")

  await page
    .locator(BROWSER)
    .getByRole("button", { name: "Open in your browser" })
    .click()
  const refused = await waitFor(
    () => look(page),
    (each) => each.said[0] === "This site is blocked.",
    abort,
    "the newer notice in place of the passkey one",
  )
  assert.equal(refused.said.length, 1)

  await page.locator(BROWSER).getByRole("button", { name: "Dismiss" }).click()
  const closed = await waitFor(
    () => look(page),
    (each) => each.said.length === 0,
    abort,
    "the notice to close",
  )
  assert.ok(closed.taken < 1, `the page takes the room back: ${closed.taken}`)
  await page.waitForTimeout(2_000)
  assert.deepEqual((await look(page)).said, [], "a read does not bring it back")
  assert.deepEqual(opened.errors(), [])
}

import assert from "node:assert/strict"
import type { CheckContext } from "../src/index.ts"
import { reloadSettled } from "./pages/reload.ts"

type Engine = "chromium" | "webkit"
type Call = { key: string; kind: string; url?: string; placed?: boolean }

export async function pagesKept(engine: Engine, { people }: CheckContext): Promise<void> {
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  await page.evaluate(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await reloadSettled(page)
  await page.evaluate(() => {
    const win = window as unknown as Record<string, unknown>
    const calls: Call[] = []
    const urls = new Map<string, string>()
    const picture =
      "data:image/svg+xml," +
      encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>')
    win.__pageCalls = calls
    win.__fakeBrowser = (
      key: string,
      action: { kind: string; url?: string; bounds?: unknown },
    ) => {
      if (action.kind === "show") urls.set(key, action.url ?? "")
      if (["show", "close", "navigate", "place", "reload"].includes(action.kind))
        calls.push({
          key,
          kind: action.kind,
          url: action.url,
          placed: action.bounds !== null,
        })
      const url = urls.get(key)
      if (!["read", "snapshot"].includes(action.kind) || url === undefined)
        return Promise.resolve(null)
      const closed = calls.some((call) => call.key !== key && call.url === url)
      return Promise.resolve({
        url,
        favicon: null,
        faviconSettled: true,
        title: `Page at ${new URL(url).hostname}`,
        color: closed ? null : "#e15234",
        audible: false,
        snapshot: action.kind === "snapshot" ? picture : null,
        memory: {
          process: [...urls.keys()].indexOf(key),
          used: win.__heavyPages === true ? 2 : 0,
          room: 1,
        },
        canGoBack: false,
        canGoForward: false,
        passkeyAsks: 0,
      })
    }
  })
  const calls = () =>
    page.evaluate(() => (window as unknown as { __pageCalls: Call[] }).__pageCalls)
  const bar = page.locator(".project-browser:not([hidden]) .workspace-browser-toolbar")
  const row = (name: string) =>
    page.locator(".issues-side [data-space]").filter({ hasText: name })
  const newTab = async () => {
    await page.locator(".issues-side .issues-side-new").click()
    await page.locator(".project-new-tab-field input").waitFor()
  }

  await newTab()
  await page.locator(".project-new-tab-field input").fill("one.test/")
  await page.keyboard.press("Enter")
  await bar.getByText("Page at one.test").waitFor()
  const key = (await calls()).find((call) => call.kind === "show")?.key
  assert.ok(key, "the page opened")

  await newTab()
  await bar.waitFor({ state: "detached" })
  assert.equal(
    (await calls()).findLast((call) => call.key === key)?.placed,
    false,
    "the page is hidden behind the new tab",
  )
  await row("Page at one.test").click()
  await bar.getByText("Page at one.test").waitFor()
  await page.waitForFunction(
    (at) =>
      (window as unknown as { __pageCalls: Call[] }).__pageCalls.findLast(
        (call) => call.key === at,
      )?.placed === true,
    key,
  )
  assert.deepEqual(
    (await calls()).filter((call) => call.kind !== "place").map((call) => call.kind),
    ["show"],
    "coming back loads nothing",
  )

  await page.getByRole("button", { name: "Tasks", exact: true }).first().click()
  await bar.waitFor({ state: "detached" })
  await row("Page at one.test").click()
  await bar.getByText("Page at one.test").waitFor()
  assert.deepEqual(
    (await calls()).filter((call) => call.kind !== "place").map((call) => call.kind),
    ["show"],
    "coming back from Tasks loads nothing",
  )

  await newTab()
  await page.locator(".project-new-tab-field input").fill("two.test/")
  await page.keyboard.press("Enter")
  await bar.getByText("Page at two.test").waitFor()
  await page.evaluate(() => {
    ;(window as unknown as { __heavyPages: boolean }).__heavyPages = true
  })
  await page.getByRole("button", { name: "Tasks", exact: true }).first().click()
  await page.waitForFunction(
    (at) =>
      (window as unknown as { __pageCalls: Call[] }).__pageCalls.some(
        (call) => call.key === at && call.kind === "close",
      ),
    key,
  )
  await row("one.test").click()
  await page.locator('.project-browser:not([hidden]) [data-cover="left-page"]').waitFor()
  assert.equal(
    await bar.evaluate((element) => getComputedStyle(element).backgroundColor),
    "rgb(225, 82, 52)",
    "a page that was let go comes back in its own color, over its last picture",
  )
  assert.deepEqual(opened.errors(), [])
}

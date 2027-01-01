import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { reloadSettled } from "./pages/reload.ts"
import { commandKey } from "../src/command-key.ts"

export type Engine = "chromium" | "webkit"

const BROWSER = ".project-browser:not([hidden])"
export const BAR = `${BROWSER} .workspace-browser-toolbar`
const LONG = "A page with a very long title that never fits beside the buttons of its bar"

export async function openWindow(
  engine: Engine,
  { people }: CheckContext,
  earlier: readonly object[] = [],
) {
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  await page.evaluate(
    (kept) => {
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues")
      if (kept) window.localStorage.setItem("nessa.browser-bookmarks", kept)
    },
    earlier.length > 0 && JSON.stringify(earlier),
  )
  await loadAgain(page)
  return opened
}

export async function loadAgain(page: Page): Promise<void> {
  await reloadSettled(page)
  await page.evaluate((title) => {
    const urls = new Map<string, string>()
    const win = window as unknown as Record<string, unknown>
    win.__fakeBrowser = (key: string, action: { kind: string; url?: string }) => {
      if (action.kind === "show" || action.kind === "navigate")
        urls.set(key, action.url ?? "")
      if (action.kind !== "read") return Promise.resolve(null)
      return Promise.resolve({
        url: urls.get(key) ?? "",
        favicon: urls.get(key)?.startsWith("https://news.test/")
          ? "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
          : null,
        faviconSettled: true,
        title,
        color: null,
        audible: false,
        snapshot: null,
        canGoBack: false,
        canGoForward: false,
        passkeyAsks: 0,
      })
    }
  }, LONG)
}

export async function openPage(page: Page, address: string): Promise<void> {
  await page.locator(".issues-side .issues-side-new").click()
  await goTo(page, address)
}

export async function goTo(page: Page, address: string): Promise<void> {
  const field = page.locator(".project-new-tab-field input")
  await field.waitFor()
  await field.fill(address)
  await page.keyboard.press("Enter")
  await page.locator(BROWSER).getByText(LONG.slice(0, 20)).first().waitFor()
}

const seen = (page: Page) =>
  page.evaluate((bar) => {
    const root = document.querySelector(bar)
    const button = root?.querySelector<HTMLElement>(".browser-bookmark")
    const title = root?.querySelector(".browser-address-rest")
    const at = button?.getBoundingClientRect()
    return {
      left: at && at.width > 0 ? at.left : null,
      opacity: button ? Number(getComputedStyle(button).opacity) : -1,
      titleRight: title?.getBoundingClientRect().right ?? 0,
    }
  }, BAR)

const offButton = (page: Page) =>
  page.evaluate((bar) => {
    const card = document.querySelector<HTMLElement>(".bookmark-card")
    const button = document.querySelector(`${bar} .browser-bookmark`)
    if (!card || !button) return null
    const caret = parseFloat(getComputedStyle(card).getPropertyValue("--caret-x"))
    const at = button.getBoundingClientRect()
    return Math.abs(card.getBoundingClientRect().left + caret - at.left - at.width / 2)
  }, BAR)

export async function savedAndOpened(
  engine: Engine,
  context: CheckContext,
): Promise<void> {
  const { abort } = context
  const opened = await openWindow(engine, context)
  const { page } = opened
  await openPage(page, "one.test/start")
  const bar = page.locator(BAR)
  const away = () => page.mouse.move(700, 600)

  for (const width of [1400, 1100, 800, 640]) {
    await page.setViewportSize({ width, height: 800 })
    await away()
    const rest = await waitFor(
      () => seen(page),
      (each) => each.left === null || each.opacity === 0,
      abort,
      `the button to be unseen at rest at ${width}`,
    )
    await bar.hover({ position: { x: 100, y: 16 } })
    const over = await waitFor(
      () => seen(page),
      (each) => each.left === null || each.opacity === 1,
      abort,
      `the button to show under the pointer at ${width}`,
    )
    assert.equal(over.left, rest.left, `nothing moves on hover at ${width}`)
    if (over.left !== null)
      assert.ok(over.titleRight <= over.left, `the title ends before it at ${width}`)
    else {
      await bar.getByRole("button", { name: "More", exact: true }).click()
      await page.getByRole("menuitem", { name: "Bookmark this page" }).waitFor()
      await page.keyboard.press("Escape")
      await away()
      await page.locator(".workspace-browser-menu").waitFor({ state: "detached" })
      await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
    }
  }

  await page.setViewportSize({ width: 1400, height: 800 })
  await bar.getByRole("button", { name: /^Bookmark this page/ }).click()
  const card = page.getByRole("dialog", { name: "Bookmark added" })
  const name = card.getByLabel("Name")
  await waitFor(
    () => name.evaluate((field) => field === document.activeElement),
    (focused) => focused,
    abort,
    "the name to have the caret",
  )
  const edges = await card
    .locator(".bookmark-card-fields > :is(input, button)")
    .evaluateAll((fields) =>
      fields.map((field) => {
        const at = field.getBoundingClientRect()
        const { paddingLeft, borderLeftWidth } = getComputedStyle(field)
        return [at.left, at.right, at.height, paddingLeft, borderLeftWidth]
      }),
    )
  assert.equal(edges.length, 2)
  assert.deepEqual(edges[0], edges[1], "name and folder line up")
  for (const width of [900, 1400]) {
    await page.setViewportSize({ width, height: 800 })
    await waitFor(
      () => offButton(page),
      (off) => off !== null && off < 1,
      AbortSignal.any([abort, AbortSignal.timeout(3_000)]),
      `the card to point at its button at ${width}`,
    )
  }
  await name.fill("First")
  await card.getByRole("button", { name: /^Folder/ }).click()
  const added = page.getByRole("menuitem", { name: "New folder…" })
  await added.click()
  await card.getByPlaceholder("Folder name").fill("Reading")
  await page.keyboard.press("Enter")
  await card.waitFor({ state: "detached" })
  await away()
  await waitFor(
    () => seen(page),
    (each) => each.opacity === 1,
    abort,
    "a saved page to keep its mark",
  )
  await page.keyboard.press(`${await commandKey(page)}+Shift+KeyB`)
  const edit = page.getByRole("dialog", { name: "Edit bookmark" })
  await edit.waitFor()
  assert.equal(await edit.getByLabel("Name").inputValue(), "First")
  await edit.getByLabel("Name").fill("Dropped")
  await page.keyboard.press("Escape")
  await edit.waitFor({ state: "detached" })

  await openPage(page, "two.test/")
  await bar.hover({ position: { x: 100, y: 16 } })
  await bar.getByRole("button", { name: "More", exact: true }).click()
  await page.getByRole("menuitem", { name: "Bookmarks", exact: true }).hover()
  const saved = page.locator(".workspace-browser-bookmarks")
  await saved.waitFor()
  assert.deepEqual(await saved.locator('[role="menuitem"]').allTextContents(), [
    "Show all bookmarks",
    "First",
  ])
  assert.match((await saved.textContent()) ?? "", /Reading.*First/)
  await saved.getByRole("menuitem", { name: "First" }).click()
  await page.locator(`${BAR} [data-url="https://one.test/start"]`).waitFor()
  assert.deepEqual(opened.errors(), [])
}

export async function pageRowCard(engine: Engine, context: CheckContext): Promise<void> {
  const opened = await openWindow(engine, context)
  const { page } = opened
  await openPage(page, "one.test/")
  await openPage(page, "two.test/")
  const rows = page.locator(".issues-side [data-space]")
  assert.equal(await rows.count(), 2)
  const shown = await page.evaluate(() => {
    const win = window as unknown as { __cards: [string, number][] }
    win.__cards = []
    const note = () => {
      const host =
        document.querySelector(".page-row-card .project-tab-card-host")?.textContent ?? ""
      if (win.__cards.at(-1)?.[0] !== host)
        win.__cards.push([host, Number(document.timeline.currentTime)])
    }
    new MutationObserver(note).observe(document.body, { childList: true, subtree: true })
    for (const row of Array.from(document.querySelectorAll(".issues-side [data-space]")))
      row.addEventListener("pointerenter", () =>
        win.__cards.push([
          `over ${row.getAttribute("data-space")}`,
          Number(document.timeline.currentTime),
        ]),
      )
    return Array.from(document.querySelectorAll(".issues-side [data-space]")).map((row) =>
      row.getAttribute("data-space"),
    )
  })
  const card = page.locator(".page-row-card")
  const log = () =>
    page.evaluate(() => (window as unknown as { __cards: [string, number][] }).__cards)
  const at = async (what: string) => {
    const found = (await log()).findLast(([each]) => each === what)
    assert.ok(found, `${what} was seen`)
    return found[1]
  }
  await rows.nth(0).hover()
  await card.getByText("one.test").waitFor()
  const first = (await at("one.test")) - (await at(`over ${shown[0]}`))
  assert.ok(first >= 1_490, `the first card waits: ${first}`)
  await rows.nth(1).hover()
  await card.getByText("two.test").waitFor()
  const next = (await at("two.test")) - (await at(`over ${shown[1]}`))
  assert.ok(next < 500, `the next comes at once: ${next}`)

  await card.hover()
  await page.waitForTimeout(600)
  assert.equal(await card.count(), 1, "the card stays under the pointer")
  await card.getByRole("button", { name: /^Bookmark this page/ }).click()
  const bookmark = page.getByRole("dialog", { name: "Bookmark added" })
  await bookmark.waitFor()
  await page.mouse.move(1200, 750)
  await page.waitForTimeout(600)
  assert.equal(await card.count(), 1, "it stays with its bookmark card")
  await bookmark.getByRole("button", { name: "Done" }).click()
  await page.mouse.move(1200, 750)
  await card.waitFor({ state: "detached" })
  assert.deepEqual(opened.errors(), [])
}

import assert from "node:assert/strict"
import type { Page } from "playwright"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_HOST_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  openBrowserAddress,
  openProject,
  openProjectTab,
  waitForFront,
} from "../window/projects.ts"

type FakeLog = {
  actions: Array<{ kind: string; factor?: number }>
  everyday: Array<{ kind: string; query?: string; id?: string }>
}

async function installFakes(page: Page): Promise<void> {
  await page.evaluate(() => {
    const now = Date.now()
    let visits = [
      {
        id: "v3",
        url: "https://beta.test/report",
        title: "Beta report",
        at: now - 60_000,
      },
      { id: "v2", url: "https://alpha.test/", title: "Alpha home", at: now - 120_000 },
      { id: "v1", url: "https://gamma.test/", title: "Gamma", at: now - 86_400_000 * 3 },
    ]
    const log = { actions: [], everyday: [] } as {
      actions: Array<{ kind: string; factor?: number }>
      everyday: Array<{ kind: string; query?: string; id?: string }>
    }
    const pages = new Map<string, string>()
    const win = window as unknown as Record<string, unknown>
    win.__fakeLog = log
    win.__fakeBrowser = (
      key: string,
      action: { kind: string; url?: string; factor?: number },
    ) => {
      log.actions.push({ kind: action.kind, factor: action.factor })
      if (action.url) pages.set(key, action.url)
      if (action.kind === "close") return Promise.resolve(null)
      if (action.kind === "place" || action.kind === "zoom" || action.kind === "print")
        return Promise.resolve(null)
      const url = pages.get(key) ?? ""
      return Promise.resolve({
        url,
        favicon: null,
        faviconSettled: true,
        title: url ? `Page at ${new URL(url).hostname}` : null,
        audible: false,
        snapshot: null,
        canGoBack: false,
        canGoForward: false,
      })
    }
    win.__fakeBrowserEveryday = (query: {
      kind: string
      query?: string
      id?: string
    }) => {
      log.everyday.push({ kind: query.kind, query: query.query, id: query.id })
      switch (query.kind) {
        case "downloads":
          return Promise.resolve({ kind: "downloads", rows: [] })
        case "historyList": {
          const words = (query.query ?? "").trim().toLowerCase()
          const rows = visits.filter(
            (each) => !words || `${each.title} ${each.url}`.toLowerCase().includes(words),
          )
          return Promise.resolve({ kind: "visits", rows, more: false })
        }
        case "forgetVisit":
          visits = visits.filter((each) => each.id !== query.id)
          return Promise.resolve({ kind: "done" })
        case "clearHistory":
          visits = []
          return Promise.resolve({ kind: "done" })
        default:
          return Promise.resolve(null)
      }
    }
  })
}

function fakeLog(page: Page): Promise<FakeLog> {
  return page.evaluate(() => (window as unknown as { __fakeLog: FakeLog }).__fakeLog)
}

async function openMore(page: Page): Promise<void> {
  await page.locator(".workspace-browser:not([hidden]) .workspace-browser-more").click()
  await page.locator("[data-browser-menu]").waitFor({ timeout: 3_000 })
}

async function rowTitles(page: Page): Promise<string[]> {
  return page.locator(".project-history-row .desktop-list-row-label").allTextContents()
}

export default story(
  {
    rule: "BROWSER-036",
    scenario: "more-menu-history-and-clear",
    needs: WITH_HOST_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await client.channels.list()
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people, { host: "desktop" })
    const page = window.page
    await openProject(page, name)
    await openProjectTab(page, "Browser")
    await installFakes(page)
    await openBrowserAddress(page, "alpha.test", abort)

    // The toolbar ends in More, and More holds a browser's own options.
    await openMore(page)
    const items = await page
      .locator("[data-browser-menu] [role='menuitem']")
      .allTextContents()
    assert.deepEqual(
      items.map((each) => each.trim()),
      [
        "Print…",
        "Downloads",
        "History",
        "Clear browsing data…",
        "Open in default browser",
        "Browser settings",
      ],
    )
    await page.getByRole("button", { name: "Zoom in" }).click()
    await waitFor(
      () => page.locator(".workspace-browser-menu-zoom-value").textContent(),
      (text) => text === "110%",
      abort,
      "the zoom to read 110%",
    )
    assert.ok(
      (await fakeLog(page)).actions.some(
        (each) => each.kind === "zoom" && each.factor === 1.1,
      ),
    )
    await page.keyboard.press("Escape")

    // Downloads is a large sheet, also when nothing was saved yet (BROWSER-037).
    await page
      .locator(".workspace-browser:not([hidden])")
      .getByRole("button", { name: "Downloads" })
      .click()
    const sheet = page.getByRole("dialog", { name: "Downloads" })
    await sheet.waitFor({ timeout: 3_000 })
    await sheet.getByText("No downloads yet").waitFor({ timeout: 3_000 })
    const box = await sheet.boundingBox()
    assert.ok(
      box && box.width >= 560 && box.height >= 320,
      `sheet is ${JSON.stringify(box)}`,
    )
    await page.keyboard.press("Escape")
    await sheet.waitFor({ state: "detached", timeout: 3_000 })

    // History opens as a tab: by day, searchable, one visit removable (BROWSER-038).
    await openMore(page)
    await page.getByRole("menuitem", { name: "History" }).click()
    await waitForFront(page, (at) => at === "history", abort)
    await page.getByRole("heading", { name: "History" }).waitFor({ timeout: 3_000 })
    await waitFor(
      () => page.locator(".project-history-item").count(),
      (n) => n === 3,
      abort,
      "3 visits",
    )
    assert.deepEqual(
      await page
        .locator(".project-history section[data-day]")
        .evaluateAll((all) => all.map((each) => each.getAttribute("aria-label")))
        .then((labels) => labels[0]),
      "Today",
    )
    await page.getByRole("searchbox", { name: "Search history" }).fill("beta")
    await waitFor(
      () => page.locator(".project-history-item").count(),
      (n) => n === 1,
      abort,
      "1 match",
    )
    await page.getByRole("searchbox", { name: "Search history" }).fill("")
    await waitFor(
      () => page.locator(".project-history-item").count(),
      (n) => n === 3,
      abort,
      "3 again",
    )
    await page.locator(".project-history-item[data-visit='v2']").hover()
    await page.getByRole("button", { name: "Remove Alpha home from history" }).click()
    await waitFor(
      () => page.locator(".project-history-item").count(),
      (n) => n === 2,
      abort,
      "2 left",
    )
    assert.ok(
      (await fakeLog(page)).everyday.some(
        (each) => each.kind === "forgetVisit" && each.id === "v2",
      ),
    )
    assert.ok(!(await rowTitles(page)).includes("Alpha home"))

    // A row opens its page in a new browser tab; History comes back as the same tab.
    await page
      .locator(".project-history-item[data-visit='v3'] .project-history-row")
      .click()
    await waitForFront(page, (at) => at?.startsWith("web:") ?? false, abort)
    await openMore(page)
    await page.getByRole("menuitem", { name: "History" }).click()
    await waitForFront(page, (at) => at === "history", abort)
    await waitFor(
      () => page.locator(".project-history-item").count(),
      (n) => n === 2,
      abort,
      "2 kept",
    )

    // Clear browsing data, with history checked, clears the list (BROWSER-039).
    await page.getByRole("button", { name: "Clear browsing data…" }).click()
    const clear = page.getByRole("dialog", { name: "Clear browsing data" })
    await clear.waitFor({ timeout: 3_000 })
    await clear.getByRole("button", { name: "Clear" }).click()
    await clear.waitFor({ state: "detached", timeout: 3_000 })
    await page.getByText("No history yet").waitFor({ timeout: 3_000 })
    assert.ok((await fakeLog(page)).everyday.some((each) => each.kind === "clearHistory"))

    // Browser settings is the app's own Settings › Browser, and ⌘, goes back
    // to where it was opened from (SETPAGE-002).
    await page.getByRole("tab", { name: /Page at beta\.test/ }).click()
    const web = await waitForFront(page, (at) => at?.startsWith("web:") ?? false, abort)
    await openMore(page)
    await page.getByRole("menuitem", { name: "Browser settings" }).click()
    await waitFor(
      () => page.locator("#settings-heading").textContent(),
      (text) => text?.trim() === "Browser",
      abort,
      "Settings to open on Browser",
    )
    await page.keyboard.press("ControlOrMeta+Comma")
    await waitFor(
      () => page.locator("#settings-panel").count(),
      (n) => n === 0,
      abort,
      "Settings to close",
    )
    await waitForFront(page, (at) => at === web, abort)
    assert.deepEqual(window.errors(), [])
  },
)

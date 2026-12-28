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
import { everyProject } from "../../src/client-steps.ts"

type FakeLog = {
  actions: Array<{ kind: string; factor?: number }>
  everyday: Array<{ kind: string; query?: string; id?: string }>
}

async function installFakes(page: Page): Promise<void> {
  await page.evaluate(() => {
    const now = Date.UTC(2026, 0, 15, 12)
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
    const changed = () =>
      setTimeout(
        () =>
          (
            window as unknown as {
              __fakeHostEmit: (event: string, payload: unknown) => void
            }
          ).__fakeHostEmit("nessa://browser-history", null),
        0,
      )
    const canvas = document.createElement("canvas")
    canvas.width = 960
    canvas.height = 600
    const pen = canvas.getContext("2d")
    if (pen) {
      pen.fillStyle = "#f4f6fb"
      pen.fillRect(0, 0, 960, 600)
    }
    const picture = canvas.toDataURL("image/png")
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
        snapshot: action.kind === "snapshot" ? picture : null,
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
          changed()
          return Promise.resolve({ kind: "ok" })
        case "clearHistory":
          visits = []
          changed()
          return Promise.resolve({ kind: "ok" })
        default:
          return Promise.resolve(null)
      }
    }
  })
}

function fakeLog(page: Page): Promise<FakeLog> {
  return page.evaluate(() => (window as unknown as { __fakeLog: FakeLog }).__fakeLog)
}

function logShows(
  page: Page,
  sent: (log: FakeLog) => boolean,
  what: string,
  abort: AbortSignal,
): Promise<FakeLog> {
  return waitFor(
    () => fakeLog(page),
    sent,
    AbortSignal.any([abort, AbortSignal.timeout(3_000)]),
    what,
  )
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
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.projectId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people, { host: "desktop" })
    const page = window.page
    await openProject(page, name)
    await openProjectTab(page, "Browser")
    await installFakes(page)
    await openBrowserAddress(page, "alpha.test", abort)

    await openMore(page)
    const items = await page
      .locator("[data-browser-menu] [role='menuitem']")
      .allTextContents()
    assert.deepEqual(
      items
        .map((each) => each.trim().replace(/^(Bookmark this page).*$/, "$1"))
        .filter((each) => each !== "Share…"),
      [
        "Reload",
        "Forward",
        "Bookmark this page",
        "Copy link",
        "Print…",
        "Downloads",
        "Private browsing",
        "Bookmarks",
        "History",
        "Clear browsing data…",
        "Open in default browser",
        "Browser settings…",
      ],
    )
    await page.getByRole("button", { name: "Zoom in" }).click()
    await waitFor(
      () => page.locator(".workspace-browser-menu-zoom-value").textContent(),
      (text) => text === "110%",
      abort,
      "the zoom to read 110%",
    )
    await waitFor(
      () => fakeLog(page),
      (log) => log.actions.some((each) => each.kind === "zoom" && each.factor === 1.1),
      AbortSignal.any([abort, AbortSignal.timeout(3_000)]),
      "the page to be zoomed to 110%",
    )
    await page.keyboard.press("Escape")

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
    assert.equal(await page.locator(".project-history section[data-day]").count(), 2)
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
    await logShows(
      page,
      (log) =>
        log.everyday.some((each) => each.kind === "forgetVisit" && each.id === "v2"),
      "the app to send everyday",
      abort,
    )
    assert.ok(!(await rowTitles(page)).includes("Alpha home"))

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

    await page.getByRole("button", { name: "Clear browsing data…" }).click()
    const clear = page.getByRole("dialog", { name: "Clear browsing data" })
    await clear.waitFor({ timeout: 3_000 })
    await clear.getByRole("button", { name: "Clear" }).click()
    await clear.waitFor({ state: "detached", timeout: 3_000 })
    await page.getByText("No history yet").waitFor({ timeout: 3_000 })
    await logShows(
      page,
      (log) => log.everyday.some((each) => each.kind === "clearHistory"),
      "the app to send everyday",
      abort,
    )

    await page.getByRole("tab", { name: /Page at beta\.test/ }).click()
    const web = await waitForFront(page, (at) => at?.startsWith("web:") ?? false, abort)
    await openMore(page)
    await page.getByRole("menuitem", { name: "Browser settings" }).click()
    await waitFor(
      () => page.locator("#settings-heading").textContent(),
      (text) => text?.trim() === "Browser",
      AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
      "Settings to open on Browser",
    )
    await page.keyboard.press("ControlOrMeta+Comma")
    await waitFor(
      () => page.locator("#settings-panel").count(),
      (n) => n === 0,
      AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
      "Settings to close",
    )
    await waitForFront(page, (at) => at === web, abort)
    assert.deepEqual(window.errors(), [])
  },
)

import assert from "node:assert/strict"
import type { Page, Route } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { commandKey } from "../src/command-key.ts"

const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PANEL = "#workspace-panel"
const LOADING_PANEL = '[role="tabpanel"][aria-busy="true"]'
const LOAD_FAILED = '[data-surface-load="failed"]'
const SWITCHER_FIELD = '[role="dialog"] input'
const APP_VIEW = "[data-app-view]"
const APP_WAITING = ".widget-waiting"

type Engine = "chromium" | "webkit"

type HeldChunk = {
  readonly requests: () => number
  release(how: "continue" | "abort"): Promise<void>
  pass(): void
}

async function holdChunk(page: Page, chunk: RegExp): Promise<HeldChunk> {
  const held: Route[] = []
  let passing = false
  let asked = 0
  await page.route(chunk, (route) => {
    asked += 1
    if (passing) return route.continue()
    held.push(route)
  })
  return {
    requests: () => asked,
    async release(how) {
      const routes = held.splice(0)
      await Promise.all(
        routes.map((route) =>
          how === "abort" ? route.abort("failed") : route.continue(),
        ),
      )
    },
    pass() {
      passing = true
    },
  }
}

async function visibleCount(page: Page, selector: string): Promise<number> {
  return page
    .locator(selector)
    .evaluateAll(
      (elements) =>
        elements.filter((element) => (element as HTMLElement).checkVisibility()).length,
    )
}

function unexpected(errors: readonly string[], chunk: RegExp, surface: string): string[] {
  return errors.filter(
    (error) =>
      !(chunk.test(error) && error.startsWith("Failed to load resource")) &&
      !error.includes(`${surface} did not load`) &&
      !error.includes("dynamically imported module") &&
      !error.includes("Importing a module script failed"),
  )
}

const BROWSER_CHUNK = /\/assets\/browser-view-[^/]*\.js\b/

export async function browserTabColdLoad(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  await page.waitForLoadState("networkidle")
  const chunk = await holdChunk(page, BROWSER_CHUNK)
  await page.reload()
  await waitFor(
    () => page.locator(FOCUSED_PANE).count(),
    (count) => count === 1,
    abort,
    `${engine}: workspace to mount after reload`,
  )
  await waitFor(
    async () => chunk.requests(),
    (requests) => requests >= 1,
    abort,
    `${engine}: the window to ask for the browser view while idle`,
  )

  const panel = page.locator(PANEL)
  const field = panel.locator('[aria-label="Web address"]')
  const openBrowserTab = async () => {
    await page
      .locator(FOCUSED_PANE)
      .getByRole("button", { name: "Pane actions", exact: true })
      .click()
    await page.getByRole("menuitem", { name: "Open browser tab" }).click()
  }

  await openBrowserTab()
  await waitFor(
    () => visibleCount(page, `${PANEL} ${LOADING_PANEL}`),
    (count) => count === 1,
    abort,
    `${engine}: the first browser tab to show its loading panel`,
  )
  const firstTab = panel.getByRole("tab", {
    name: "Browser",
    selected: true,
    exact: true,
  })
  const firstControls = await firstTab.getAttribute("aria-controls")
  const loadingId = await panel.locator(LOADING_PANEL).first().getAttribute("id")
  if (firstControls)
    assert.equal(loadingId, firstControls, "the loading panel is the tab's panel")
  assert.equal(
    await field.count(),
    0,
    `${engine}: no address field before the view loads`,
  )

  await openBrowserTab()
  await waitFor(
    () => panel.locator(LOADING_PANEL).count(),
    (count) => count === 2,
    abort,
    `${engine}: the second browser tab to wait for the view too`,
  )
  assert.equal(
    await visibleCount(page, `${PANEL} ${LOADING_PANEL}`),
    1,
    `${engine}: only the front browser tab shows a loading panel`,
  )

  await chunk.release("abort")
  await waitFor(
    () => panel.locator(LOAD_FAILED).count(),
    (count) => count === 2,
    abort,
    `${engine}: both browser tabs to learn the view did not load`,
  )
  assert.equal(
    await visibleCount(page, `${PANEL} ${LOAD_FAILED}`),
    1,
    `${engine}: only the front browser tab shows the failure`,
  )

  const tabs = panel.getByRole("tab", { name: "Browser", exact: true })
  await tabs.first().click()
  await waitFor(
    () => visibleCount(page, `${PANEL} ${LOAD_FAILED}`),
    (count) => count === 1,
    abort,
    `${engine}: the other browser tab to show its own failure when brought to front`,
  )
  assert.equal(
    await panel.locator(LOAD_FAILED).count(),
    2,
    `${engine}: each browser tab keeps its own failure`,
  )

  chunk.pass()
  const askedBefore = chunk.requests()
  const reloaded = page.waitForEvent("load")
  await panel
    .locator(LOAD_FAILED)
    .filter({ visible: true })
    .getByRole("button", { name: "Try again" })
    .click()
  await reloaded
  await waitFor(
    () => page.locator(FOCUSED_PANE).count(),
    (count) => count === 1,
    abort,
    `${engine}: Try again to bring up a fresh window`,
  )
  await openBrowserTab()
  await waitFor(
    async () => ({
      field: await field.count(),
      loading: await panel.locator(LOADING_PANEL).count(),
      failed: await panel.locator(LOAD_FAILED).count(),
      askedSince: chunk.requests() - askedBefore,
      errors: opened.errors().slice(-3),
    }),
    (seen) => seen.field === 1,
    abort,
    `${engine}: the browser view to load in the fresh window`,
  )
  assert.equal(
    await panel.locator(LOAD_FAILED).count(),
    0,
    `${engine}: no failure is left after the fresh window loads the view`,
  )

  assert.deepEqual(unexpected(opened.errors(), BROWSER_CHUNK, "Browser"), [])
}

const APP_CHUNK = /\/assets\/app-view-[^/]*\.js\b/

export async function appViewColdLoad(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const baseWindow = await people.owner.window(engine, { host: "desktop" })
  const sampleUrl = new URL("/desktop.html", baseWindow.page.url()).href
  const page = await baseWindow.page.context().newPage()
  const errors: string[] = []
  page.on("pageerror", (error) => errors.push(error.message))
  page.on("console", (message) => {
    if (message.type() !== "error" || message.text().includes("favicon")) return
    const url = message.location().url
    errors.push(url ? `${message.text()} (${url})` : message.text())
  })
  try {
    const chunk = await holdChunk(page, APP_CHUNK)
    await page.setViewportSize({ width: 1280, height: 860 })
    await page.goto(sampleUrl)
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count >= 1,
      abort,
      `${engine}: sample workspace to mount`,
    )
    const openApp = async () => {
      await page.keyboard.press(`${await commandKey(page)}+k`)
      await waitFor(
        () => page.locator(SWITCHER_FIELD).isVisible(),
        (visible) => visible,
        abort,
        `${engine}: quick switcher to open`,
      )
      await page.keyboard.type("An MCP App, in its sandbox")
      await page.keyboard.press("Enter")
    }
    await openApp()
    await waitFor(
      () => visibleCount(page, APP_WAITING),
      (count) => count >= 1,
      abort,
      `${engine}: the app's name to show while its view loads`,
    )
    assert.equal(await page.locator(APP_VIEW).count(), 0, `${engine}: no app view yet`)

    await chunk.release("abort")
    await waitFor(
      () => visibleCount(page, LOAD_FAILED),
      (count) => count >= 1,
      abort,
      `${engine}: the app place to say its view did not load`,
    )

    chunk.pass()
    const askedBefore = chunk.requests()
    const reloaded = page.waitForEvent("load")
    await page
      .locator(LOAD_FAILED)
      .filter({ visible: true })
      .first()
      .getByRole("button", { name: "Try again" })
      .click()
    await reloaded
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count >= 1,
      abort,
      `${engine}: Try again to bring up a fresh window`,
    )
    await openApp()
    await waitFor(
      async () => ({
        view: await page.locator(APP_VIEW).count(),
        waiting: await page.locator(APP_WAITING).count(),
        failed: await page.locator(LOAD_FAILED).count(),
        askedSince: chunk.requests() - askedBefore,
        errors: errors.slice(-3),
      }),
      (seen) => seen.view >= 1,
      abort,
      `${engine}: the app view to load in the fresh window`,
    )
    await waitFor(
      () => page.locator(LOAD_FAILED).count(),
      (count) => count === 0,
      abort,
      `${engine}: every app place to load once the view arrives`,
    )
    assert.deepEqual(unexpected(errors, APP_CHUNK, "App"), [])
  } finally {
    await page.close()
  }
  assert.deepEqual(baseWindow.errors(), [])
}

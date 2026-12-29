import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const WORKSPACE = "[data-workspace]"
const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const SWITCHER_FIELD = '[role="dialog"] input'
const SAMPLE_CARD = "[data-sample-card]"
const PANEL = "#workspace-panel"
const PANEL_WIDGET = "[data-panel-widget]"
const PANEL_WIDGET_HEAD = ".workspace-panel-widget-head"
const WIDGET_BODY = "[data-widget-body]"
const WIDGET_WINDOW = "[data-widget-window]"
const WIDGET_TAB = '.workspace-panel-tabs [role="tab"]'
const WIDGET_TRAIL = '[data-slot="breadcrumb"]'
const SAMPLE_STEP = "[data-sample-step]"
const SAMPLE_DETAIL = "[data-sample-detail]"
const CHAT_PANEL_TABS = ".workspace-panel-tabs"

async function openSampleWidgetPage(
  basePage: Page,
  abort: AbortSignal,
): Promise<{
  readonly page: Page
  readonly pageErrors: string[]
  readonly consoleErrors: string[]
  readonly close: () => Promise<void>
}> {
  const sampleUrl = new URL("/desktop.html", basePage.url()).href
  const page = await basePage.context().newPage()
  const pageErrors: string[] = []
  const consoleErrors: string[] = []
  page.on("pageerror", (error) => pageErrors.push(error.message))
  page.on("console", (msg) => {
    if (msg.type() === "error" && !msg.text().includes("favicon"))
      consoleErrors.push(msg.text())
  })
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(sampleUrl)
  await waitFor(
    () => page.locator(PANE).count(),
    (count) => count >= 1,
    abort,
    "sample workspace panes to mount",
  )
  await page.keyboard.press("ControlOrMeta+k")
  await waitFor(
    () => page.locator(SWITCHER_FIELD).isVisible(),
    (visible) => visible,
    abort,
    "quick switcher field to open",
  )
  await page.keyboard.type("Widget hosts, every state")
  await waitFor(
    () =>
      page
        .getByRole("option", { selected: true })
        .filter({ hasText: "Widget hosts, every state", hasNotText: "new chat" })
        .count(),
    (count) => count === 1,
    abort,
    "the sample chat to be the switcher's first answer",
  )
  await page.keyboard.press("Enter")
  await waitFor(
    () => page.locator(SAMPLE_CARD).count(),
    (count) => count > 0,
    abort,
    "sample widget trail card to render",
  )
  return {
    page,
    pageErrors,
    consoleErrors,
    close: async () => {
      await page.close()
    },
  }
}

async function caretLocation(page: Page): Promise<string> {
  return page.evaluate(
    ([body, panel, win, focused]) => {
      const active = document.activeElement
      if (!active || active === document.body) return "page"
      if (active.matches(body)) {
        if (active.closest(win)) return "window body"
        if (active.closest(panel)) return "panel body"
        return "other body"
      }
      if (active.matches("[data-composer-field]") && active.closest(focused))
        return "focused composer"
      return active.tagName
    },
    [WIDGET_BODY, PANEL_WIDGET, WIDGET_WINDOW, FOCUSED_PANE],
  )
}

async function paneKeys(page: Page): Promise<string[]> {
  return page
    .locator(PANE)
    .evaluateAll((els) => els.map((el) => el.getAttribute("data-pane-key") ?? ""))
}

export default story(
  {
    rule: "WIDGET-001",
    scenario: "widget-card-panel-window-escape-and-focus",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const sample = await openSampleWidgetPage(baseWindow.page, abort)

    try {
      const { page } = sample
      const panesBefore = await paneKeys(page)

      await page
        .locator(SAMPLE_CARD)
        .first()
        .getByRole("button", { name: "Open", exact: true })
        .click()
      await waitFor(
        () => page.locator(`${PANEL_WIDGET} ${WIDGET_BODY}`).count(),
        (count) => count === 1,
        abort,
        "sample widget tab to open in right panel",
      )
      assert.deepEqual(await paneKeys(page), panesBefore)
      assert.equal(await page.locator(WIDGET_TAB).count(), 1)
      await waitFor(
        () => caretLocation(page),
        (where) => where === "panel body",
        abort,
        "focus to move into panel widget body",
      )

      const panelTrail = await page
        .locator(`${PANEL_WIDGET} ${WIDGET_TRAIL}`)
        .first()
        .innerText()
      assert.ok(!panelTrail.includes("Widget hosts, every state"))

      await page.locator(`${PANEL_WIDGET} ${SAMPLE_STEP}`).first().click()
      await waitFor(
        () => page.locator(`${PANEL_WIDGET} ${SAMPLE_DETAIL}`).count(),
        (count) => count === 1,
        abort,
        "panel widget detail to open",
      )
      await page.keyboard.press("Escape")
      await waitFor(
        () => page.locator(`${PANEL_WIDGET} ${SAMPLE_DETAIL}`).count(),
        (count) => count === 0,
        abort,
        "Escape to close panel widget detail",
      )
      assert.equal(await page.locator(PANEL_WIDGET).count(), 1)

      await page
        .locator(PANEL_WIDGET_HEAD)
        .first()
        .getByRole("button", { name: "Open in window", exact: false })
        .click()
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "widget",
        abort,
        "Open in window to show widget over panes",
      )
      await waitFor(
        () => page.locator(WIDGET_WINDOW).count(),
        (count) => count === 1,
        abort,
        "widget window to mount",
      )
      await waitFor(
        () => caretLocation(page),
        (where) => where === "window body",
        abort,
        "focus to move into widget window body",
      )

      await page.locator(`${WIDGET_WINDOW} ${SAMPLE_STEP}`).first().click()
      await waitFor(
        () => page.locator(`${WIDGET_WINDOW} ${SAMPLE_DETAIL}`).count(),
        (count) => count === 1,
        abort,
        "widget window detail to open",
      )
      await page.keyboard.press("Escape")
      await waitFor(
        () => page.locator(`${WIDGET_WINDOW} ${SAMPLE_DETAIL}`).count(),
        (count) => count === 0,
        abort,
        "first Escape to close widget window detail",
      )
      assert.equal(await page.locator(WORKSPACE).getAttribute("data-content"), "widget")

      await page.keyboard.press("Escape")
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "panes",
        abort,
        "second Escape to return from widget window to panes",
      )
      assert.deepEqual(await paneKeys(page), panesBefore)
      await waitFor(
        () => caretLocation(page),
        (where) => where === "focused composer",
        abort,
        "focus to return to focused composer after closing widget window",
      )

      await page
        .locator(PANEL_WIDGET_HEAD)
        .first()
        .getByRole("button", { name: "Open in window", exact: false })
        .click()
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "widget",
        abort,
        "widget window to reopen before Cmd/Ctrl+W check",
      )
      await page.keyboard.press("ControlOrMeta+w")
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "panes",
        abort,
        "Cmd/Ctrl+W over widget window to return to panes without closing a pane",
      )
      assert.deepEqual(await paneKeys(page), panesBefore)

      await page
        .locator(PANEL_WIDGET_HEAD)
        .first()
        .getByRole("button", { name: "Open in window", exact: false })
        .click()
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "widget",
        abort,
        "widget window to reopen before overview shortcut",
      )
      await page.keyboard.press("ControlOrMeta+Shift+a")
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "agents",
        abort,
        "Shift+Cmd/Ctrl+A from widget window to open Agents overview",
      )
      await page.keyboard.press("Escape")
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "panes",
        abort,
        "Escape from Agents overview to return to panes",
      )

      await page.locator(`${PANEL} ${CHAT_PANEL_TABS} [title^="Close "]`).first().click()
      await waitFor(
        () => page.locator(PANEL_WIDGET).count(),
        (count) => count === 0,
        abort,
        "closing last panel tab to clear panel widget",
      )
      await waitFor(
        () => caretLocation(page),
        (where) => where === "focused composer",
        abort,
        "closing last panel tab to return focus to composer",
      )

      assert.deepEqual(sample.pageErrors, [])
      assert.deepEqual(sample.consoleErrors, [])
    } finally {
      await sample.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

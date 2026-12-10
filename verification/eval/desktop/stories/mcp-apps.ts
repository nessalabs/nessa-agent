import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const PANE = "[data-pane-key]"
const SWITCHER_FIELD = '[role="dialog"] input'
const APP_VIEW = "[data-app-view]"
const APP_FRAME = "[data-app-frame]"
const APP_NOTICE =
  '[data-app-view] .widget-app-notice[role="status"], [data-app-view] .widget-line-inline, [data-app-view] .widget-line'

export default story(
  {
    rule: "MCPHOST-001",
    scenario: "mcp-app-sandbox-view-and-origin-isolation",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const sampleUrl = new URL("/desktop.html", baseWindow.page.url()).href
    const hostOrigin = new URL(sampleUrl).origin
    const page = await baseWindow.page.context().newPage()
    const pageErrors: string[] = []
    const consoleErrors: string[] = []
    page.on("pageerror", (error) => pageErrors.push(error.message))
    page.on("console", (msg) => {
      if (msg.type() === "error" && !msg.text().includes("favicon"))
        consoleErrors.push(msg.text())
    })

    try {
      await page.setViewportSize({ width: 1280, height: 860 })
      await page.goto(sampleUrl)
      await waitFor(
        () => page.locator(PANE).count(),
        (count) => count >= 1,
        abort,
        "sample workspace to mount for MCP App sandbox check",
      )
      await page.keyboard.press("ControlOrMeta+k")
      await waitFor(
        () => page.locator(SWITCHER_FIELD).isVisible(),
        (visible) => visible,
        abort,
        "quick switcher to open",
      )
      await page.keyboard.type("An MCP App, in its sandbox")
      await page.keyboard.press("Enter")
      await waitFor(
        () => page.locator(APP_VIEW).count(),
        (count) => count >= 1,
        abort,
        "MCP App view to render in the sandbox session",
      )

      const state = await page.evaluate(
        ([viewSel, frameSel, noticeSel]) => {
          const views = Array.from(document.querySelectorAll(viewSel)).map((el) => ({
            lifecycle: el.getAttribute("data-app-view"),
            place: el.getAttribute("data-place"),
          }))
          const frames = Array.from(document.querySelectorAll(frameSel)).map(
            (frame) => frame.getAttribute("src") ?? "",
          )
          const notices = Array.from(document.querySelectorAll(noticeSel)).map((el) =>
            (el.textContent ?? "").trim(),
          )
          return { views, frames, notices }
        },
        [APP_VIEW, APP_FRAME, APP_NOTICE],
      )

      assert.ok(state.views.length >= 1, "at least one MCP App view must mount")
      if (state.frames.length > 0) {
        for (const src of state.frames) {
          assert.ok(src.length > 0, "mounted MCP App frame must have a non-empty src")
          assert.notEqual(
            new URL(src, hostOrigin).origin,
            hostOrigin,
            `MCP App sandbox frame must not share host origin: ${src}`,
          )
        }
      } else {
        assert.ok(
          state.notices.length >= 1 && state.notices.some((text) => text.length > 0),
          `when no sandbox frame mounts, MCP App view must surface a status notice: ${JSON.stringify(state)}`,
        )
      }

      assert.deepEqual(pageErrors, [])
      assert.deepEqual(consoleErrors, [])
    } finally {
      await page.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

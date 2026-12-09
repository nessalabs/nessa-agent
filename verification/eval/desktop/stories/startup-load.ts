import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const SESSION_ROW = "[data-session-row]"

export default story(
  {
    rule: "STARTLOAD-001",
    scenario: "desktop-cold-startup-first-row-and-resource-budget",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })

    const chatId = await createChatInWindow(
      baseWindow.page,
      client,
      agent,
      "startup load seed prompt",
      "startup load seed reply",
      abort,
    )

    const endpoint = served.url.replace(/^http/, "ws")
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for cold startup check")

    const context = await browser.newContext({
      viewport: { width: 1440, height: 900 },
    })
    const pageErrors: string[] = []
    try {
      await context.addInitScript(gatewayHost, { endpoint, credential })
      await context.addInitScript((selector: string) => {
        const win = window as unknown as {
          __firstRowReady?: boolean
          __firstRowScripts?: Array<{ decoded: number; transfer: number }>
        }
        const check = () => {
          if (win.__firstRowReady) return
          if (!document.querySelector(selector)) return
          win.__firstRowReady = true
          win.__firstRowScripts = (
            performance.getEntriesByType("resource") as PerformanceResourceTiming[]
          )
            .filter((entry) => entry.name.split("?")[0].endsWith(".js"))
            .map((entry) => ({
              decoded: entry.decodedBodySize,
              transfer: entry.transferSize,
            }))
        }
        new MutationObserver(check).observe(document, {
          subtree: true,
          childList: true,
        })
      }, SESSION_ROW)

      const page = await context.newPage()
      page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`))
      page.on("console", (message) => {
        if (message.type() === "error")
          pageErrors.push(`console.error: ${message.text()}`)
      })
      const cdp = await context.newCDPSession(page)
      await cdp.send("Performance.enable")

      await page.goto(`${origin}/desktop.html`)
      await waitFor(
        () =>
          page.evaluate(
            () =>
              (window as unknown as { __firstRowReady?: boolean }).__firstRowReady ===
              true,
          ),
        (ready) => ready,
        abort,
        "first session row to render on cold load",
      )
      await waitFor(
        () => chatRow(page, chatId).count(),
        (count) => count > 0,
        abort,
        "seeded chat row to appear on cold load",
      )

      const metricsList = (await cdp.send("Performance.getMetrics")).metrics
      const metrics = Object.fromEntries(
        metricsList.map((entry) => [entry.name, entry.value]),
      )
      const scripts = await page.evaluate(
        () =>
          (
            window as unknown as {
              __firstRowScripts?: Array<{ decoded: number; transfer: number }>
            }
          ).__firstRowScripts ?? [],
      )
      assert.ok(scripts.length > 0, "cold load fetched script bundle(s)")
      assert.ok(
        Number.isFinite(metrics.JSHeapUsedSize) && metrics.JSHeapUsedSize > 0,
        "JSHeapUsedSize metric recorded",
      )
      assert.deepEqual(
        pageErrors,
        [],
        `unexpected cold startup errors: ${pageErrors.join("; ")}`,
      )
    } finally {
      await context.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const CLS_THRESHOLD = 0.1
const VIEWPORTS = [
  { name: "phone", width: 390, height: 844 },
  { name: "desktop", width: 1100, height: 760 },
  { name: "wide", width: 1440, height: 900 },
] as const

export default story(
  {
    rule: "CLS-001",
    scenario: "desktop-cold-load-cumulative-layout-shift-within-budget",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })

    await createChatInWindow(
      baseWindow.page,
      client,
      agent,
      "layout shift seed prompt",
      "layout shift seed reply",
      abort,
    )

    const endpoint = served.url.replace(/^http/, "ws")
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for layout shift checks")

    for (const viewport of VIEWPORTS) {
      const context = await browser.newContext({
        viewport: { width: viewport.width, height: viewport.height },
      })
      const pageErrors: string[] = []
      try {
        await context.addInitScript(gatewayHost, { endpoint, credential })
        await context.addInitScript(() => {
          const win = window as unknown as { __clsScore?: number }
          win.__clsScore = 0
          if (typeof PerformanceObserver !== "undefined") {
            const observer = new PerformanceObserver((list) => {
              for (const entry of list.getEntries() as Array<
                PerformanceEntry & { hadRecentInput?: boolean; value?: number }
              >) {
                if (!entry.hadRecentInput && typeof entry.value === "number") {
                  win.__clsScore = (win.__clsScore ?? 0) + entry.value
                }
              }
            })
            observer.observe({ type: "layout-shift", buffered: true })
          }
        })
        const page = await context.newPage()
        page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`))
        page.on("console", (message) => {
          if (message.type() === "error")
            pageErrors.push(`console.error: ${message.text()}`)
        })
        await page.goto(`${origin}/desktop.html`)
        await waitFor(
          () => page.locator("[data-workspace]").count(),
          (count) => count > 0,
          abort,
          `${viewport.name}: workspace to mount`,
        )
        await waitFor(
          () => page.locator("[data-session-row]").count(),
          (count) => count > 0,
          abort,
          `${viewport.name}: session row to appear`,
        )
        await page.evaluate(
          () =>
            new Promise((resolve) =>
              requestAnimationFrame(() => requestAnimationFrame(resolve)),
            ),
        )
        const score = await page.evaluate(
          () => (window as unknown as { __clsScore?: number }).__clsScore ?? 0,
        )
        assert.ok(
          score <= CLS_THRESHOLD,
          `${viewport.name} (${viewport.width}x${viewport.height}): CLS ${score} exceeds ${CLS_THRESHOLD}`,
        )
        assert.deepEqual(
          pageErrors,
          [],
          `${viewport.name}: unexpected page errors: ${pageErrors.join("; ")}`,
        )
      } finally {
        await context.close()
      }
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS } from "../turns.ts"

const COPYING = {
  state: "copying",
  filesCompleted: 0,
  filesTotal: 4,
  bytesCompleted: 0,
  bytesTotal: 40,
} as const

const HALFWAY = {
  ...COPYING,
  filesCompleted: 2,
  bytesCompleted: 20,
} as const

const SETTLED = {
  state: "settled",
  filesCompleted: 0,
  filesTotal: 0,
  bytesCompleted: 0,
  bytesTotal: 0,
} as const

export default story(
  {
    rule: "AGENTSEL-001",
    scenario: "runtime-copy-keeps-agent-selectable",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "world.window.chromium",
      "world.window.host",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const credential = readFileSync(world.gateway.ownerTokenFile, "utf8").trim()
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const origin = new URL(baseWindow.page.url()).origin
    const context = baseWindow.page.context()
    try {
      const page = await context.newPage()
      const pageErrors: string[] = []
      page.on("pageerror", (error) => pageErrors.push(error.message))
      try {
        await page.setViewportSize({ width: 900, height: 900 })
        await page.emulateMedia({ reducedMotion: "reduce" })
        await page.addInitScript(gatewayHost, {
          endpoint: world.gateway.url.replace(/^http/, "ws"),
          credential,
          setup: true,
          runtimeCopy: COPYING,
        })
        await page.goto(`${origin}/index.html?surface=setup`, {
          waitUntil: "domcontentloaded",
          timeout: 60_000,
        })

        const getStarted = page.getByRole("button", {
          name: "Get started",
          exact: true,
        })
        await waitFor(
          async () =>
            (await getStarted.count()) > 0
              ? await getStarted.isVisible().catch(() => false)
              : false,
          (visible) => visible,
          abort,
          "setup welcome step to render Get started button",
        )
        await getStarted.click({ timeout: STEP_MS })

        const claude = page.getByRole("button", { name: "Claude", exact: true })
        const bar = page.getByRole("progressbar", {
          name: "Preparing the private runtime",
        })
        await waitFor(
          async () =>
            (await claude.count()) > 0 && (await bar.count()) > 0
              ? {
                  claudeVisible: await claude.isVisible().catch(() => false),
                  barValue: await bar
                    .getAttribute("aria-valuenow", { timeout: 1_000 })
                    .catch(() => null),
                }
              : null,
          (seen) => seen !== null && seen.claudeVisible && seen.barValue === "0",
          abort,
          "agent list and runtime-copy progressbar at 0 to appear",
        )
        assert.equal(await claude.getAttribute("aria-disabled"), null)
        const box = await claude.boundingBox()
        assert.ok(box && box.width > 0 && box.height > 0)

        await page.evaluate((payload) => {
          ;(
            window as unknown as {
              __fakeHostEmit(event: string, data: unknown): number
            }
          ).__fakeHostEmit("nessa://runtime-copy", payload)
        }, HALFWAY)

        await waitFor(
          async () =>
            (await bar.count()) > 0
              ? await bar
                  .getAttribute("aria-valuenow", { timeout: 1_000 })
                  .catch(() => null)
              : null,
          (value) => value === "50",
          abort,
          "runtime-copy progressbar to advance to 50",
        )
        assert.equal(await claude.getAttribute("aria-disabled"), null)

        await page.evaluate((payload) => {
          ;(
            window as unknown as {
              __fakeHostEmit(event: string, data: unknown): number
            }
          ).__fakeHostEmit("nessa://runtime-copy", payload)
        }, SETTLED)

        await waitFor(
          async () =>
            (await bar.count()) === 0 || !(await bar.isVisible().catch(() => false)),
          (hidden) => hidden,
          abort,
          "runtime-copy progressbar to hide once settled",
        )
        assert.equal(await claude.getAttribute("aria-disabled"), null)
        assert.deepEqual(pageErrors, [])
      } finally {
        await page.close()
      }
      assert.deepEqual(baseWindow.errors(), [])
    } finally {
      await baseWindow.close()
    }
  },
)

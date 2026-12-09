import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const SETUP_WINDOW = ".nessa-setup-window"

export default story(
  {
    rule: "ONBOARD-001",
    scenario: "onboarding-readiness-timeout-and-retry",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway !== undefined, "local gateway must be running")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const setupUrl = new URL("/index.html?surface=setup", baseWindow.page.url()).href
    const page = await baseWindow.page.context().newPage()
    const pageErrors: string[] = []
    const consoleErrors: string[] = []
    page.on("pageerror", (error) => pageErrors.push(error.message))
    page.on("console", (msg) => {
      if (msg.type() !== "error") return
      const text = msg.text()
      if (
        text.includes("favicon") ||
        text.includes("503 (Service Unavailable)") ||
        text.includes("ERR_FAILED")
      ) {
        return
      }
      consoleErrors.push(text)
    })

    let attempts = 0
    try {
      await page.route("**/onboarding/agents", async (route) => {
        attempts += 1
        if (attempts === 1) {
          await route.fulfill({
            status: 503,
            contentType: "application/json",
            body: JSON.stringify({ error: "readiness unavailable" }),
          })
          return
        }
        await route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({ agents: [{ id: "claude", readiness: "ready" }] }),
        })
      })
      await page.addInitScript(gatewayHost, {
        endpoint: world.gateway.url.replace(/^http/, "ws"),
        credential: readFileSync(world.gateway.ownerTokenFile, "utf8").trim(),
        setup: true,
      })
      await page.setViewportSize({ width: 1000, height: 820 })
      await page.goto(setupUrl)

      await waitFor(
        () => page.locator(SETUP_WINDOW).count(),
        (count) => count === 1,
        abort,
        "setup window to mount for readiness check",
      )
      await page.getByRole("button", { name: "Get started", exact: true }).click()

      const retry = page.getByRole("button", { name: "Check again", exact: true })
      await waitFor(
        () => retry.count(),
        (count) => count === 1,
        abort,
        "Check again retry button to render after first readiness failure",
      )
      assert.equal(attempts, 1, "first readiness attempt failed and surfaced Check again")
      assert.equal(await retry.isEnabled(), true)
      const rect = await retry.boundingBox()
      assert.ok(
        rect && rect.width > 0 && rect.height > 0,
        "Check again button has painted bounds",
      )

      await retry.click()
      await waitFor(
        async () => attempts >= 2 && (await retry.count()) === 0,
        (recovered) => recovered,
        abort,
        "retrying readiness check to succeed and clear Check again",
      )
      const pickerText = (await page.locator(SETUP_WINDOW).textContent()) ?? ""
      assert.ok(
        pickerText.includes("Claude"),
        `setup picker recovered to ready agent list: ${pickerText}`,
      )

      assert.deepEqual(pageErrors, [])
      assert.deepEqual(consoleErrors, [])
    } finally {
      await page.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

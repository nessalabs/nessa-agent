import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const SETUP_WINDOW = ".nessa-setup-window"
const SETUP_HEADING = "#nessa-setup-heading"
const VAULT_DIALOG = "[data-vault-dialog]"

export default story(
  {
    rule: "ONBOARD-001",
    scenario: "onboarding-setup-welcome-picker-back-and-close",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const setupUrl = new URL("/index.html?surface=setup", baseWindow.page.url()).href
    const page = await baseWindow.page.context().newPage()
    const pageErrors: string[] = []
    const consoleErrors: string[] = []
    page.on("pageerror", (error) => pageErrors.push(error.message))
    page.on("console", (msg) => {
      if (msg.type() === "error" && !msg.text().includes("favicon"))
        consoleErrors.push(msg.text())
    })

    try {
      assert.ok(world.gateway !== undefined, "local gateway must be running")
      await page.addInitScript(gatewayHost, {
        endpoint: world.gateway.url.replace(/^http/, "ws"),
        credential: readFileSync(world.gateway.ownerTokenFile, "utf8").trim(),
        setup: true,
      })
      await page.setViewportSize({ width: 1280, height: 820 })
      await page.goto(setupUrl)

      await waitFor(
        () => page.locator(SETUP_WINDOW).count(),
        (count) => count === 1,
        abort,
        "setup window to mount",
      )
      await waitFor(
        () => page.locator(SETUP_HEADING).isVisible(),
        (visible) => visible,
        abort,
        "setup welcome heading to become visible",
      )
      assert.equal(
        await page.locator(VAULT_DIALOG).count(),
        0,
        "onboarding must not open a vault unlock dialog",
      )

      const backButton = page.getByRole("button", { name: "Back", exact: true })
      const closeButton = page.getByRole("button", { name: "Close setup", exact: true })
      const getStartedButton = page.getByRole("button", {
        name: "Get started",
        exact: true,
      })

      assert.equal(await backButton.count(), 0, "welcome step must not show Back")
      assert.equal(await closeButton.count(), 1, "welcome step must show Close")
      assert.equal(
        await getStartedButton.count(),
        1,
        "welcome step must show Get started",
      )

      await getStartedButton.click()
      await waitFor(
        () => backButton.count(),
        (count) => count === 1,
        abort,
        "picker step to show Back button",
      )

      const pickerText = (await page.locator(SETUP_WINDOW).textContent()) ?? ""
      assert.ok(pickerText.includes("Claude"), "agent picker must list Claude")
      assert.ok(pickerText.includes("Codex"), "agent picker must list Codex")
      assert.ok(!pickerText.includes("OpenCode"), "agent picker must never list OpenCode")

      await backButton.click()
      await waitFor(
        () => backButton.count(),
        (count) => count === 0,
        abort,
        "Back button to return to welcome step",
      )

      await getStartedButton.click()
      await waitFor(
        () => backButton.count(),
        (count) => count === 1,
        abort,
        "picker step to reopen before Close",
      )
      await closeButton.click()

      const finishes = await waitFor(
        () =>
          page.evaluate(() => {
            const w = window as unknown as {
              __fakeHostSetupFinishes?: { completed: boolean; windowShown: boolean }[]
            }
            return w.__fakeHostSetupFinishes ?? []
          }),
        (items) => items.length > 0,
        abort,
        "Close to hand setup back to host",
      )
      assert.equal(finishes.length, 1)
      assert.equal(finishes[0].completed, false)
      assert.equal(await page.locator(SETUP_WINDOW).count(), 0)
      assert.equal(await page.locator(VAULT_DIALOG).count(), 0)

      assert.deepEqual(pageErrors, [])
      assert.deepEqual(consoleErrors, [])
    } finally {
      await page.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { vaultStatus } from "../pages/vault.ts"

export default story(
  {
    rule: "VAULTQUIET-001",
    scenario: "onboarding-setup-window-does-not-open-vault-dialog-on-mount",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served !== undefined, "local gateway must be running")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const setupUrl = new URL("/index.html?surface=setup", baseWindow.page.url()).href
    const endpoint = served.url.replace(/^http/, "ws")
    const credential = readFileSync(served.ownerTokenFile, "utf8").trim()

    const context = baseWindow.page.context()
    const page = await context.newPage()
    const pageErrors: string[] = []
    const consoleErrors: string[] = []
    page.on("pageerror", (error) => pageErrors.push(error.message))
    page.on("console", (msg) => {
      if (msg.type() === "error" && !msg.text().includes("favicon"))
        consoleErrors.push(msg.text())
    })

    try {
      await page.setViewportSize({ width: 1000, height: 800 })
      await page.addInitScript(gatewayHost, {
        endpoint,
        credential,
        setup: true,
      })
      await page.exposeFunction("__NESSA_VAULT_COMMAND", () => ({
        ok: true,
        status: vaultStatus("locked"),
      }))

      await page.goto(setupUrl)
      await waitFor(
        () => page.locator(".nessa-setup-window").count(),
        (count) => count === 1,
        abort,
        "setup window to mount",
      )
      await waitFor(
        () => page.locator("h1").count(),
        (count) => count > 0,
        abort,
        "setup window heading to render",
      )
      assert.equal(
        await page.locator("[data-vault-dialog]").count(),
        0,
        "onboarding setup window must not open a vault dialog on its own",
      )

      assert.deepEqual(pageErrors, [])
      assert.deepEqual(consoleErrors, [])
    } finally {
      await page.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

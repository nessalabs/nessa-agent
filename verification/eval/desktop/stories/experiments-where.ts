import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import type { AddressInfo } from "node:net"
import { gateway, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { listens } from "../../outside/http.ts"
import { activity } from "../apps.ts"
import { LAMBDA_KEY, listenAsLambda, openVault } from "../compute.ts"
import { answerSetup, pressAdd } from "../pages/apps.ts"

const EXPERIMENTS = "experiments"
const RENTS = "compute.change.everywhere"
const PRICES = new URL("../../../../crates/nessa-compute/prices.json", import.meta.url)

export default story(
  {
    rule: "EXPERIMENTS-003",
    scenario: "connects-then-chooses",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const lambda = await listenAsLambda({ lingers: true })
    const before = lambda.running()
    const list = await listens(0, async () => ({
      status: 200,
      body: JSON.parse(readFileSync(PRICES, "utf8")) as unknown,
    }))
    try {
      const { port } = list.address() as AddressInfo
      await world.server.restart({
        env: {
          NESSA_COMPUTE_LAMBDA_API: lambda.url,
          NESSA_COMPUTE_PRICES_URL: `http://127.0.0.1:${port}/prices.json`,
        },
      })
      const owner = await people.owner.app()
      await openVault(owner)
      const shipped = (await owner.plugins.listCatalog()).items.find(
        (app) => app.pluginId === EXPERIMENTS,
      )
      assert.ok(shipped)
      const opened = await people.owner.window("chromium", { host: "desktop" })
      const { page } = opened
      await openSettings(page, abort, "Plugins")
      await pressAdd(page, EXPERIMENTS, shipped.digest)
      await answerSetup(page, abort, EXPERIMENTS, true)
      await waitFor(
        () => activity(owner, EXPERIMENTS),
        (app) => app?.setup?.step === "live",
        abort,
        "Experiments to be set up",
      )
      await owner.plugins.setPermission(
        { pluginId: EXPERIMENTS, permission: RENTS, on: true },
        { requestId: randomUUID() },
      )
      page.setDefaultTimeout(30_000)
      await page.reload()
      await closeSettings(page, abort).catch(() => undefined)
      await page.getByText("Experiments", { exact: true }).first().click()
      const app = page
        .frameLocator(`iframe[data-mounted-app-frame="${EXPERIMENTS}"]`)
        .frameLocator("iframe")
        .first()
      const where = app.getByRole("button", { name: /^Where it runs/ })
      const ownDialog = app.getByRole("dialog", { name: "Run on a GPU" })
      const nessas = page.locator('[data-compute-dialog="lambda"]')
      const says = (wanted: string) =>
        waitFor(
          () => where.getAttribute("aria-label"),
          (label) => label === `Where it runs: ${wanted}`,
          abort,
          `the place to be ${wanted}`,
        )

      await where.click()
      await app.getByRole("radio", { name: /^A GPU/ }).click()
      await ownDialog.getByRole("button", { name: /^Lambda/ }).click()
      await nessas.waitFor({ state: "visible" })
      assert.equal(await ownDialog.count(), 0, "EXPERIMENTS-003: one dialog at a time")
      await page.keyboard.press("Escape")
      await ownDialog.waitFor()
      await says("On this computer")

      await ownDialog.getByRole("button", { name: /^Lambda/ }).click()
      await nessas.getByLabel("API key").fill(LAMBDA_KEY)
      await nessas.getByRole("button", { name: "Connect Lambda", exact: true }).click()
      await ownDialog.getByRole("combobox", { name: "GPU" }).waitFor()
      await says("On this computer")
      await ownDialog.getByRole("button", { name: "Use this GPU" }).click()
      await app
        .getByRole("dialog", { name: "Keep Nessa open" })
        .getByRole("button", { name: "Got it" })
        .click()
      await says("On a rented GPU")
      assert.ok(
        lambda.running() <= before,
        "EXPERIMENTS-003: nothing is rented by choosing",
      )
      assert.deepEqual(opened.errors(), [])
    } finally {
      list.close()
      lambda.close()
    }
  },
)

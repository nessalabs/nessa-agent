import assert from "node:assert/strict"
import { gateway, openSettings, story, waitFor } from "../../src/index.ts"
import { LAMBDA_KEY, listenAsLambda, openVault } from "../compute.ts"

export default story(
  {
    rule: "COMPUTE-022",
    scenario: "an-account-is-connected-and-given-up-in-settings",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const lambda = await listenAsLambda()
    try {
      await world.server.restart({ env: { NESSA_COMPUTE_LAMBDA_API: lambda.url } })
      const owner = await people.owner.client()
      await openVault(owner)
      const opened = await people.owner.window("chromium", { host: "desktop" })
      const { page } = opened
      await openSettings(page, abort, "Accounts")

      const row = page.locator('[data-setting="lambda"]')
      const state = (wanted: string) =>
        waitFor(
          async () =>
            (await row.count()) === 1 ? row.getAttribute("data-compute-state") : null,
          (found) => found === wanted,
          abort,
          `the Lambda row to be ${wanted}`,
        )
      const says = (part: string) =>
        waitFor(
          async () => (await row.textContent()) ?? "",
          (text) => text.includes(part),
          abort,
          `the Lambda row to say ${part}`,
        )
      await state("disconnected")

      await row.getByRole("button", { name: "Connect…", exact: true }).click()
      const dialog = page.locator('[data-compute-dialog="lambda"]')
      const warning = await dialog.locator("[data-compute-warning]").textContent()
      assert.match(warning ?? "", /asleep or locked.*costs money/)
      const key = dialog.getByLabel("API key")
      const connect = dialog.getByRole("button", { name: "Connect", exact: true })
      assert.equal(await connect.isDisabled(), true)
      await key.fill("wrong")
      await connect.click()
      await waitFor(
        async () => (await dialog.getByRole("alert").allTextContents()).join(),
        (text) => text === "Lambda refused this key.",
        abort,
        "the refused key to be said in the dialog",
      )
      await key.fill(LAMBDA_KEY)
      await connect.click()
      await state("connected")
      assert.equal(await dialog.count(), 0)
      await says("costs money")

      await owner.compute.start({
        cloud: "lambda",
        group: "sweep",
        size: 2,
        shape: "gpu_1x_a10",
        seconds: 3 * 3600,
      })
      await page.evaluate(() => window.dispatchEvent(new Event("focus")))
      const group = page.locator('[data-compute-group="sweep"]')
      await waitFor(
        async () => ((await group.count()) === 1 ? await group.textContent() : null),
        (text) => text !== null && /2 machines · (3 h|2 h \d+ min) left/.test(text),
        abort,
        "the running group with its size and time",
      )

      await row.getByRole("button", { name: "Disconnect", exact: true }).click()
      await says("Stop them first")
      assert.equal(lambda.running(), 2)

      await group.getByRole("button", { name: "Stop", exact: true }).click()
      assert.match((await group.textContent()) ?? "", /Stop 2 machines\?/)
      assert.equal(lambda.running(), 2)
      await group.locator('[data-compute-action="confirm-stop"]').click()
      await waitFor(
        () => group.count(),
        (count) => count === 0,
        abort,
        "the stopped group to leave the list",
      )
      assert.equal(lambda.running(), 0)

      await row.getByRole("button", { name: "Disconnect", exact: true }).click()
      await state("disconnected")
      const { accounts } = await owner.compute.accounts()
      assert.equal(
        accounts.some((account) => account.connected),
        false,
      )
      assert.deepEqual(opened.errors(), [])
    } finally {
      lambda.close()
    }
  },
)

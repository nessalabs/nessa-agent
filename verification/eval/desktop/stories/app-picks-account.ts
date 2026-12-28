import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { openPagePlugin } from "../apps.ts"
import { LAMBDA_KEY, listenAsLambda, openVault } from "../compute.ts"

const html = `<!doctype html><html><body>
<button id="ask">Use Lambda</button><output id="said"></output>
<script>
const say = (text) => { document.getElementById("said").textContent = text }
document.getElementById("ask").onclick = () => {
  say("asking")
  nessa.pick({ kind: "account", service: "lambda" }).then((picked) => say(JSON.stringify(picked)), (cause) => say(nessa.refusal(cause)))
}
</script></body></html>`

export default story(
  {
    rule: "APPPICK-007",
    scenario: "connects-here",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const lambda = await listenAsLambda({ lingers: true })
    try {
      await world.server.restart({ env: { NESSA_COMPUTE_LAMBDA_API: lambda.url } })
      const owner = await people.owner.client()
      await openVault(owner)
      const opened = await people.owner.window("chromium", { host: "desktop" })
      const { page } = opened
      const app = await openPagePlugin(await people.owner.app(), page, {
        appId: "machine-user",
        title: "Machine user",
        html,
        rights: [],
      })
      const ask = app.getByRole("button", { name: "Use Lambda" })
      const said = (wanted: string, what: string) =>
        waitFor(
          () => app.locator("#said").textContent(),
          (text) => text === wanted,
          abort,
          what,
        )
      const dialog = page.locator('[data-compute-dialog="lambda"]')

      await ask.click()
      await dialog.waitFor({ state: "visible" })
      await page.keyboard.press("Escape")
      await said("null", "APPPICK-007: the page to be told nothing was connected")

      await ask.click()
      await dialog.getByLabel("API key").fill(LAMBDA_KEY)
      await dialog.getByRole("button", { name: "Connect Lambda", exact: true }).click()
      await said(
        '{"service":"lambda"}',
        "APPPICK-007: the page to be told it is connected",
      )
      assert.equal(await dialog.count(), 0)
      assert.equal(
        (await owner.machines.listComputeAccounts()).items.find(
          ({ cloud }) => cloud === "lambda",
        )?.connected,
        true,
      )

      await ask.click()
      await said('{"service":"lambda"}', "APPPICK-007: a connected one at once")
      assert.equal(await dialog.count(), 0)
      assert.deepEqual(opened.errors(), [])
    } finally {
      lambda.close()
    }
  },
)

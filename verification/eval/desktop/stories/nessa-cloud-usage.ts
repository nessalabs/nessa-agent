import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { exampleAccount } from "../signed-in-devices.ts"
import { cloudUser, startStandInCloud, type CloudAnswer } from "../stand-in-cloud.ts"

const read: CloudAnswer = {
  status: 200,
  body: {
    ...exampleAccount,
    account: cloudUser,
    name: "eval-octo",
    plan: "free",
    tier: { storedBytes: 262_144_000, pages: 10 },
    guards: { ...exampleAccount.guards, liveSecondsPerMonth: 72_000 },
    used: {
      ...exampleAccount.used,
      pages: 7,
      storedBytes: 146_800_640,
      liveSecondsThisMonth: 43_200,
    },
  },
}
const outage: CloudAnswer = {
  status: 503,
  body: { error: { code: "temporarily_unavailable", message: "Try again." } },
}

export default story(
  {
    rule: "CLOUDPLAN-007",
    scenario: "real-window",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    let answer = outage
    let named = false
    const cloud = await startStandInCloud({
      usage: () => {
        const isNaming = !named
        named = true
        return isNaming ? read : answer
      },
    })
    try {
      const configPath = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: configPath } })
      const { account: vault } = (await people.owner.client()).calls
      const passphrase = "eval-nessa-cloud-vault-passphrase"
      const { state } = await vault.getVaultStatus()
      if (state === "unconfigured") await vault.createVault({ passphrase })
      else if (state === "locked") await vault.unlockVault({ passphrase })

      const window = await people.owner.window("chromium")
      const page = window.page
      await openSettingsTab(page, abort, "Connections", "Accounts")
      await page.locator('[data-nessa-cloud="sign-in"]').click()
      const opened = page.context().waitForEvent("page")
      await page.locator('[data-nessa-cloud="continue"]').click()
      const popup = await opened
      await popup.getByText("Nessa is connected to Nessa Cloud").first().waitFor()
      await popup.close()

      const row = page.locator('[data-setting="nessa-cloud"]')
      const says = (what: string, ...texts: string[]) =>
        waitFor(
          async () => (await row.innerText()).replace(/\s+/g, " "),
          (text) => texts.every((each) => text.includes(each)),
          abort,
          what,
        )
      const unread = await says(
        "an outage said in the row",
        "Connected as eval-octo",
        "Nessa Cloud didn’t answer.",
      )
      const told = /Error code ([0-9A-Z]{4}(?:-[0-9A-Z]{4}){2})/.exec(unread)?.[1]
      assert.ok(told, "[DEVRUN-008] the outage has a code")
      const run = told.replaceAll("-", "")
      const log = join(world.server.namespace, "logs", "runs.log")
      await waitFor(
        () => readFileSync(log, "utf8").trimEnd().split("\n"),
        (lines) =>
          lines
            .map((line) => JSON.parse(line) as { run: string; event: string })
            .some((line) => line.run === run && line.event === "failed"),
        abort,
        "the failure to be in this computer's records under the code",
      )
      assert.doesNotMatch(unread, /plan|of 10/i, "no plan or numbers it was not told")

      answer = read
      await row.getByRole("button", { name: "Try again" }).click()
      await says(
        "the cloud's own numbers",
        "Connected as eval-octo · Free plan",
        "7 of 10",
        "12 of 20 hours",
        "140 of 250 MB",
      )

      await page.locator('[data-nessa-cloud="disconnect"]').click()
      await page.locator('[data-nessa-cloud="sign-in"]').waitFor()
      assert.equal(await page.locator("[data-usage-figure]").count(), 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      await cloud.close()
    }
  },
)

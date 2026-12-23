import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import examples from "../../../../crates/nessa-cloud-contract/generated/examples.json" with { type: "json" }
import { gateway, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { cloudUser, startStandInCloud, type CloudAnswer } from "../stand-in-cloud.ts"

const example = examples.limits.find(
  ({ operation, answer }) => operation === "readUsage" && answer.status === 200,
)?.answer.body as Record<string, object> | undefined
if (!example) throw new Error("the contract has no example of an account's usage")
const used = (amount: number) => ({ used: amount, heardAtMs: example.readAtMs })
const read: CloudAnswer = {
  status: 200,
  body: {
    ...example,
    account: cloudUser,
    plan: "free",
    limits: {
      ...example.limits,
      publishedPages: 10,
      liveSecondsPerMonth: 72_000,
      copyBytes: 262_144_000,
    },
    used: {
      ...example.used,
      publishedPages: used(7),
      liveSecondsPerMonth: used(43_200),
      copyBytes: used(146_800_640),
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
    const cloud = await startStandInCloud({ usage: () => answer })
    try {
      const configPath = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: configPath } })
      const { vault } = await people.owner.client()
      const passphrase = "eval-nessa-cloud-vault-passphrase"
      const { state } = await vault.status()
      if (state === "unconfigured") await vault.setup(passphrase)
      else if (state === "locked") await vault.unlock(passphrase)

      const window = await people.owner.window("chromium")
      const page = window.page
      await openSettingsTab(page, abort, "Connections", "Accounts")
      await page.locator('[data-nessa-cloud="sign-in"]').click()
      const opened = page.context().waitForEvent("page")
      await page.locator('[data-nessa-cloud-provider="google"]').click()
      const popup = await opened
      await popup.waitForLoadState("domcontentloaded")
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
      assert.ok(cloud.askedWith.length >= 2)
      for (const token of cloud.askedWith)
        assert.equal(token, `Bearer ${cloud.accountToken()}`)

      await page.locator('[data-nessa-cloud="disconnect"]').click()
      await page.locator('[data-nessa-cloud="sign-in"]').waitFor()
      assert.equal(await page.locator("[data-usage-figure]").count(), 0)
      assert.deepEqual(window.errors(), [])
    } finally {
      await cloud.close()
    }
  },
)

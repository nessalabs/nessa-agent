import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { openSettingsTab } from "../../src/window-settings.ts"
import { startPersonalCloud } from "../personal-cloud.ts"
import { walkThroughSignIn } from "../sign-in-answer.ts"

const PASSPHRASE = "eval cloud devices passphrase"
const ROW = "[data-cloud-device]"
const STEP_MS = 20_000

export default story(
  {
    rule: "NDEV-083",
    scenario: "through-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPersonalCloud()
    const within = () => AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)])
    try {
      const config = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
      const owner = await people.owner.app()
      await owner.account.createVault({ passphrase: PASSPHRASE })
      const { signIn } = await owner.cloud.signIn()
      assert.ok(signIn?.url !== undefined)
      await walkThroughSignIn(signIn.url)
      await waitFor(
        () => owner.cloud.getStatus(),
        (status) => status.state === "connected",
        within(),
        "the pretend Nessa Cloud to be connected",
      )
      const { page, errors, close } = await people.owner.window("chromium", {
        host: "desktop",
      })
      try {
        page.setDefaultTimeout(STEP_MS)
        const notice = page.getByText("Pixel signed in to your account")
        const press = (name: string) =>
          page.getByRole("button", { name, exact: true }).click()
        const looksAgain = () =>
          page.evaluate(() => window.dispatchEvent(new Event("focus")))

        await openSettingsTab(page, abort, "Connections", "Accounts")
        await press("See all…")
        await page.locator(ROW).first().waitFor()
        assert.equal(await page.locator(ROW).count(), 1)
        assert.equal(await notice.count(), 0, "this computer is nothing new")
        await press("Done")

        cloud.devices.signsInElsewhere("Pixel", "phone")
        const items = (await owner.cloud.listDevices()).items
        assert.deepEqual(
          items
            .map(({ name, kind, thisDevice }) => [
              thisDevice ? "here" : name,
              kind,
              thisDevice,
            ])
            .sort((one, other) => String(other[0]).localeCompare(String(one[0]))),
          [
            ["Pixel", "phone", false],
            ["here", "computer", true],
          ],
        )
        await looksAgain()
        await notice.waitFor()
        await press("See devices")
        await press("Sign Pixel out")
        await page.getByRole("dialog", { name: "Sign Pixel out?" }).waitFor()
        await press("Sign out")
        await waitFor(
          () => page.locator(ROW).count(),
          (count) => count === 1,
          within(),
          "only this computer on the list",
        )
        assert.ok(!cloud.devices.names.includes("Pixel"), "its sign-in ended")
        assert.equal(cloud.devices.names.length, 1)
        await press("Done")

        await looksAgain()
        await page.reload()
        await openSettingsTab(page, abort, "Connections", "Accounts")
        assert.equal(await notice.count(), 0, "it is told once")
        assert.deepEqual(errors(), [])
      } finally {
        await close()
      }
    } finally {
      await cloud.close()
    }
  },
)

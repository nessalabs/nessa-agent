import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openSettings } from "../../src/window-settings.ts"
import { activity } from "../apps.ts"
import { openedPackage, sentPackage } from "../../src/client-steps.ts"

const STUDENT = "student-workspace"
const CARD = `[data-plugin="app:${STUDENT}"]`
const PAGE = `[data-plugin-page="app:${STUDENT}"]`

export default story(
  {
    rule: "PLUGIN-020",
    scenario: "update-pressed-not-automatic",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const catalogue = (await owner.calls.plugins.listCatalog()).entries
    const shipped = catalogue.find((each) => each.appId === STUDENT)
    assert.ok(shipped, "the gateway offers Student workspace")
    const bundled = await openedPackage(
      owner,
      owner.calls.plugins.getCatalogPackage({ appId: STUDENT, digest: shipped.digest }),
    )
    await owner.calls.plugins.install(
      {
        transfer: await sentPackage(owner, bundled.package),
        reviewedDigest: shipped.digest,
      },
      { requestId: randomUUID() },
    )
    const live = (digest: string) =>
      waitFor(
        () => activity(owner, STUDENT),
        (found) => found?.setup?.step === "live" && found.digest === digest,
        abort,
        `${STUDENT} to be live at ${digest}`,
      )
    await live(shipped.digest)

    const manifest = JSON.parse(
      Buffer.from(bundled.package.manifest, "base64").toString(),
    ) as Record<string, unknown>
    const other = {
      ...bundled.package,
      manifest: Buffer.from(
        JSON.stringify({ ...manifest, packageVersion: "0.0.1" }),
      ).toString("base64"),
    }
    const reviewed = await owner.calls.plugins.review({
      transfer: await sentPackage(owner, other),
    })
    await owner.calls.plugins.update({
      transfer: await sentPackage(owner, other),
      reviewedDigest: reviewed.digest,
      turnedOff: [],
    })
    const before = await live(reviewed.digest)
    assert.equal(before?.setup?.trust, "nessa", "the app keeps who made it")

    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page, host } = window
    assert.ok(host, "the window opened with its host")
    await openSettings(page, abort, "Plugins")
    await page.locator(CARD).getByText("Update available").waitFor()
    assert.equal(
      await page
        .locator(`[data-plugins-section] [data-plugin^="catalogue:${STUDENT}:"]`)
        .count(),
      0,
      "an installed plugin's update is not offered to add",
    )
    await page.locator(`${CARD} [data-slot="plugin-tile"]`).click()
    await page
      .locator(PAGE)
      .getByText(`Version ${shipped.packageVersion} is ready.`)
      .waitFor()
    assert.equal(
      (await activity(owner, STUDENT))?.digest,
      reviewed.digest,
      "nothing updates before Update is pressed",
    )

    await page.locator(`${PAGE} [data-plugin-update]`).click()
    const after = await live(shipped.digest)
    assert.equal(after?.setup?.projectId, before?.setup?.projectId, "same project")
    await page.locator(`${PAGE} [data-plugin-update]`).waitFor({ state: "detached" })
    await waitFor(
      () => page.evaluate(() => document.activeElement?.id),
      (focused) => focused === "settings-heading",
      abort,
      "focus to stay on the plugin's page",
    )
    const told = await waitFor(
      () => host.asked(),
      (seen) => seen.appConfirms.some((each) => each.digest === shipped.digest),
      abort,
      "the host to be told the updated version",
    )
    assert.ok(told)
    assert.equal(await page.locator("[data-setup-sheet]").count(), 0, "it asks nothing")
    assert.equal(await page.locator("[data-plugins-refused]").count(), 0)
    assert.deepEqual(window.errors(), [])
  },
)

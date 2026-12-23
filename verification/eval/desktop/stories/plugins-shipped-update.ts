import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openSettings } from "../../src/window-settings.ts"
import { activity } from "../apps.ts"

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
    const catalogue = await owner.apps.catalogue()
    const shipped = catalogue.find((each) => each.appId === STUDENT)
    assert.ok(shipped, "the gateway offers Student workspace")
    const bundled = await owner.apps.catalogueRead(STUDENT, shipped.digest)
    await owner.apps.install(bundled.package, shipped.digest, randomUUID())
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
    const reviewed = await owner.apps.review(other)
    await owner.apps.update(other, randomUUID(), {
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
    assert.deepEqual(
      (
        await page
          .locator("[data-plugins-section] [data-plugin]")
          .evaluateAll((cards) => cards.map((card) => card.getAttribute("data-plugin")))
      ).sort(),
      catalogue
        .filter((each) => each.appId !== STUDENT)
        .map((each) => `catalogue:${each.appId}:${each.digest}`)
        .sort(),
      "the other plugins Nessa ships are offered to add, and no update is",
    )
    await page.locator(`${CARD} .settings-plugin-open`).click()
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

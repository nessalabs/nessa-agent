import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, story, waitFor } from "../../src/index.ts"
import { installPackage } from "../apps.ts"
import { grantSwitches, hostWindow, switchedOn } from "../pages/apps.ts"

export default story(
  {
    rule: "APPGRANT-004",
    scenario: "local-code-needs-this-computers-yes",
    needs: ["world.local", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const appId = `program-${randomUUID().slice(0, 8)}`
    await installPackage(owner, appId, (manifest) => manifest, "node")
    const { window, host } = await hostWindow(people.owner, abort)
    const page = window.page
    const handed = async () =>
      (await host.asked()).appCredentials.filter((each) => each.appId === appId).length
    await page.locator(`[data-installed-app-open="${appId}"]`).click()
    const program = grantSwitches(page, appId)
    await program.waitFor()
    assert.equal(await program.count(), 1, "one switch: running its program")
    assert.equal(
      await switchedOn(program),
      false,
      "installed from elsewhere, it may not run",
    )
    assert.equal(await handed(), 0, "Open hands no credential")
    assert.ok(
      !(await host.asked()).appConfirms.some((each) => each.appId === appId),
      "Open asks no dialog",
    )

    const asked = (await host.asked()).appConfirms.length
    await host.answerApps([false])
    await program.click()
    await waitFor(
      () => host.asked(),
      (seen) => seen.appConfirms.length > asked,
      abort,
      "the program's own dialog to be asked",
    )
    await page
      .locator(`[data-installed-app-grants="${appId}"] [role="switch"]:enabled`)
      .waitFor()
    assert.deepEqual((await host.asked()).appConfirms.at(-1), {
      appId,
      localCode: true,
    })
    assert.equal(await switchedOn(program), false, "Cancel leaves it off")
    assert.equal(await handed(), 0, "Cancel hands no credential")

    await host.answerApps([true])
    await program.click()
    await waitFor(
      () => switchedOn(program),
      (on) => on,
      abort,
      "the program switch to show on",
    )
    await waitFor(handed, (count) => count === 1, abort, "one credential to be handed")

    await program.click()
    await waitFor(
      () => switchedOn(program),
      (on) => !on,
      abort,
      "the program switch to show off",
    )
    assert.equal(await host.appHasCredential(appId), false, "off drops the credential")
    assert.deepEqual(
      (await host.asked()).appGrantChanges
        .filter((each) => each.appId === appId)
        .map((each) => [each.request, each.on]),
      [
        ["localCode", true],
        ["localCode", false],
      ],
    )
    assert.deepEqual(window.errors(), [])
  },
)

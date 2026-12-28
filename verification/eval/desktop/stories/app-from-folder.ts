import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { activity, changedStarter } from "../apps.ts"
import { MAC_USER_AGENT } from "../pages/workspace.ts"
import {
  answerSetup,
  appCard,
  hostWindow,
  openAppsSettings,
  settledApps,
} from "../pages/apps.ts"

async function addFromFolder(page: Page) {
  await page.locator("[data-plugins-add]").click()
  await page.locator("[data-plugins-add-folder]").click()
}

export default story(
  {
    rule: "PLUGIN-023",
    scenario: "folder-through-setup-sheet",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const appId = `folder-${randomUUID().slice(0, 8)}`
    const first = await changedStarter(owner, appId, "1.0.0", (manifest) => manifest)
    const second = await changedStarter(owner, appId, "1.1.0", (manifest) => manifest)
    const { window, host } = await hostWindow(people.owner, abort, {
      userAgent: MAC_USER_AGENT,
    })
    const page = window.page

    await host.queuePicks({
      appFolders: [
        null,
        "app_folder_no_app",
        first.package,
        first.package,
        second.package,
      ],
    })
    await addFromFolder(page)
    await settledApps(page, abort, "Closing the folder picker")

    await addFromFolder(page)
    const refused = page.locator("[data-plugins-refused]")
    await refused.waitFor()
    assert.match(await refused.innerText(), /There’s no app in that folder/)

    await addFromFolder(page)
    assert.equal(await answerSetup(page, abort, appId, false), first.review.digest)
    await settledApps(page, abort, "Cancel")
    assert.equal(await activity(owner, appId), undefined, "Cancel installs nothing")

    await addFromFolder(page)
    const sheet = page.locator(`[data-setup-sheet="${appId}"]`)
    await sheet.waitFor()
    assert.equal(
      await sheet.locator("[data-setup-trust]").innerText(),
      "A local app. Nessa hasn’t checked it.",
    )
    await answerSetup(page, abort, appId, true)
    const live = await waitFor(
      () => activity(owner, appId),
      (found) => found?.setup?.step === "live",
      abort,
      "the app to be set up",
    )
    assert.equal(live?.digest, first.review.digest)
    await settledApps(page, abort, "Adding from a folder")

    await openAppsSettings(page, abort)
    await page.locator(appCard(appId)).waitFor()
    await addFromFolder(page)
    assert.equal(await answerSetup(page, abort, appId, true), second.review.digest)
    await waitFor(
      () => activity(owner, appId),
      (found) => found?.digest === second.review.digest,
      abort,
      "the installed app to become the folder's newer version",
    )
    await settledApps(page, abort, "Updating from a folder")
    assert.equal(await page.locator(appCard(appId)).count(), 1)
    assert.equal(
      (await host.asked()).picked.filter((each) => each === "appFolder").length,
      5,
    )
    assert.deepEqual(window.errors(), [])
  },
)

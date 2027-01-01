import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { settingsPanel } from "../../src/window-settings.ts"
import { appWorld } from "../apps.ts"
import {
  answerSetup,
  hostWindow,
  openAppPage,
  pressAdd,
  settledApps,
} from "../pages/apps.ts"
import { madeUpMac } from "../text-messages.ts"

const APP = "imessage"
const MIA = { first: "Mia", last: "Chen", number: "+16045550142" }

export default story(
  {
    rule: "INSTAPP-003",
    scenario: "home-app-opens-in-nessa",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const mac = madeUpMac(MIA, [
      { id: "m1", text: "Dinner on Friday?", at: new Date(Date.UTC(2026, 11, 30, 17)) },
    ])
    try {
      await world.server.restart({ env: mac.env })
      const owner = await people.owner.app()
      const shipped = (await owner.plugins.listCatalog()).items.find(
        ({ pluginId }) => pluginId === APP,
      )
      assert.ok(shipped, "iMessage ships with Nessa")
      const { window, host } = await hostWindow(people.owner, abort)
      const { page } = window
      await pressAdd(page, APP, shipped.digest)
      await answerSetup(page, abort, APP, true)
      await page.locator(`[data-installed-app="${APP}"]`).waitFor()
      await settledApps(page, abort, "Add iMessage")

      const app = page
        .frameLocator(`iframe[data-mounted-app-frame="${APP}"]:visible`)
        .frameLocator("iframe")
      const opens = async () => {
        await page.locator(`[data-installed-app-open="${APP}"]`).click()
        await page.locator(settingsPanel).waitFor({ state: "detached" })
      }
      const opensInNessa = async () => {
        await opens()
        await app
          .getByRole("navigation", { name: "Conversations" })
          .getByText("Dinner on Friday?")
          .waitFor()
      }
      const staysInNessa = async () => {
        const asked = await host.asked()
        assert.deepEqual(
          [asked.appPlaced, asked.appConfirms, asked.appOpens],
          [[], [], []],
          "no app of its own is placed on the computer or opened",
        )
      }
      await opens()
      await app.getByText("iMessage is not allowed to read your messages").waitFor()
      await openAppPage(page, abort, APP)
      await page
        .locator(`[data-app-permission="messages.read.everywhere"]`)
        .getByRole("switch")
        .click()
      await settledApps(page, abort, "Let iMessage read")
      await opensInNessa()
      await staysInNessa()

      await owner.plugins.setPinned(
        { pluginId: APP, sidebar: false },
        { requestId: randomUUID() },
      )
      await page.evaluate(() =>
        window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
      )
      await page.reload()
      await openAppPage(page, abort, APP)
      await opensInNessa()
      await page.locator(`[data-app-home="${APP}"]:visible`).waitFor()

      await staysInNessa()
      assert.deepEqual(window.errors(), [])
    } finally {
      mac.remove()
    }
  },
)

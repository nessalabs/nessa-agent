import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import {
  closeSettings,
  openSettings,
  openSettingsTab,
} from "../../src/window-settings.ts"
import { appWorld } from "../apps.ts"
import { CHAT_HELPER, chatsAndHelper, sideNotes } from "../chat-helper.ts"

export default story(
  {
    rule: "PLUGCMD-007",
    scenario: "button-and-shortcut-act-on-the-chat-in-front",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const [first, second] = await chatsAndHelper(owner, abort)
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    const { told } = sideNotes(page, abort)
    const row = (chat: string) => page.locator(`[data-session-row="${chat}"]`).first()
    const button = page.locator(`[data-chat-command-button="${CHAT_HELPER}:note"]`)
    const chord = "ControlOrMeta+Shift+KeyY"
    await row(first).click()

    await openSettings(page, abort, "Plugins")
    await page
      .locator(`[data-plugin="app:${CHAT_HELPER}"] [data-slot="plugin-tile"]`)
      .click()
    const commands = page.locator("[data-plugin-commands]")
    await commands.getByRole("switch", { name: "Button in a chat’s header" }).click()
    const shortcut = commands.locator('[data-command-shortcut="note"]')
    await shortcut.getByRole("button", { name: "Add" }).click()
    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    assert.match(
      await shortcut.getByRole("alert").innerText(),
      /is taken by Show every agent at a glance$/,
      "PLUGCMD-006 held-key-names-its-holder: a key Nessa holds is refused by name",
    )
    await shortcut.getByRole("button", { name: "Add" }).click()
    await page.keyboard.press("Escape")
    await shortcut.getByRole("button", { name: "Add" }).click()
    await page.keyboard.press(chord)
    const label = await shortcut.locator("kbd").innerText()
    assert.equal(await page.locator("[data-app-pane]").count(), 0)
    await closeSettings(page, abort)

    await page.reload()
    await row(first).click()
    await button.waitFor()
    assert.equal(
      await button.getAttribute("aria-label"),
      `Take side notes (${label})`,
      "PLUGCMD-005 choice-is-kept, PLUGCMD-006 shortcut-is-said: the button is there after the window is opened again",
    )
    await openSettingsTab(page, abort, "Workspace", "Keyboard")
    await page.getByRole("button", { name: /^View all \d+ shortcuts$/ }).click()
    await page.getByText("Chat helper: Take side notes").waitFor()
    await closeSettings(page, abort)

    await button.click()
    assert.deepEqual(
      await told(2),
      ["context aside", `note session ${first}`],
      "PLUGCMD-005 button-picks-the-command: the button says which chat's header it is in",
    )
    await page
      .getByRole("article", { name: "The first chat." })
      .locator("[data-composer-field]")
      .click()
    await page.setViewportSize({ width: 1200, height: 900 })
    await button.first().waitFor({ state: "hidden" })
    await page.setViewportSize({ width: 1600, height: 900 })
    await row(second).click()
    await page.locator('article[data-focused][aria-label="The second chat."]').waitFor()
    await page.keyboard.press(chord)
    assert.deepEqual(
      await told(3),
      ["context aside", `note session ${first}`, `note session ${second}`],
      "PLUGCMD-007 shortcut-acts-on-the-chat-in-front: the shortcut picks the command on the second chat",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

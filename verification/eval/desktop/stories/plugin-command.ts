import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { appWorld } from "../apps.ts"
import { CHAT_HELPER, chatsAndHelper, sideNotes } from "../chat-helper.ts"
import { openAppsSettings, settledApps } from "../pages/apps.ts"

export default story(
  {
    rule: "PLUGCMD-003",
    scenario: "command-opens-view-and-says-which-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const [first, second] = await chatsAndHelper(owner, abort)

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    const panes = page.locator("article[data-pane-key]")
    const { inside, told } = sideNotes(page, abort)
    const row = (chat: string) => page.locator(`[data-session-row="${chat}"]`).first()
    const command = page.getByRole("menuitem", { name: "Take side notes" })

    await row(first).click({ button: "right" })
    await page
      .locator(`[data-chat-commands="${CHAT_HELPER}"]`)
      .getByText("Chat helper")
      .waitFor()
    const items = await page.getByRole("menuitem").allTextContents()
    assert.equal(
      items.at(-1),
      "Take side notes",
      "PLUGCMD-002 menu-lists-commands: a plugin's command comes after Nessa's own",
    )
    await command.click()
    assert.deepEqual(
      await told(2),
      ["context aside", `note chat ${first}`],
      "PLUGCMD-003 told-after-context: the page is told its view, then which chat",
    )
    assert.equal(
      await panes.count(),
      2,
      "PLUGCMD-003 command-opens-view: the page opened beside the chat, as its view declares",
    )
    await waitFor(
      () => inside.locator("#read").textContent(),
      (answer) => answer !== "",
      abort,
      "the page to be answered when it reads the chat",
    )
    assert.equal(
      await inside.locator("#read").textContent(),
      "conversation_not_found",
      "PLUGCMD-004 told-chat-still-refused: being told of a chat does not let the page read it",
    )

    const run = await inside.locator("#run").textContent()
    await row(second).click()
    await page
      .locator("article[data-pane-key]:not([data-app-pane])")
      .getByRole("button", { name: "Pane Actions" })
      .first()
      .click()
    await command.click()
    assert.deepEqual(
      await told(3),
      ["context aside", `note chat ${first}`, `note chat ${second}`],
      "PLUGCMD-003 open-view-is-told, told-once: an open page is told of the next chat only",
    )
    assert.equal(
      await inside.locator("#run").textContent(),
      run,
      "PLUGCMD-003 open-view-is-told: the page was not loaded again",
    )

    await openAppsSettings(page, abort)
    await page.locator(`[data-installed-app-uninstall="${CHAT_HELPER}"]`).click()
    await settledApps(page, abort, `Uninstall ${CHAT_HELPER}`)
    await closeSettings(page, abort)
    await row(first).click({ button: "right" })
    await page.getByRole("menuitem", { name: "Fork" }).waitFor()
    assert.equal(
      await command.count(),
      0,
      "PLUGCMD-002 menu-lists-commands: a removed plugin's command goes with it",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

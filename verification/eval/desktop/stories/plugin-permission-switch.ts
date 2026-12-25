import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import {
  WEEK_HELPER,
  WEEK_HELPER_SAYS,
  addWeekHelper,
  openWeekHelper,
} from "../week-helper.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PLUGIN-019",
    scenario: "off-ends-its-reach",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const { sessionId: conversationId } = await newChat(owner, {
      agent: "codex",
      approvalMode: "full",
    })
    await sendText(owner, conversationId, "Ship on Friday")
    const sums = async () => {
      const { messages, pending } = await owner.sessions.get({
        sessionId: conversationId,
      })
      return [
        ...messages.map((message) => message.userText),
        ...pending.map((message) => message.text),
      ].filter((text) => text === WEEK_HELPER_SAYS).length
    }

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    await addWeekHelper(owner, page, abort, (ask) => ask.getByRole("switch").click())
    const inside = await openWeekHelper(page, abort, conversationId)
    const press = async (button: "list" | "send", output: string, wanted: RegExp) => {
      await inside.locator(`#${button}`).click()
      await inside.locator(output).filter({ hasText: wanted }).waitFor()
    }
    await press("list", "#chats", /^found 1$/)
    await press("send", "#said", /^sent$/)
    assert.equal(await sums(), 1)

    const turn = async (from: boolean) => {
      await page.locator(".desktop-composer [data-composer-field]").first().click()
      await openSettings(page, abort, "Plugins")
      await page
        .locator(`[data-plugin="app:${WEEK_HELPER}"] [data-slot="plugin-tile"]`)
        .click()
      const row = page.locator(
        '[data-tone="critical"] [data-app-permission="sessions.change.everywhere"]',
      )
      const control = row.getByRole("switch", { name: "Use all your chats" })
      await control.waitFor()
      assert.equal(await control.getAttribute("aria-checked"), String(from))
      assert.match(
        await page.locator('[data-app-permissions="read"]').innerText(),
        /^Changing a permission signs Week helper out and stops the chats it is running/,
      )
      await control.focus()
      await page.keyboard.press("Space")
      await waitFor(
        () => control.getAttribute("aria-checked"),
        (checked) => checked === String(!from),
        abort,
        `the switch to show the gateway's answer, ${!from}`,
      )
      assert.deepEqual(
        (await owner.plugins.getPermissions({ pluginId: WEEK_HELPER })).turnedOff,
        from ? ["sessions.change.everywhere"] : [],
      )
      await closeSettings(page, abort)
    }

    await turn(true)
    await press("send", "#said", /^(?!sent$).+/)
    assert.equal(await sums(), 1, "turned off, the open page sends nothing more")

    await turn(false)
    await press("send", "#said", /^(sent|app_session_closed)$/)
    if ((await inside.locator("#said").textContent()) !== "sent")
      await press("send", "#said", /^sent$/)
    assert.equal(await sums(), 2, "on-again-gives-it-back: the same page sends again")
    assert.deepEqual(opened.errors(), [])
  },
)

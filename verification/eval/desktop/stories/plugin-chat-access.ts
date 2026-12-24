import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import {
  WEEK_HELPER,
  WEEK_HELPER_SAYS,
  addWeekHelper,
  openWeekHelper,
} from "../week-helper.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "APPCHATS-003",
    scenario: "a-page-works-in-the-persons-chats",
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
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    await addWeekHelper(owner, page, abort, async (ask) => {
      assert.match(
        await ask.innerText(),
        /Use all your chats[\s\S]*full access to this computer/,
        "APPCHATS-001 critical-cards: the card says what it gives",
      )
      const allow = ask.getByRole("switch")
      assert.equal(
        await allow.getAttribute("aria-checked"),
        "false",
        "APPCHATS-001 off-until-allowed: the permission starts off",
      )
      await allow.click()
    })
    const inside = await openWeekHelper(page, abort, conversationId)
    await inside.locator("#list").click()
    await inside
      .locator("#chats")
      .filter({ hasText: /^found 1$/ })
      .waitFor()
    await inside.locator("#send").click()
    await inside
      .locator("#said")
      .filter({ hasText: /^sent$/ })
      .waitFor()

    const sender = page.locator(`[data-message-plugin="${WEEK_HELPER}"]`)
    await sender.waitFor()
    assert.equal(
      await sender.innerText(),
      "Sent by Week helper, a plugin",
      "APPCHATS-005 sender-is-the-plugin: the chat names the plugin above its message",
    )
    const seen = await owner.sessions.get({ sessionId: conversationId })
    const writers = [
      ...seen.messages.map((message) => [message.userText, message.plugin]),
      ...seen.pending.map((message) => [message.text, message.plugin]),
    ]
    assert.ok(
      writers.some(
        ([text, plugin]) => text === WEEK_HELPER_SAYS && plugin === WEEK_HELPER,
      ),
    )
    assert.ok(
      writers.some(([text, plugin]) => text === "Ship on Friday" && plugin === undefined),
    )

    await owner.plugins.setPermission(
      { pluginId: WEEK_HELPER, permission: "sessions.change.everywhere", on: false },
      { requestId: randomUUID() },
    )
    await inside.locator("#send").click()
    await inside
      .locator("#said")
      .filter({ hasText: /^(?!sent$).+/ })
      .waitFor()
    const { messages, pending } = await owner.sessions.get({ sessionId: conversationId })
    assert.equal(
      [
        ...messages.map((message) => message.userText),
        ...pending.map((message) => message.text),
      ].filter((text) => text === WEEK_HELPER_SAYS).length,
      writers.filter(([text]) => text === WEEK_HELPER_SAYS).length,
      "APPCHATS-004 turned-off-mid-session: turned off, the open page sends nothing more",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

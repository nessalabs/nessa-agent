import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { WEEK_HELPER, addWeekHelper, openWeekHelper } from "../week-helper.ts"
import { motionSettled } from "../pages/motion.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const long = (opening: string) =>
  `${opening}\n\n## How to work\n${"Read each chat and keep what was decided.\n".repeat(60)}That is all.`
const ASKED = long("Sum up what we decided this week.")
const OWN = long("Here is my own long note.")

export default story(
  {
    rule: "LONGMSG-001",
    scenario: "plugin-message-folds",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const { sessionId: conversationId } = await newChat(owner, {
      agent: "codex",
      approvalMode: "full",
    })
    await sendText(owner, conversationId, OWN)
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    await addWeekHelper(
      owner,
      page,
      abort,
      (ask) => ask.getByRole("switch").click(),
      ASKED,
    )
    const inside = await openWeekHelper(page, abort, conversationId)
    const own = page
      .locator('.workspace-message[data-role="user"]')
      .filter({ hasText: "Here is my own long note." })
    await own.waitFor()
    assert.match(
      await own.innerText(),
      /That is all\.$/,
      "LONGMSG-003: the person's own long message shows whole",
    )
    assert.equal(await own.locator("[data-long-message]").count(), 0)

    await inside.locator("#list").click()
    await inside
      .locator("#chats")
      .filter({ hasText: /^found 1$/ })
      .waitFor()
    await inside.locator("#send").click()
    const sent = page
      .locator('.workspace-message[data-role="user"]')
      .filter({ has: page.locator(`[data-message-plugin="${WEEK_HELPER}"]`) })
    await sent.waitFor()
    const bubble = sent.locator(".workspace-bubble")
    assert.equal(
      await bubble.innerText(),
      "Sum up what we decided this week. …",
      "LONGMSG-001: the plugin's long message shows its opening",
    )
    await waitFor(
      () => owner.sessions.get({ sessionId: conversationId }),
      ({ messages }) =>
        messages.some(
          (message) => message.plugin === WEEK_HELPER && message.status === "completed",
        ),
      abort,
      "the agent to answer the plugin",
    )
    await motionSettled(page, abort, "the answer to finish arriving")

    const control = sent.locator("[data-long-message] button")
    const before = await control.boundingBox()
    await control.click()
    await sent.getByRole("button", { name: "Show less" }).waitFor()
    await motionSettled(page, abort, "the message to finish opening")
    assert.equal(
      (await bubble.innerText()).trim(),
      ASKED,
      "LONGMSG-001: opened, it shows every word",
    )
    const after = await control.boundingBox()
    assert.ok(
      before && after && Math.abs(before.y - after.y) <= 2,
      `LONGMSG-002: the control stays where it was pressed, ${before?.y} then ${after?.y}`,
    )
    await control.click()
    await sent.getByRole("button", { name: "Show all" }).waitFor()
    assert.equal(await bubble.innerText(), "Sum up what we decided this week. …")
    assert.deepEqual(opened.errors(), [])
  },
)

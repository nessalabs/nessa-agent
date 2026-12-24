import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { AGENT, activity, appWorld } from "../apps.ts"
import { settled } from "../conversations.ts"
import { answerSetup } from "../pages/apps.ts"
import { messageHint } from "../pages/composer.ts"

const SIDE_CHAT = "side-chat"
const QUESTION = "Which test covers the retry?"

export default story(
  {
    rule: "SIDECHAT-001",
    scenario: "command-starts-a-side-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const chat = randomUUID()
    await owner.conversation.create({ conversationId: chat, agent: AGENT })
    await owner.conversation.submit(owner.conversation.prepare(chat, "Fix the retry."))
    assert.equal(await settled(owner, chat, "Fix the retry.", abort), "completed")
    const shipped = (await owner.apps.catalogue()).find((app) => app.appId === SIDE_CHAT)
    assert.ok(shipped, "SIDECHAT-001 ships-with-nessa")

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    await openSettings(page, abort, "Plugins")
    await page
      .locator(
        `[data-plugins-section="nessa"] [data-plugin="catalogue:${SIDE_CHAT}:${shipped.digest}"] [data-plugin-add]`,
      )
      .click()
    await page
      .locator('[data-setup-critical="chats.change.everywhere"]')
      .getByRole("switch")
      .click()
    await answerSetup(page, abort, SIDE_CHAT, true)
    await waitFor(
      () => activity(owner, SIDE_CHAT),
      (app) => app?.setup?.step === "live",
      abort,
      "Side chat to be set up",
    )
    await closeSettings(page, abort)

    const row = page.locator(`[data-session-row="${chat}"]`).first()
    await row.click()
    const panes = page.locator("article[data-pane-key]")
    const focused = page.locator(
      "[data-pane-focused] .desktop-composer [data-composer-field]",
    )
    await focused.waitFor()
    const chatPane = `article[data-pane-key="${await panes.first().getAttribute("data-pane-key")}"]`
    const before = await owner.conversation.read(chat)
    await page
      .locator(chatPane)
      .getByRole("button", { name: "Pane Actions" })
      .first()
      .click()
    await page.getByRole("menuitem", { name: "Start side chat" }).click()

    const { conversations } = await waitFor(
      () => owner.conversation.list(),
      (list) => list.conversations.length === 2,
      abort,
      "the side chat to be made",
    )
    const side = conversations.find((each) => each.conversationId !== chat)
    assert.ok(side)
    await waitFor(
      () => page.locator(`[data-app-pane="${SIDE_CHAT}"]`).count(),
      (count) => count === 0,
      abort,
      "SIDECHAT-001: the side chat to take the page's place",
    )
    assert.equal(
      await panes.count(),
      2,
      "SIDECHAT-001 command-starts-a-side-chat, APPREF-003 takes-the-pages-pane: the chat and its side chat are side by side",
    )
    await waitFor(
      () => focused.evaluate((field) => field === document.activeElement),
      (ready) => ready,
      abort,
      "SIDECHAT-001: the side chat's composer to have the keyboard",
    )
    await waitFor(
      () => messageHint(focused),
      (placeholder) => placeholder === "Ask something…",
      abort,
      "SIDECHAT-003 asks-first: the side chat's composer to ask for a question",
    )
    await page.keyboard.type(QUESTION)
    await page.keyboard.press("Enter")
    assert.equal(
      await settled(owner, side.conversationId, QUESTION, abort),
      "completed",
      "the side chat answers",
    )
    const { conversations: listed } = await owner.conversation.list()
    const titleOf = (id: string) =>
      listed.find((each) => each.conversationId === id)?.title
    assert.equal(
      titleOf(side.conversationId),
      `Side chat: ${titleOf(chat)}`,
      "SIDECHAT-001 named-after-its-chat",
    )
    const sideView = await owner.conversation.read(side.conversationId)
    assert.equal(sideView.sideOf, chat, "SIDECHAT-003 names-its-chat")
    const sidePane = page.locator("[data-pane-focused]")
    assert.equal(
      await sidePane.locator('[data-handoff], [data-role="user"]').count(),
      1,
      "SIDECHAT-003 only-its-own-messages: just the question",
    )
    const asked = page.getByText(QUESTION)
    assert.ok(
      (await page.locator("[data-pane-focused]").filter({ has: asked }).count()) > 0,
      "the side chat's pane shows the question",
    )
    assert.equal(
      await page.locator(`${chatPane}:not([data-pane-focused])`).count(),
      1,
      "SIDECHAT-001 first-chat-unchanged: the first chat's pane is still there",
    )
    assert.equal(
      await page.locator(chatPane).filter({ has: asked }).count(),
      0,
      "SIDECHAT-001 first-chat-unchanged: it does not show the side chat",
    )
    const after = await owner.conversation.read(chat)
    assert.deepEqual(
      after.messages.map((message) => message.userText),
      before.messages.map((message) => message.userText),
      "SIDECHAT-001 first-chat-unchanged",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

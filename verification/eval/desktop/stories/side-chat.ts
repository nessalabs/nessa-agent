import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { settled } from "../conversations.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { messageHint } from "../pages/composer.ts"

const QUESTION = "Which test covers the retry?"

export default story(
  {
    rule: "SIDECHAT-001",
    scenario: "opens-inside-its-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const chat = randomUUID()
    await newChat(owner, { sessionId: chat, agent: "codex" })
    await sendText(owner, chat, "Fix the retry.")
    assert.equal(await settled(owner, chat, "Fix the retry.", abort), "completed")

    const opened = await people.owner.window("chromium")
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    await page.locator(`[data-session-row="${chat}"]`).first().click()
    const pane = page.locator("article[data-pane-key]")
    const side = pane.getByRole("region", { name: "Side chat" })
    const field = side.locator("[data-composer-field]")
    const start = async () => {
      await pane.hover()
      await pane.getByRole("button", { name: "Pane actions" }).click()
      await page.getByRole("menuitem", { name: "Start side chat" }).click()
      await field.waitFor()
    }
    const before = await owner.sessions.get({ sessionId: chat })
    await start()
    assert.equal(await pane.count(), 1, "SIDECHAT-001 opens-inside-its-chat")
    await waitFor(
      () => field.evaluate((box) => box === document.activeElement),
      (ready) => ready,
      abort,
      "SIDECHAT-001: the side chat's composer to have the keyboard",
    )
    await waitFor(
      () => messageHint(field),
      (hint) => hint === "Ask something…",
      abort,
      "SIDECHAT-003 asks-first: the side chat's composer to ask for a question",
    )
    const { sideSession: sideChat } = await owner.sessions.get({ sessionId: chat })
    assert.ok(sideChat, "SIDECHAT-001: the chat's view names its side chat")
    await page.keyboard.type(QUESTION)
    await page.keyboard.press("Enter")
    assert.equal(await settled(owner, sideChat, QUESTION, abort), "completed")
    await side.getByText(QUESTION).waitFor()
    assert.equal(
      await side.locator('[data-handoff], [data-role="user"]').count(),
      1,
      "SIDECHAT-003 only-its-own-messages: just the question",
    )
    const sideView = await owner.sessions.get({ sessionId: sideChat })
    assert.equal(sideView.sideOf, chat, "SIDECHAT-003 names-its-chat")
    const after = await owner.sessions.get({ sessionId: chat })
    assert.deepEqual(
      after.messages.map((message) => message.userText),
      before.messages.map((message) => message.userText),
      "SIDECHAT-001 first-chat-unchanged",
    )
    assert.deepEqual(
      (await owner.sessions.list()).items.map(({ sessionId }) => sessionId),
      [chat],
      "SIDECHAT-002 not-listed",
    )
    assert.equal(await page.locator(`[data-session-row="${sideChat}"]`).count(), 0)

    await page.reload()
    await side.getByText(QUESTION).waitFor()
    await side.getByRole("button", { name: "Close side chat" }).click()
    await side.waitFor({ state: "detached" })
    assert.equal(
      (await owner.sessions.get({ sessionId: chat })).sideSession,
      undefined,
      "SIDECHAT-001 close-deletes: the chat names no side chat",
    )
    await assert.rejects(
      owner.sessions.get({ sessionId: sideChat }),
      "SIDECHAT-001 close-deletes: the side chat is gone",
    )
    await start()
    const next = await owner.sessions.get({ sessionId: chat })
    assert.ok(
      next.sideSession && next.sideSession !== sideChat,
      "a new side chat starts empty",
    )
    assert.equal(await side.getByText(QUESTION).count(), 0)
    assert.deepEqual(opened.errors(), [])
  },
)

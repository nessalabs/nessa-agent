import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { settled } from "../conversations.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { messageHint } from "../pages/composer.ts"

const QUESTION = "Which test covers the retry?"
const ASK = {
  question: "Run the retry test now?",
  choices: [
    { label: "Run it", consequence: "It takes a minute.", undo: "easy" },
    { label: "Leave it", consequence: "Nothing runs.", undo: "easy" },
  ],
  recommended: 0,
  reason: "It covers the change.",
}
const ACCESS = { access: "auto", reason: "The test tool installs outside." } as const

export default story(
  {
    rule: "SIDECHAT-001",
    scenario: "opens-inside-its-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = randomUUID()
    await newChat(owner, { sessionId: chat, agent: "codex", approvalMode: "ask" })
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

    const codex = world.agent("codex")
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask owner for a decision",
          call: { server: "nessa-agents", tool: "ask_owner", arguments: ASK },
        },
        { do: "text", chunks: ["Waiting on your decision."] },
        { do: "end" },
      ],
    })
    await sendText(owner, sideChat, "Ask me before you run it.")
    await side.locator("[data-owner-ask-decide]").click()
    const decision = page.locator("[data-decisions-decide]")
    await decision.getByText(ASK.reason).waitFor()
    assert.equal(
      (await owner.sessions.list()).items.some(({ ask }) => ask !== undefined),
      false,
      "SIDECHAT-002 asks-inside: no list row carries the question",
    )
    await page.locator("[data-decisions-send]").click()
    assert.equal(await settled(owner, sideChat, "Run it", abort), "completed")
    await side.locator("[data-owner-ask]").waitFor({ state: "detached" })
    assert.equal(
      (await owner.sessions.get({ sessionId: sideChat })).sideAsk,
      undefined,
      "SIDECHAT-002 asks-inside: answered, it stops waiting",
    )
    await page.keyboard.press("Escape")
    await page.locator("[data-decisions-view]").waitFor({ state: "detached" })

    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Request access",
          call: { server: "nessa-agents", tool: "request_access", arguments: ACCESS },
        },
        { do: "text", chunks: ["Waiting for access."] },
        { do: "end" },
      ],
    })
    await sendText(owner, sideChat, "Ask for access first.")
    await side
      .locator(`[data-access-request="${ACCESS.access}"]`)
      .getByRole("button", { name: "Approve", exact: true })
      .click()
    assert.equal(await settled(owner, sideChat, "Approve", abort), "completed")
    assert.deepEqual(
      await Promise.all(
        [sideChat, chat].map(
          async (sessionId) => (await owner.sessions.get({ sessionId })).approvalMode,
        ),
      ),
      [ACCESS.access, "ask"],
      "SIDECHAT-002 asks-inside: only the side chat got the access",
    )

    await codex.queueTurn({ steps: [{ do: "wait-cancel" }] })
    await sendText(owner, sideChat, "Run them all.")
    await side.getByRole("button", { name: "Stop", exact: true }).click()
    assert.equal(
      await settled(owner, sideChat, "Run them all.", abort),
      "cancelled",
      "SIDECHAT-001 works-inside: Stop stops the side chat's turn",
    )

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

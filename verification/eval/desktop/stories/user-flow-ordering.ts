import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { sendAndExpectReply } from "../pages/workspace.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { messageText } from "../pages/composer.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"

export default story(
  {
    rule: "FLOWORDER-001",
    scenario: "cross-chat-drafts-and-in-flight-sends-preserve-ownership",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, agents, abort }) => {
    const window = await people.owner.window("chromium", { host: "desktop" })
    const client = await people.owner.app()
    const { page } = window

    const chatA = randomUUID()
    const chatB = randomUUID()
    for (const [chat, opening] of [
      [chatA, "open chat A"],
      [chatB, "open chat B"],
    ] as const) {
      await newChat(client, { sessionId: chat, agent: "codex" })
      await agents.codex.queueTurn({
        steps: [{ do: "text", chunks: [`${opening} ready`] }, { do: "end" }],
      })
      await sendText(client, chat, opening)
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: chat })).messages.some(
            (msg) => msg.userText === opening && msg.status === "completed",
          ),
        (done) => done,
        abort,
        `${opening} turn to complete`,
      )
    }

    await waitFor(
      () => page.locator("[data-workspace]").count(),
      (count) => count === 1,
      abort,
      "desktop workspace to mount",
    )
    await waitFor(
      async () =>
        (await chatRow(page, chatA).count()) === 1 &&
        (await chatRow(page, chatB).count()) === 1,
      (ready) => ready,
      abort,
      "both conversations to appear in sidebar",
    )

    await chatRow(page, chatA).first().click()
    await sendAndExpectReply(
      page,
      agents.codex,
      "turn in chat A",
      "reply in chat A",
      abort,
    )
    await waitFor(
      async () => {
        const view = await client.sessions.get({ sessionId: chatA })
        return view.messages.some(
          (msg) => msg.userText === "turn in chat A" && msg.status === "completed",
        )
      },
      (done) => done,
      abort,
      "chat A turn to complete on gateway",
    )

    await chatRow(page, chatB).first().click()
    const draftB = "unsent draft owned by chat B"
    const field = page.locator(`${FOCUSED_PANE} [data-composer-field]`).first()
    await waitFor(
      () => field.count(),
      (count) => count === 1,
      abort,
      "composer textarea to mount in chat B",
    )
    await field.fill(draftB)

    await chatRow(page, chatA).first().click()
    await sendAndExpectReply(
      page,
      agents.codex,
      "second turn in chat A",
      "second reply in chat A",
      abort,
    )
    await waitFor(
      async () => {
        const view = await client.sessions.get({ sessionId: chatA })
        return view.messages.some(
          (msg) => msg.userText === "second turn in chat A" && msg.status === "completed",
        )
      },
      (done) => done,
      abort,
      "second turn in chat A to complete",
    )

    await chatRow(page, chatB).first().click()
    await waitFor(
      async () => ((await field.count()) > 0 ? messageText(field) : null),
      (value) => value === draftB,
      abort,
      "chat B draft to remain intact after sending and clearing chat A",
    )

    assert.deepEqual(window.errors(), [])
  },
)

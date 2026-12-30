import assert from "node:assert/strict"
import type { Page } from "playwright"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { STEP_MS, replyText, seedConversation, waitForTurn } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"

const show = (args: Record<string, unknown>) => ({
  do: "tool" as const,
  title: "Show a view",
  call: { server: "nessa-agents", tool: "show_view", arguments: args },
})
const message = (text: string, more: Record<string, unknown> = {}) =>
  show({
    kind: "message",
    message: { to: "Mia", text },
    actions: [
      { id: "send", label: "Send", answer: "Send it." },
      { id: "check", label: "Check it", answer: "Check my wording." },
    ],
    fallback: "A message to Mia is ready.",
    ...more,
  })
const says = (text: string) => ({ do: "text" as const, chunks: [text] })
const end = { do: "end" as const }

export default story(
  {
    rule: "CHATVIEW-019",
    scenario: "edited-message-reaches-the-agent",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed edited message chat",
      abort,
    )
    const title = "Edited message chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const window = hostWindow.page
    await openChat(window, conversationId)
    const { panel, errors } = await openPanel(window, world.gateway, title)

    const turnsNow = async () => {
      const { messages } = await client.sessions.get({ sessionId: conversationId })
      return new Set(messages.map((each) => each.turnId))
    }
    const wordsOnCard = async () => {
      const { messages } = await client.sessions.get({ sessionId: conversationId })
      return messages.flatMap(({ views }) => views ?? [])[0]?.words
    }
    const field = (page: Page) =>
      page.getByRole("textbox", { name: "Message to Mia", exact: true })
    const reads = (page: Page, text: string) =>
      waitFor(
        () => field(page).inputValue({ timeout: STEP_MS }),
        (shown) => shown === text,
        abort,
        `${page === panel ? "the panel" : "the main window"} to show “${text}”`,
      )
    const press = (page: Page, name: string) =>
      page
        .locator("[data-view]")
        .getByRole("button", { name, exact: true })
        .click({ timeout: STEP_MS })
    const answered = (known: ReadonlySet<string>, text: string) =>
      waitForTurn(client, conversationId, known, text, abort, `the turn for “${text}”`)

    try {
      await kiro.queueTurn({ steps: [message("Running late!"), says("Ready."), end] })
      const start = await turnsNow()
      await sendText(client, conversationId, "tell Mia I am late")
      const first = await answered(start, "tell Mia I am late")
      const viewId = first.turn.views?.[0]?.viewId
      assert.ok(viewId)
      await reads(panel, "Running late!")
      await reads(window, "Running late!")

      await kiro.queueTurn({ steps: [says("Heard: ${prompt.text}"), end] })
      const mine = "Ten minutes late.\nStart without me!"
      await field(panel).click({ timeout: STEP_MS })
      await panel.keyboard.press("ControlOrMeta+a")
      await panel.keyboard.type("Ten minutes late.")
      await panel.keyboard.press("Enter")
      await panel.keyboard.type("Start without me!")
      await reads(panel, mine)
      await reads(window, "Running late!")
      const beforeCheck = await turnsNow()
      await press(panel, "Check it")
      const checked = await answered(beforeCheck, "Check my wording.")
      assert.deepEqual(checked.turn.press, { viewId, version: "1.0", action: "check" })
      assert.equal(await wordsOnCard(), mine)
      const heard = replyText(checked.turn)
      assert.ok(heard.includes("Start without me!"), heard)
      await reads(window, mine)
      await reads(panel, mine)
      await panel
        .getByRole("button", { name: "Undo changes" })
        .waitFor({ state: "hidden", timeout: STEP_MS })

      await field(window).fill("Late, sorry.", { timeout: STEP_MS })
      await kiro.queueTurn({
        steps: [
          message("I will be ten minutes late.", { viewId, ifRevision: 1 }),
          says("More formal now."),
          end,
        ],
      })
      const beforeFormal = await turnsNow()
      await sendText(client, conversationId, "make it formal")
      await answered(beforeFormal, "make it formal")
      await reads(panel, "I will be ten minutes late.")
      await window.getByText("The message changed").waitFor({ timeout: STEP_MS })
      await reads(window, "Late, sorry.")

      await kiro.queueTurn({ steps: [says("Sent."), { do: "wait-cancel" }] })
      const beforeSend = await turnsNow()
      await press(window, "Send")
      const chose = "You chose Send: “Late, sorry.”"
      await panel.getByText(chose).waitFor({ timeout: STEP_MS })
      await window.getByText(chose).waitFor({ timeout: STEP_MS })
      const { messages } = await client.sessions.get({ sessionId: conversationId })
      const sent = messages.find((each) => !beforeSend.has(each.turnId))
      assert.equal(sent?.press?.action, "send")
      assert.equal(await wordsOnCard(), "Late, sorry.")
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
      await hostWindow.close()
    }
  },
)

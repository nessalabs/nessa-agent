import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { sendText } from "../../src/client-steps.ts"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText, seedConversation, waitForTurn } from "../../turns/turns.ts"

const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"
const FIRST = "Ship the first build today?"
const THIRD = "Which builds are old?"
const SECOND = "Delete the old builds?"

const choice = (label: string) => ({
  label,
  consequence: `${label}, then carry on.`,
  undo: "easy" as const,
})

export default story(
  {
    rule: "DSET-011",
    scenario: "late-panel-press-answers-nothing",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed late answer chat",
      abort,
    )
    const title = "Late answer chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const view = () => client.sessions.get({ sessionId: conversationId })
    const waiting = async () =>
      (await client.sessions.list()).items.find(
        (each) => each.sessionId === conversationId,
      )?.ask
    const asks = async (question: string) => {
      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask owner for a decision",
            call: {
              server: "nessa-agents",
              tool: "ask_owner",
              arguments: {
                question,
                choices: [choice("Yes"), choice("No")],
                recommended: 0,
                reason: "Every check passed.",
              },
            },
            save: "asked",
          },
          { do: "text", chunks: ["Waiting on your decision."] },
          { do: "end" },
        ],
      })
      const seen = new Set((await view()).messages.map((each) => each.turnId))
      const prompt = `ask: ${question}`
      await sendText(client, conversationId, prompt)
      await waitForTurn(client, conversationId, seen, prompt, abort, "the ask turn")
      const ask = await waitFor(
        waiting,
        (current) => current?.question === question,
        abort,
        "the row to carry the ask",
      )
      assert.ok(ask)
      return ask.askId
    }

    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const panel = await hostWindow.page.context().newPage()
    const errors: string[] = []
    panel.on("pageerror", (error) => errors.push(error.message))
    let behind = false
    const held: (() => void)[] = []
    const presses: { readonly ifAskId?: string }[] = []
    try {
      await panel.routeWebSocket(
        /\/(?:browser\/session|connection)(?:\?|$)/,
        (socket) => {
          const server = socket.connectToServer()
          socket.onMessage((raw) => {
            const frame = JSON.parse(String(raw))
            if (frame.method === "sessions.send" || frame.method === "sessions.steer")
              presses.push(frame.params)
            server.send(raw)
          })
          server.onMessage((raw) => {
            if (behind && JSON.parse(String(raw)).type !== "res")
              held.push(() => socket.send(raw))
            else socket.send(raw)
          })
        },
      )
      await panel.setViewportSize({ width: 420, height: 760 })
      await panel.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential,
        panel: true,
      })
      await panel.goto(`${new URL(hostWindow.page.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      await panel.locator(PANEL_MESSAGES).click({ timeout: STEP_MS })
      await panel
        .locator(PANEL_LIST_ROW)
        .filter({ hasText: title })
        .first()
        .click({ timeout: STEP_MS })

      const first = await asks(FIRST)
      const card = (question: string) => panel.getByRole("group", { name: question })
      const option = (question: string, label: string) =>
        card(question)
          .getByRole("button", { disabled: false })
          .filter({ has: panel.locator("b", { hasText: new RegExp(`^${label}$`) }) })
      await option(FIRST, "Yes").waitFor({ timeout: STEP_MS })

      behind = true
      const second = await asks(SECOND)
      const before = (await view()).messages.length
      await option(FIRST, "Yes").click({
        timeout: STEP_MS,
      })
      await waitFor(
        async () => presses.length,
        (count) => count === 1,
        abort,
        "the late press to reach the gateway",
      )
      await card(FIRST)
        .getByText("This question is no longer waiting.")
        .waitFor({ timeout: STEP_MS })
      await panel
        .getByText("That question is no longer waiting")
        .first()
        .waitFor({ timeout: STEP_MS })
      assert.equal(presses[0]?.ifAskId, first)
      assert.equal((await waiting())?.askId, second)
      assert.equal((await view()).messages.length, before)

      behind = false
      for (const send of held.splice(0)) send()
      await card(SECOND).waitFor({ timeout: STEP_MS })
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Kept them."] }, { do: "end" }],
      })
      const seen = new Set((await view()).messages.map((each) => each.turnId))
      behind = true
      await option(SECOND, "No").click({
        timeout: STEP_MS,
      })
      const folded = (question: string) =>
        panel
          .locator("[data-message-answer]")
          .filter({ has: panel.getByRole("button", { name: question }) })
      await folded(SECOND).waitFor({ timeout: STEP_MS })
      assert.equal(await folded(SECOND).getByRole("listitem").count(), 1)
      behind = false
      for (const send of held.splice(0)) send()
      const answered = await waitForTurn(
        client,
        conversationId,
        seen,
        "No",
        abort,
        "the answer to the question on screen",
      )
      assert.match(replyText(answered.turn), /Kept them\./)
      assert.equal(presses[1]?.ifAskId, second)
      const outcome = await waitFor(
        async () =>
          (await client.sessions.listDecisions({ sessionId: conversationId })).items.find(
            (each) => each.ask.askId === second,
          )?.outcome,
        (found) => found?.state === "decided",
        abort,
        "the second question to be settled",
      )
      assert.equal(outcome?.settledBy, "pill")

      await asks(THIRD)
      await option(THIRD, "Yes").waitFor({ timeout: STEP_MS })
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Older than May."] }, { do: "end" }],
      })
      behind = true
      const box = panel.getByRole("textbox", { name: "Message" })
      await box.click({ timeout: STEP_MS })
      await panel.keyboard.type("Any from before May")
      await panel.keyboard.press("Enter")
      await folded(THIRD).getByText("Any from before May").waitFor({ timeout: STEP_MS })
      behind = false
      for (const send of held.splice(0)) send()
      await panel.getByText("Older than May.").waitFor({ timeout: STEP_MS })
      for (const question of [SECOND, THIRD])
        assert.equal(await folded(question).count(), 1)
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
      await hostWindow.close()
    }
  },
)

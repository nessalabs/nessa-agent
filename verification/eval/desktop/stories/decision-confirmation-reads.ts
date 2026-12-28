import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../../turns/pages/chat.ts"
import { seedConversation, STEP_MS } from "../../turns/turns.ts"
import { sendText } from "../../src/client-steps.ts"

type Held = {
  readonly id: string
  readonly decided: boolean
  readonly pass: () => void
  readonly fail: () => void
}

export default story(
  {
    rule: "MODEL-080",
    scenario: "answer-delivery",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page
    let watched: string | undefined
    let askId: string | undefined
    let holding = false
    const answers: string[] = []
    const lost = new Set<string>()
    const asked: string[] = []
    const out = new Map<string, (raw: string) => void>()
    const held = new Map<string, Held>()
    const failing = new Set<string>()
    await page.routeWebSocket(/\/(?:browser\/session|connection)(?:\?|$)/, (socket) => {
      const server = socket.connectToServer()
      socket.onMessage((raw) => {
        const frame = JSON.parse(String(raw))
        if (frame.params?.sessionId === watched) {
          if (frame.method === "sessions.send" && frame.params.ifAskId) {
            answers.push(frame.params.turnId)
            lost.add(frame.id)
          }
          if (frame.method === "sessions.listDecisions" && holding) {
            if (failing.size > 0) failing.add(frame.id)
            asked.push(frame.id)
            out.set(frame.id, (text) => socket.send(text))
          }
        }
        server.send(raw)
      })
      server.onMessage((raw) => {
        const frame = JSON.parse(String(raw))
        if (frame.type === "res" && lost.delete(frame.id)) {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: false,
              error: { code: "submission_unresolved", message: "submission_unresolved" },
            }),
          )
          return
        }
        const reply = frame.type === "res" ? out.get(frame.id) : undefined
        if (!reply) {
          socket.send(raw)
          return
        }
        out.delete(frame.id)
        const fail = () =>
          reply(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: false,
              error: { code: "busy", message: "refresh failed" },
            }),
          )
        if (failing.has(frame.id)) {
          fail()
          return
        }
        held.set(frame.id, {
          id: frame.id,
          decided:
            frame.ok === true &&
            frame.payload.items.some(
              (one: { ask: { askId: string }; outcome?: { state: string } }) =>
                one.ask.askId === askId && one.outcome?.state === "decided",
            ),
          pass: () => reply(String(raw)),
          fail,
        })
      })
    })
    await page.reload({ waitUntil: "domcontentloaded" })

    for (const order of ["answer first", "failure first"] as const) {
      const { conversationId } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        `Decide with a lost acknowledgement, ${order}`,
        abort,
      )
      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask for a decision",
            call: {
              server: "nessa-agents",
              tool: "ask_owner",
              arguments: {
                question: `Keep the format (${order})?`,
                choices: [
                  { label: "Keep it", consequence: "The format stays the same." },
                  { label: "Change it", consequence: "The format changes." },
                ],
                recommended: 0,
                reason: "Keep the scripts working.",
              },
            },
          },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, "Ask me about the format")
      const waiting = await waitFor(
        () => client.sessions.listDecisions({ sessionId: conversationId }),
        ({ items: decisions }) => decisions.some(({ outcome }) => !outcome),
        abort,
        "the ask to wait on the person",
      )
      askId = waiting.items[0].ask.askId
      await codex.queueTurn({ steps: [{ do: "text", chunks: ["Kept."] }, { do: "end" }] })
      watched = conversationId
      answers.length = 0
      asked.length = 0
      held.clear()
      out.clear()
      const pane = page.locator(chat.focusedPane)
      await openChat(page, conversationId)
      await pane.locator("[data-chat-context-button]").click({ timeout: STEP_MS })
      await pane
        .locator('[data-chat-context-open="decisions"]')
        .click({ timeout: STEP_MS })
      const dialog = page.locator("[data-decisions-dialog]")
      await dialog.locator("[data-decisions-choice]").first().click({ timeout: STEP_MS })
      holding = true
      await dialog.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await waitFor(
        () => client.sessions.listDecisions({ sessionId: conversationId }),
        ({ items: decisions }) =>
          decisions.some(
            ({ ask, outcome }) => ask.askId === askId && outcome?.state === "decided",
          ),
        abort,
        "the gateway to record the answer",
      )
      const split = await waitFor(
        () => {
          const confirming = asked.findIndex((id) => held.get(id)?.decided)
          const newer = asked.slice(confirming + 1).filter((id) => held.has(id))
          return confirming < 0 || newer.length === 0 ? undefined : { confirming, newer }
        },
        (found) => found !== undefined,
        abort,
        "a confirming read overtaken by a newer read",
      )
      assert.ok(split)
      const confirmation = held.get(asked[split.confirming])
      assert.ok(confirmation)
      for (const id of asked.slice(0, split.confirming)) held.get(id)?.pass()
      const failNewer = () => {
        for (const id of asked.slice(split.confirming + 1)) {
          failing.add(id)
          held.get(id)?.fail()
        }
      }
      if (order === "answer first") {
        confirmation.pass()
        failNewer()
      } else {
        failNewer()
        confirmation.pass()
      }
      const detail = dialog.locator(`[data-decision-detail="${askId}"]`)
      await detail
        .locator('.decisions-dialog-state[data-state="decided"]')
        .waitFor({ timeout: STEP_MS })
      await dialog.locator("[data-decisions-failed]").waitFor({ timeout: STEP_MS })
      await detail
        .locator('.decisions-dialog-state[data-state="decided"]')
        .waitFor({ timeout: STEP_MS })
      assert.equal(answers.length, 1)
      const after = await client.sessions.get({ sessionId: conversationId })
      assert.equal(
        after.messages.filter(({ turnId: executionId }) => executionId === answers[0])
          .length,
        1,
        "one answer reached the chat",
      )
      holding = false
      watched = undefined
      failing.clear()
      held.clear()
      out.clear()
      await page.keyboard.press("Escape")
      await dialog.waitFor({ state: "detached", timeout: STEP_MS })
    }
  },
)

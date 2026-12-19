import assert from "node:assert/strict"
import type { WebSocketRoute } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"
import { chatRow } from "../pages/rows.ts"

const CHAT_ID = "33333333-4444-4555-8666-777777777772"
const ASK_ID = "a".repeat(32)
const GRANT_ID = "11111111-1111-4111-8111-111111111111"
const FILE_TEXT = "fn handle(event: Event) { write_in_one_transaction(event) }"

const CARD = `[data-owner-ask="${ASK_ID}"]`
const VIEW_TOGGLE = "[data-decisions-view] [data-decision-talk]"

type RealtimeEvent = {
  readonly type?: string
  readonly item?: {
    readonly type?: string
    readonly output?: string
    readonly content?: readonly { readonly text?: string }[]
  }
}

export default story(
  {
    rule: "DVOICE-006",
    scenario: "icon-toggle-and-key",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const ask = {
      askId: ASK_ID,
      question: "Retry failed Stripe webhooks in place, or through a queue?",
      choices: [
        { label: "Retry in place", consequence: "The handler tries three times." },
        {
          label: "Add a retry queue",
          consequence: "Failed events wait and replay.",
          undo: "easy",
        },
      ],
      recommended: 1,
      reason: "refunds arrived before their charges.",
      askedAtMs: 1_500,
      autoPick: "allowed",
    }
    const listed = (withAsk: boolean) => ({
      conversationId: CHAT_ID,
      title: "Billing webhooks",
      preview: "Asked about retries",
      createdAtMs: 1_000,
      updatedAtMs: 2_000,
      running: false,
      archived: false,
      ...(withAsk ? { ask } : {}),
    })
    const view = {
      conversationId: CHAT_ID,
      revision: "1",
      serverNowMs: now(),
      messages: [],
      pending: [],
      tools: [],
      artifacts: [],
      artifactsTotal: 0,
      notes: [],
      unreadable: [],
      unreadableTruncated: false,
      handoffs: [],
      permissions: [],
      questions: [],
      capabilities: {
        queue: true,
        steer: true,
        resume: true,
        permissions: true,
        imageInput: false,
        agentFeatures: {
          permissionDenial: "supported_for_offered_permission_reviews",
          nativeHookSuppression: "unknown",
          nativeHooks: "off",
          compactionReporting: "unsupported_not_implemented",
          modelSwitchReporting: "unsupported_not_implemented",
          permissionDeferral: "unsupported_not_implemented",
          elicitationForwarding: "unknown",
          preToolPolicy: "unknown",
          policyEndTurn: "unknown",
          policyCloseSession: "unknown",
          incomingElicitation: "unknown",
        },
      },
      lifecycle: { phase: "attached" },
      truncated: false,
      earlier: false,
      queueComplete: true,
      transcriptState: "complete",
      title: "Billing webhooks",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
      model: "claude-sonnet-5",
    }

    const startCalls: Record<string, unknown>[] = []
    const pauses: Record<string, unknown>[] = []
    const reads: Record<string, unknown>[] = []
    const agentMessages: string[] = []
    const realtime: RealtimeEvent[] = []
    let voice = null as WebSocketRoute | null
    let relist = null as ((withAsk: boolean) => void) | null
    let subscriptions = 0

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      desktopHost: true,
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "conversation.read",
        "conversation.subscribe",
        "conversation.decisions",
        "conversation.pauseAutoPick",
        "conversation.send",
        "conversation.steer",
        "conversation.message",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "voice.startCall",
        "voice.read",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
      ],
      beforeGoto: async (page) => {
        await page.routeWebSocket(/\/voice-scripted/, (ws) => {
          voice = ws
          ws.onMessage((raw) => {
            try {
              realtime.push(JSON.parse(String(raw)) as RealtimeEvent)
            } catch {
              return
            }
          })
          ws.send(JSON.stringify({ type: "session.created" }))
        })
      },
      handle: (method, params, _socket, emitEvent) => {
        if (method === "conversation.subscribeList") {
          subscriptions += 1
          const subscriptionId = String(subscriptions)
          relist = (withAsk) =>
            emitEvent("conversation.listed", {
              subscriptionId,
              replace: true,
              conversations: [listed(withAsk)],
              removed: [],
              complete: true,
              serverNowMs: now(),
            })
          queueMicrotask(() => relist?.(true))
          return { ok: true, payload: { subscriptionId } }
        }
        if (method === "conversation.read") return { ok: true, payload: view }
        if (method === "conversation.decisions")
          return {
            ok: true,
            payload: {
              decisions: [
                startCalls.length > 0
                  ? { ask, autoPickPaused: true }
                  : { ask, autoPickDueAtMs: now() + 600_000 },
              ],
              complete: true,
            },
          }
        if (method === "conversation.pauseAutoPick") {
          pauses.push(params)
          return { ok: true, payload: { applied: true } }
        }
        if (method === "conversation.subscribe") {
          subscriptions += 1
          const subscriptionId = String(subscriptions)
          queueMicrotask(() =>
            emitEvent("conversation.view", {
              subscriptionId,
              cursor: { incarnation: "eval", position: "1" },
              view,
            }),
          )
          return { ok: true, payload: { subscriptionId } }
        }
        if (
          method === "conversation.send" ||
          method === "conversation.steer" ||
          method === "conversation.message"
        ) {
          agentMessages.push(method)
          return { ok: false, error: { code: "invalid_request", message: "not here" } }
        }
        if (method === "voice.status")
          return { ok: true, payload: { keySaved: true, model: "gpt-realtime" } }
        if (method === "voice.startCall") {
          startCalls.push(params)
          const wsOrigin = new URL(baseWindow.page.url()).origin.replace(/^http/, "ws")
          return {
            ok: true,
            payload: {
              transport: "scripted",
              callUrl: `${wsOrigin}/voice-scripted`,
              clientSecret: `eval-secret-${startCalls.length}`,
              expiresAt: now() + 60_000,
              model: "gpt-realtime",
              grantId: GRANT_ID,
            },
          }
        }
        if (method === "voice.read") {
          reads.push(params)
          return { ok: true, payload: { text: FILE_TEXT } }
        }
        return undefined
      },
    })

    const toolCall = (name: string, callId: string, given: Record<string, unknown>) =>
      voice?.send(
        JSON.stringify({
          type: "response.done",
          response: {
            status: "completed",
            output: [
              {
                type: "function_call",
                name,
                call_id: callId,
                arguments: JSON.stringify(given),
              },
            ],
          },
        }),
      )
    const outputs = () =>
      realtime.flatMap((event) =>
        event.item?.type === "function_call_output" ? [event.item.output ?? ""] : [],
      )
    const told = () =>
      realtime.flatMap((event) =>
        event.type === "conversation.item.create" && event.item?.type === "message"
          ? [event.item.content?.[0]?.text ?? ""]
          : [],
      )

    try {
      const { page } = scripted
      const row = chatRow(page, CHAT_ID).first()
      await waitFor(
        () => row.count(),
        (count) => count === 1,
        abort,
        "chat row to list",
      )
      await row.click()

      await waitFor(
        () => page.locator(`${CARD} [data-auto-pick-line="due"]`).count(),
        (count) => count === 1,
        abort,
        "the chat's decision pill to say auto-pick is due",
      )
      await page.locator(`${CARD} [data-owner-ask-decide]`).click()
      const viewToggle = page.locator(VIEW_TOGGLE)
      await waitFor(
        () => viewToggle.count(),
        (count) => count === 1,
        abort,
        "the decision pill to offer the call icon",
      )
      assert.equal(await viewToggle.getAttribute("aria-label"), "Talk it through")
      assert.deepEqual(pauses, [], "nothing is paused before the call")

      await viewToggle.click()
      await waitFor(
        () => viewToggle.getAttribute("aria-pressed"),
        (pressed) => pressed === "true",
        abort,
        "the icon to turn on once the call is listening",
      )
      assert.deepEqual(startCalls, [{ conversationId: CHAT_ID, askId: ASK_ID }])
      await waitFor(
        () =>
          page.locator('[data-decisions-view] [data-auto-pick-line="paused"]').count(),
        (count) => count === 1,
        abort,
        "the page to show auto-pick paused once the call is on",
      )
      assert.deepEqual(told(), [], "a decision call is handed no chat of its own")
      assert.deepEqual(
        pauses,
        [],
        "the gateway pauses auto-pick as it starts the call, not the window",
      )

      toolCall("read_file", "call-read", { path: "billing/webhook.rs" })
      await waitFor(
        () => outputs(),
        (said) => said.includes(FILE_TEXT),
        abort,
        "the read to come back to the voice through the call's grant",
      )
      assert.deepEqual(reads, [
        {
          grantId: GRANT_ID,
          tool: "read_file",
          arguments: { path: "billing/webhook.rs" },
        },
      ])

      toolCall("send_to_agent", "call-send", {})
      toolCall("pick_choice", "call-pick", { choice: 2 })
      await waitFor(
        () => outputs(),
        (said) => said.includes("filled") && said.includes("unknown_tool"),
        abort,
        "the pick to fill the answer and the agent message to be refused",
      )

      const picked = page.locator('[data-decisions-option="Add a retry queue"]')
      await waitFor(
        () => picked.locator("[data-decisions-from-call]").count(),
        (count) => count === 1,
        abort,
        "Decisions to show the call's pick as the person's draft",
      )
      assert.equal(
        await page.locator(VIEW_TOGGLE).getAttribute("aria-pressed"),
        "true",
        "the same call shows on in the decision pill",
      )
      assert.deepEqual(agentMessages, [], "nothing reached the agent")

      relist?.(false)
      await waitFor(
        () => told(),
        (said) => said.some((text) => text.startsWith("Decided:")),
        abort,
        "the voice to be told the ask was answered elsewhere",
      )
      voice?.send(
        JSON.stringify({ type: "response.done", response: { status: "completed" } }),
      )
      await waitFor(
        () => realtime.length,
        (count) => count > 0,
        abort,
        "the voice to say it was decided",
      )
      assert.equal(told().filter((text) => text.startsWith("Decided:")).length, 1)
      await waitFor(
        async () =>
          page.evaluate(
            () =>
              document.querySelectorAll('[data-decision-talk][aria-pressed="true"]')
                .length,
          ),
        (count) => count === 0,
        abort,
        "the call to end once the voice said it was decided",
      )
      assert.deepEqual(agentMessages, [], "nothing reached the agent")
      assert.deepEqual(pauses, [], "the window never pauses or resumes auto-pick itself")
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }
    assert.deepEqual(baseWindow.errors(), [])
  },
)

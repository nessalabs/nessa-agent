import assert from "node:assert/strict"
import type { WebSocketRoute } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const CHAT_EASY = "33333333-4444-4555-8666-777777777771"
const CHAT_COSTLY = "33333333-4444-4555-8666-777777777772"
const CHAT_ELSEWHERE = "33333333-4444-4555-8666-777777777773"
const ASK_EASY = "a".repeat(32)
const ASK_COSTLY = "b".repeat(32)
const ASK_ELSEWHERE = "c".repeat(32)
const GRANT_ID = "11111111-1111-4111-8111-111111111111"
const FILE_TEXT = "fn handle(event: Event) { write_in_one_transaction(event) }"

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
    rule: "DVOICE-003",
    scenario: "queue-voice-session-easy-send-costly-fill-undo-and-lease",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const easyAsk = {
      askId: ASK_EASY,
      question: "Retry failed Stripe webhooks in place, or through a queue?",
      choices: [
        {
          label: "Retry in place",
          consequence: "The handler tries three times.",
          undo: "costly",
        },
        {
          label: "Add a retry queue",
          consequence: "Failed events wait and replay.",
          undo: "easy",
        },
      ],
      recommended: 1,
      reason: "refunds arrived before their charges.",
      askedAtMs: 1_500,
      shownAtMs: 1_500,
      autoPick: "allowed",
    }
    const costlyAsk = {
      askId: ASK_COSTLY,
      question: "Drop the legacy billing table now?",
      choices: [
        {
          label: "Drop legacy table",
          consequence: "Removes historical rows.",
          undo: "no",
        },
        {
          label: "Keep table",
          consequence: "Keeps extra storage.",
          undo: "costly",
        },
      ],
      recommended: 1,
      reason: "table is still referenced by backfill jobs.",
      askedAtMs: 1_600,
      shownAtMs: 1_600,
    }
    const elsewhereAsk = {
      askId: ASK_ELSEWHERE,
      question: "Enable verbose webhook logging?",
      choices: [
        { label: "Enable verbose logs", consequence: "Logs payloads.", undo: "easy" },
        { label: "Keep quiet logs", consequence: "Logs ids only.", undo: "easy" },
      ],
      recommended: 0,
      reason: "helps inspect ordering.",
      askedAtMs: 1_700,
      shownAtMs: 1_700,
    }

    const asksByChat = new Map<string, Record<string, unknown> | undefined>([
      [CHAT_EASY, easyAsk],
      [CHAT_COSTLY, costlyAsk],
      [CHAT_ELSEWHERE, elsewhereAsk],
    ])
    const settled = new Map<string, Record<string, unknown>>()

    const makeView = (conversationId: string, title: string) => ({
      conversationId,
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
      title,
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
      model: "claude-sonnet-5",
    })
    const titles = new Map([
      [CHAT_EASY, "Billing webhooks"],
      [CHAT_COSTLY, "Billing schema"],
      [CHAT_ELSEWHERE, "Webhook logging"],
    ])
    const listedRows = () =>
      [CHAT_EASY, CHAT_COSTLY, CHAT_ELSEWHERE].map((conversationId, index) => {
        const ask = asksByChat.get(conversationId)
        return {
          conversationId,
          title: titles.get(conversationId)!,
          preview: "Waiting for decision",
          createdAtMs: 1_000 + index * 100,
          updatedAtMs: 2_000 + index * 100,
          running: false,
          archived: false,
          ...(ask ? { ask } : {}),
        }
      })

    const startCalls: Record<string, unknown>[] = []
    const endCalls: Record<string, unknown>[] = []
    const reads: Record<string, unknown>[] = []
    const sent: Record<string, unknown>[] = []
    const realtime: RealtimeEvent[] = []
    let voice = null as WebSocketRoute | null
    let emitList = null as (() => void) | null
    let callOpen = false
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
        "decision.helperQueue",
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
        "voice.renewCall",
        "voice.endCall",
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
          emitList = () =>
            emitEvent("conversation.listed", {
              subscriptionId,
              replace: true,
              conversations: listedRows(),
              removed: [],
              complete: true,
              serverNowMs: now(),
            })
          queueMicrotask(() => emitList?.())
          return { ok: true, payload: { subscriptionId } }
        }
        if (method === "conversation.read") {
          const cid = String(params.conversationId ?? CHAT_EASY)
          return { ok: true, payload: makeView(cid, titles.get(cid) ?? "Chat") }
        }
        if (method === "conversation.decisions") {
          const cid = String(params.conversationId ?? CHAT_EASY)
          const initial =
            cid === CHAT_EASY ? easyAsk : cid === CHAT_COSTLY ? costlyAsk : elsewhereAsk
          const outcome = settled.get(initial.askId)
          return {
            ok: true,
            payload: {
              decisions: [
                outcome
                  ? { ask: initial, outcome }
                  : "autoPick" in initial
                    ? callOpen
                      ? { ask: initial, autoPickPaused: true }
                      : { ask: initial, autoPickDueAtMs: now() + 600_000 }
                    : { ask: initial },
              ],
              complete: true,
            },
          }
        }
        if (method === "decision.helperQueue")
          return {
            ok: true,
            payload: { screening: 0, returned: [], answered: [], truncated: false },
          }
        if (method === "conversation.subscribe") {
          subscriptions += 1
          const subscriptionId = String(subscriptions)
          const cid = String(params.conversationId ?? CHAT_EASY)
          queueMicrotask(() =>
            emitEvent("conversation.view", {
              subscriptionId,
              cursor: { incarnation: "eval", position: "1" },
              view: makeView(cid, titles.get(cid) ?? "Chat"),
            }),
          )
          return { ok: true, payload: { subscriptionId } }
        }
        if (method === "conversation.send") {
          sent.push(params)
          const cid = String(params.conversationId ?? "")
          const askId = String(params.expectedAskId ?? "")
          const text = String(params.text ?? "")
          const executionId = String(params.executionId ?? "")
          if (askId) {
            settled.set(askId, {
              state: "decided",
              text,
              choice: 1,
              settledBy: "voice",
              atMs: now(),
            })
            asksByChat.set(cid, undefined)
            queueMicrotask(() => emitList?.())
          }
          return { ok: true, payload: { executionId, disposition: "queued" } }
        }
        if (method === "voice.status")
          return { ok: true, payload: { keySaved: true, model: "gpt-realtime" } }
        if (method === "voice.startCall") {
          startCalls.push(params)
          callOpen = true
          const wsOrigin = new URL(baseWindow.page.url()).origin.replace(/^http/, "ws")
          return {
            ok: true,
            payload: {
              transport: "scripted",
              callUrl: `${wsOrigin}/voice-scripted`,
              clientSecret: `eval-secret-${startCalls.length}`,
              expiresAt: now() + 60_000,
              leaseExpiresAt: now() + 30_000,
              model: "gpt-realtime",
              grantId: GRANT_ID,
            },
          }
        }
        if (method === "voice.renewCall") {
          return { ok: true, payload: { expiresAt: now() + 30_000 } }
        }
        if (method === "voice.endCall") {
          endCalls.push(params)
          callOpen = false
          return { ok: true, payload: {} }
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
    const speak = (text: string) => {
      voice?.send(JSON.stringify({ type: "response.created" }))
      voice?.send(
        JSON.stringify({
          type: "response.output_audio_transcript.delta",
          delta: text,
        }),
      )
      voice?.send(
        JSON.stringify({ type: "response.done", response: { status: "completed" } }),
      )
    }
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
      const entry = page.locator(".decisions-entry")
      await waitFor(
        () => entry.count(),
        (count) => count === 1,
        abort,
        "Decisions entry to appear in sidebar",
      )
      await entry.click()

      const talkThrough = page.locator("[data-decisions-talk-through]")
      await waitFor(
        () => talkThrough.count(),
        (count) => count === 1,
        abort,
        "Decisions to offer Talk through",
      )
      await talkThrough.click()

      await waitFor(
        () => page.locator('[data-decision-pill="talk"]').count(),
        (count) => count === 1,
        abort,
        "the Decisions talk pill to appear",
      )
      assert.deepEqual(startCalls, [{ place: "decisions" }])
      assert.equal(
        await page.locator("[data-decisions-transcript]").count(),
        0,
        "transcript stays hidden until toggled",
      )

      await page.locator("[data-decisions-transcript-toggle]").click()
      await waitFor(
        () => page.locator("[data-decisions-transcript]").count(),
        (count) => count === 1,
        abort,
        "transcript column to open behind the toggle",
      )

      toolCall("read_file", "call-read", { askId: ASK_EASY, path: "billing/webhook.rs" })
      await waitFor(
        () => outputs(),
        (said) => said.includes(FILE_TEXT),
        abort,
        "read_file with askId to return file text through the call grant",
      )
      assert.deepEqual(reads, [
        {
          grantId: GRANT_ID,
          askId: ASK_EASY,
          tool: "read_file",
          arguments: { path: "billing/webhook.rs" },
        },
      ])

      toolCall("pick_choice", "call-pick-1", { askId: ASK_EASY, choice: 2 })
      await waitFor(
        () => outputs(),
        (said) => said.includes("filled"),
        abort,
        "easy choice to fill the draft",
      )
      toolCall("decide", "call-decide-early", { askId: ASK_EASY })
      await waitFor(
        () => outputs(),
        (said) => said.includes("Read the choice back to the person before sending."),
        abort,
        "decide before read-back to be refused",
      )

      speak("Option B, add a retry queue. Sending.")
      toolCall("decide", "call-decide-1", { askId: ASK_EASY })
      await waitFor(
        () => page.locator("[data-decisions-held]").count(),
        (count) => count === 1,
        abort,
        "easy choice to enter the 4-second hold",
      )

      toolCall("undo", "call-undo-in-hold", { askId: ASK_EASY })
      await waitFor(
        () => page.locator("[data-decisions-held]").count(),
        (count) => count === 0,
        abort,
        "undo inside hold to cancel sending",
      )
      assert.equal(sent.length, 0, "undo inside hold sends nothing")

      toolCall("pick_choice", "call-pick-2", { askId: ASK_EASY, choice: 2 })
      await waitFor(
        () => outputs().filter((each) => each === "filled").length,
        (count) => count === 2,
        abort,
        "second pick to fill",
      )
      speak("Option B, add a retry queue. Sending now.")
      toolCall("decide", "call-decide-2", { askId: ASK_EASY })
      await waitFor(
        () => sent.length,
        (count) => count === 1,
        abort,
        "the held easy choice to send after the hold",
      )
      assert.equal(sent[0]?.expectedAskId, ASK_EASY)
      assert.equal(sent[0]?.text, "Add a retry queue")
      assert.equal(sent[0]?.voiceGrantId, GRANT_ID)
      assert.equal(sent[0]?.spoken, true)

      toolCall("undo", "call-undo-after", { askId: ASK_EASY })
      await waitFor(
        () => outputs(),
        (said) => said.includes("That one was already sent. Want me to send a change?"),
        abort,
        "undo after hold to say the choice was already sent",
      )

      toolCall("open_decision", "call-open-costly", { askId: ASK_COSTLY })
      await waitFor(
        () => page.locator(`[data-decisions-decide="${ASK_COSTLY}"]`).count(),
        (count) => count === 1,
        abort,
        "screen to follow open_decision to the costly ask",
      )
      toolCall("pick_choice", "call-pick-costly", { askId: ASK_COSTLY, choice: 1 })
      await waitFor(
        () => outputs().filter((each) => each === "filled").length,
        (count) => count === 3,
        abort,
        "costly choice to fill only",
      )
      speak("Option A, drop legacy table.")
      toolCall("decide", "call-decide-costly", { askId: ASK_COSTLY })
      await waitFor(
        () => outputs(),
        (said) =>
          said.includes(
            "That choice is not easy to undo; it is filled in on screen for the person to send.",
          ),
        abort,
        "costly choice decide to be refused",
      )
      assert.equal(sent.length, 1, "costly choice is never sent by voice")

      asksByChat.set(CHAT_ELSEWHERE, undefined)
      emitList?.()
      await waitFor(
        () => told(),
        (said) =>
          said.some(
            (text) =>
              text.startsWith("Answered elsewhere:") && text.includes(ASK_ELSEWHERE),
          ),
        abort,
        "voice to be told when an ask is answered elsewhere mid-call",
      )

      await page.locator("[data-decisions-end-call]").click()
      await waitFor(
        () => endCalls.length,
        (count) => count === 1,
        abort,
        "ending the call to notify voice.endCall",
      )
      assert.deepEqual(endCalls, [{ grantId: GRANT_ID }])
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }
    assert.deepEqual(baseWindow.errors(), [])
  },
)

import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"
import { chatRow } from "../pages/rows.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const VOICE_KEY_DIALOG = '[data-voice-key="dialog"]'
const VOICE_DOCK = ".voice-dock"
const VOICE_TAB = `${FOCUSED_PANE} .voice-tab`
const VOICE_GLOW = ".workspace-dock .voice-glow"
const VOICE_ROW = '[data-setting="voice"]'

const CHAT_ID = "33333333-4444-4555-8666-777777777771"

export default story(
  {
    rule: "VOICECALL-001",
    scenario: "voice-call-key-dialog-listening-mute-pause-resume-and-end",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    let keySaved = false
    let callsStarted = 0
    let subscriptions = 0
    const realtimeEvents: Array<{ type?: string }> = []

    const conversation = {
      conversationId: CHAT_ID,
      title: "Voice eval chat",
      preview: "Voice eval preview",
      createdAtMs: 1_000,
      updatedAtMs: 2_000,
      running: false,
      archived: false,
    }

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
      title: "Voice eval chat",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
      model: "claude-sonnet-5",
    }

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      desktopHost: true,
      conversations: [conversation],
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "conversation.read",
        "conversation.subscribe",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "voice.saveKey",
        "voice.forgetKey",
        "voice.startCall",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
      ],
      beforeGoto: async (page) => {
        await page.routeWebSocket(/\/voice-scripted/, (ws) => {
          ws.onMessage((raw) => {
            try {
              const parsed = JSON.parse(String(raw)) as { type?: string }
              realtimeEvents.push(parsed)
            } catch {
              return
            }
          })
          ws.send(JSON.stringify({ type: "session.created" }))
        })
      },
      handle: (method, params, _socket, emitEvent) => {
        if (method === "conversation.read") {
          return { ok: true, payload: view }
        }
        if (method === "conversation.subscribe") {
          subscriptions += 1
          const subscriptionId = `sub-voice-${subscriptions}`
          queueMicrotask(() => {
            emitEvent("conversation.view", {
              subscriptionId,
              cursor: { incarnation: "eval", position: "1" },
              view,
            })
          })
          return { ok: true, payload: { subscriptionId } }
        }
        if (method === "voice.status") {
          return { ok: true, payload: { keySaved, model: "gpt-realtime" } }
        }
        if (method === "voice.saveKey") {
          assert.ok(typeof params.key === "string" && params.key.length > 0)
          keySaved = true
          return { ok: true, payload: { keySaved: true, model: "gpt-realtime" } }
        }
        if (method === "voice.forgetKey") {
          keySaved = false
          return { ok: true, payload: { keySaved: false, model: "gpt-realtime" } }
        }
        if (method === "voice.startCall") {
          if (!keySaved) {
            return {
              ok: false,
              error: { code: "voice_key_missing", message: "No voice key saved." },
            }
          }
          callsStarted += 1
          const wsOrigin = new URL(baseWindow.page.url()).origin.replace(/^http/, "ws")
          return {
            ok: true,
            payload: {
              transport: "scripted",
              callUrl: `${wsOrigin}/voice-scripted`,
              clientSecret: `eval-secret-${callsStarted}`,
              expiresAt: now() + 60_000,
              model: "gpt-realtime",
            },
          }
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before voice call flow",
      )

      const row = chatRow(page, CHAT_ID).first()
      await waitFor(
        () => row.count(),
        (count) => count === 1,
        abort,
        "voice chat row to appear in sidebar",
      )
      await row.click()

      const pane = page.locator(FOCUSED_PANE)
      const talkBtn = pane.getByRole("button", { name: "Talk", exact: true })
      await waitFor(
        () => talkBtn.count(),
        (count) => count === 1,
        abort,
        "Talk button to render in composer",
      )

      await talkBtn.click()
      const keyDialog = page.locator(VOICE_KEY_DIALOG)
      await waitFor(
        () => keyDialog.count(),
        (count) => count === 1,
        abort,
        "voice key dialog to appear when no key is saved",
      )
      assert.equal(callsStarted, 0)
      assert.equal(await page.locator(VOICE_DOCK).count(), 0)

      await keyDialog.locator('[data-voice-key="input"]').fill("sk-eval-voice-key-1234")
      await keyDialog.locator('[data-voice-key="save"]').click()
      await waitFor(
        () => keyDialog.count(),
        (count) => count === 0,
        abort,
        "voice key dialog to close after saving",
      )

      await waitFor(
        async () =>
          (await page.locator(VOICE_DOCK).count()) === 1
            ? page.locator(VOICE_DOCK).getAttribute("data-phase")
            : null,
        (phase) => phase === "listening",
        abort,
        "voice call to enter listening phase after saving key",
      )
      assert.equal(callsStarted, 1)
      assert.equal(await page.locator(VOICE_GLOW).count(), 1)

      const tab = page.locator(VOICE_TAB)
      for (const name of ["Mute voice", "Mute microphone", "Pause call", "End call"]) {
        assert.equal(
          await tab.getByRole("button", { name, exact: true }).isVisible(),
          true,
          `expected ${name} button to be visible on voice tab`,
        )
      }

      const clearsBefore = realtimeEvents.filter(
        (event) => event.type === "input_audio_buffer.clear",
      ).length
      await tab.getByRole("button", { name: "Mute microphone", exact: true }).click()
      await waitFor(
        () =>
          realtimeEvents.filter((event) => event.type === "input_audio_buffer.clear")
            .length,
        (count) => count === clearsBefore + 1,
        abort,
        "muting microphone to clear input audio buffer",
      )
      await tab.getByRole("button", { name: "Unmute microphone", exact: true }).click()
      await waitFor(
        async () => (await tab.textContent()) ?? "",
        (text) => text.includes("Listening"),
        abort,
        "unmuting microphone to return to Listening",
      )

      await tab.getByRole("button", { name: "Pause call", exact: true }).click()
      await waitFor(
        async () =>
          (await page.locator(VOICE_DOCK).count()) === 1
            ? page.locator(VOICE_DOCK).getAttribute("data-phase")
            : null,
        (phase) => phase === "paused",
        abort,
        "Pause call to transition voice dock to paused",
      )
      await tab.getByRole("button", { name: "Resume call", exact: true }).click()
      await waitFor(
        async () =>
          callsStarted === 2 &&
          (await page.locator(VOICE_DOCK).count()) === 1 &&
          (await page.locator(VOICE_DOCK).getAttribute("data-phase")) === "listening",
        (resumed) => resumed,
        abort,
        "Resume call to mint a new call and return to listening",
      )

      await tab.getByRole("button", { name: "End call", exact: true }).click()
      await waitFor(
        () => page.locator(VOICE_DOCK).count(),
        (count) => count === 0,
        abort,
        "End call to close voice dock",
      )
      await waitFor(
        () => talkBtn.count(),
        (count) => count === 1,
        abort,
        "Talk button to reappear after ending call",
      )

      await page.keyboard.press("ControlOrMeta+,")
      await waitFor(
        () => page.locator(SETTINGS).isVisible(),
        (visible) => visible,
        abort,
        "Settings dialog to open to inspect saved voice key row",
      )
      await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).click()
      await page.locator(SETTINGS_TAB, { hasText: "Accounts" }).click()
      await waitFor(
        () => page.locator(`${VOICE_ROW}[data-voice-key="saved"]`).count(),
        (count) => count === 1,
        abort,
        "Accounts voice row to report saved key",
      )
      assert.equal(await page.locator(`${VOICE_ROW} input`).count(), 0)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"
import { chatRow } from "../pages/rows.ts"
import { messageText } from "../pages/composer.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const COMPOSER_FIELD = `${FOCUSED_PANE} [data-composer-field]`
const SEND_BUTTON = "Send"

const LOADED_ID = "22222222-3333-4444-8555-666666666661"
const MISSING_ID = "22222222-3333-4444-8555-666666666662"

function baseCapabilities() {
  return {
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
  }
}

export default story(
  {
    rule: "RESTORE-001",
    scenario: "restored-history-renders-and-missing-source-refuses-send-keeping-draft",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const conversations = [
      {
        conversationId: LOADED_ID,
        title: "Restored history",
        preview: "Restored assistant answer.",
        createdAtMs: 1_000,
        updatedAtMs: 2_000,
        running: false,
        archived: false,
      },
      {
        conversationId: MISSING_ID,
        title: "Missing source",
        preview: "Archived source",
        createdAtMs: 1_000,
        updatedAtMs: 3_000,
        running: false,
        archived: false,
      },
    ]

    const loadedView = {
      conversationId: LOADED_ID,
      revision: "1",
      serverNowMs: now(),
      messages: [
        {
          turn: 0,
          executionId: "exec-restored-1",
          userText: "restored turn text",
          attachments: [],
          files: [],
          status: "completed",
          parts: [
            {
              offset: 0,
              kind: "text",
              text: "Restored assistant answer.",
              toolId: "",
              noticeId: "",
            },
          ],
        },
      ],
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
      capabilities: baseCapabilities(),
      lifecycle: { phase: "attached" },
      truncated: false,
      earlier: false,
      queueComplete: true,
      transcriptState: "complete",
      title: "Restored history",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
      model: "claude-sonnet-5",
    }

    const missingView = {
      conversationId: MISSING_ID,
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
      capabilities: baseCapabilities(),
      lifecycle: { phase: "attached" },
      truncated: false,
      earlier: false,
      queueComplete: true,
      transcriptState: "complete",
      title: "Missing source",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
      model: "claude-sonnet-5",
    }

    let subscriptions = 0

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      conversations,
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "conversation.read",
        "conversation.subscribe",
        "conversation.send",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
      ],
      handle: (method, params, _socket, emitEvent) => {
        if (method === "conversation.read") {
          const id = String(params.conversationId ?? "")
          return {
            ok: true,
            payload: id === LOADED_ID ? loadedView : missingView,
          }
        }
        if (method === "conversation.subscribe") {
          subscriptions += 1
          const subscriptionId = String(subscriptions)
          const id = String(params.conversationId ?? "")
          queueMicrotask(() => {
            emitEvent("conversation.view", {
              subscriptionId,
              cursor: { incarnation: "eval", position: "1" },
              view: id === LOADED_ID ? loadedView : missingView,
            })
          })
          return { ok: true, payload: { subscriptionId } }
        }
        if (method === "conversation.send") {
          return {
            ok: false,
            error: {
              code: "deferred_source_unavailable",
              message: "The restored conversation is no longer at its source.",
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
        "workspace to mount before opening restored conversations",
      )

      const loadedRow = chatRow(page, LOADED_ID).first()
      await waitFor(
        () => loadedRow.count(),
        (count) => count === 1,
        abort,
        "restored conversation row to appear in sidebar",
      )
      await loadedRow.click()
      await waitFor(
        async () => (await page.locator(FOCUSED_PANE).textContent()) ?? "",
        (text) => text.includes("restored turn text"),
        abort,
        "restored conversation transcript to render saved history",
      )

      const missingRow = chatRow(page, MISSING_ID).first()
      await missingRow.click()
      const field = page.locator(COMPOSER_FIELD).first()
      await waitFor(
        () => field.count(),
        (count) => count === 1,
        abort,
        "composer textarea to mount in missing-source conversation",
      )

      const draft = "Draft preserved when source is gone"
      await field.fill(draft)
      await page
        .locator(FOCUSED_PANE)
        .getByRole("button", { name: SEND_BUTTON, exact: true })
        .first()
        .click()

      const unsent = page.locator(FOCUSED_PANE).locator("[data-unsent]")
      await waitFor(
        async () =>
          (await unsent.count()) > 0 ? await unsent.first().textContent() : "",
        (text) => (text ?? "").includes("Couldn’t send"),
        abort,
        "refused message to show it did not go",
      )

      await waitFor(
        async () => {
          const inField =
            (await field.count()) > 0 && (await messageText(field)) === draft
          const onScreen = (
            (await page.locator(FOCUSED_PANE).textContent()) ?? ""
          ).includes(draft)
          return inField || onScreen
        },
        (kept) => kept,
        abort,
        "refused send to preserve the user's draft text",
      )

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

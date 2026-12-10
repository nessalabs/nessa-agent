import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const CONVERSATION_ID = "2a4c6e80-1357-49bd-a246-8ace02468ace"
const SERVER_NAME = "mcptest"
const APP_TOOL = "talk_board"
const APP_APPROVAL_CARD = '.workspace-approval[data-origin="app"]'
const MESSAGE_APP_CAPTION = ".workspace-message-caption-entry[data-message-app]"
const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const TRUSTED_APPS = '[data-setting="trusted-apps"]'

export default story(
  {
    rule: "HUDDLE-001",
    scenario: "app-always-allow-and-settings-revoke",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const trustedServers = new Set<string>()
    let answeredAlways = false
    let revision = 1
    const untrustedRequests: string[] = []

    const reviewKey = "review-huddle-1"
    const initialTurn = {
      executionId: "run-1",
      turn: 0,
      userText: "Open the talk board.",
      attachments: [],
      files: [],
      status: "completed",
      parts: [
        { offset: 0, kind: "tool", text: "", toolId: "call-1", noticeId: "" },
        { offset: 1, kind: "text", text: "Talk board ready.", toolId: "", noticeId: "" },
      ],
    }

    const buildView = () => ({
      conversationId: CONVERSATION_ID,
      revision: String(revision),
      serverNowMs: now(),
      messages: answeredAlways
        ? [
            initialTurn,
            {
              executionId: "run-2",
              turn: 1,
              userText: "Hello from talk board.",
              attachments: [],
              files: [],
              status: "completed",
              app: { server: SERVER_NAME, tool: APP_TOOL },
              parts: [
                {
                  offset: 0,
                  kind: "text",
                  text: "Heard talk board.",
                  toolId: "",
                  noticeId: "",
                },
              ],
            },
          ]
        : [initialTurn],
      pending: [],
      tools: [
        {
          executionId: "run-1",
          toolId: "call-1",
          title: APP_TOOL,
          kind: "other",
          status: "completed",
          details: "",
          input: "{}",
          nativeHooks: "off",
          mcp: {
            server: SERVER_NAME,
            tool: APP_TOOL,
            resourceUri: "ui://mcptest/talk.html",
          },
        },
      ],
      artifacts: [],
      artifactsTotal: 0,
      notes: [],
      unreadable: [],
      unreadableTruncated: false,
      handoffs: [],
      permissions: answeredAlways
        ? []
        : [{ review: reviewKey, origin: "app", toolName: APP_TOOL }],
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
      title: "Talk board huddle",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
      model: "unselected",
    })

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "conversation.read",
        "conversation.subscribe",
        "conversation.permissionReview",
        "conversation.answer",
        "apps.trusted",
        "apps.untrust",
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
      conversations: [
        {
          conversationId: CONVERSATION_ID,
          title: "Talk board huddle",
          preview: "Talk board ready.",
          status: "completed",
          agent: "claude",
          updatedAtMs: now(),
          createdAtMs: now() - 10_000,
          waitingOnUser: true,
        },
      ],
      handle: (method, params, _socket, emitEvent) => {
        if (method === "conversation.read") return { ok: true, payload: buildView() }
        if (method === "conversation.subscribe") {
          const subscriptionId = "sub-huddle"
          queueMicrotask(() => {
            emitEvent("conversation.view", {
              subscriptionId,
              view: buildView(),
              cursor: { incarnation: "inc-1", position: String(revision) },
            })
          })
          return { ok: true, payload: { subscriptionId } }
        }
        if (method === "conversation.permissionReview") {
          const encoded = Buffer.from(
            JSON.stringify({
              review: reviewKey,
              executionId: "run-1",
              permissionId: "perm-huddle-1",
              toolId: "call-1",
              title: `The ${APP_TOOL} app on ${SERVER_NAME} asks to send a message as you`,
              toolName: APP_TOOL,
              argumentsJson: JSON.stringify({ text: "Hello from talk board." }),
              origin: { kind: "app", server: SERVER_NAME, tool: APP_TOOL },
              ask: "message",
              options: [
                { id: "allow", label: "Allow", effect: "allow", keptByHarness: false },
                {
                  id: "always",
                  label: "Always allow this app",
                  effect: "allow",
                  keptByHarness: false,
                },
                { id: "deny", label: "Deny", effect: "deny", keptByHarness: false },
              ],
            }),
            "utf8",
          )
          return {
            ok: true,
            payload: {
              offset: 0,
              totalBytes: encoded.byteLength,
              data: encoded.toString("base64"),
            },
          }
        }
        if (method === "conversation.answer") {
          if (params.optionId === "always") {
            answeredAlways = true
            trustedServers.add(SERVER_NAME)
            revision += 1
          }
          const next = buildView()
          queueMicrotask(() => {
            emitEvent("conversation.view", {
              subscriptionId: "sub-huddle",
              view: next,
              cursor: { incarnation: "inc-1", position: String(revision) },
            })
          })
          return {
            ok: true,
            payload: {
              requestId: String(params.requestId ?? ""),
              applied: true,
            },
          }
        }
        if (method === "apps.trusted") {
          return { ok: true, payload: { servers: [...trustedServers] } }
        }
        if (method === "apps.untrust") {
          const server = String(params.server ?? "")
          trustedServers.delete(server)
          untrustedRequests.push(server)
          return {
            ok: true,
            payload: { requestId: String(params.requestId ?? ""), applied: true },
          }
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      const row = chatRow(page, CONVERSATION_ID).first()
      await waitFor(
        () => row.count(),
        (count) => count > 0,
        abort,
        "huddle conversation row to appear",
      )
      await row.click()

      await waitFor(
        () => page.locator(APP_APPROVAL_CARD).count(),
        (count) => count === 1,
        abort,
        "app approval card to appear for talk board message",
      )
      await page
        .locator(APP_APPROVAL_CARD)
        .first()
        .getByRole("button", { name: "Always allow", exact: true })
        .click()

      await waitFor(
        () => page.locator(MESSAGE_APP_CAPTION).count(),
        (count) => count === 1,
        abort,
        "always-allowed app message caption to land in transcript",
      )
      assert.equal(trustedServers.has(SERVER_NAME), true)

      await page.keyboard.press("ControlOrMeta+,")
      await waitFor(
        () => page.locator(SETTINGS).isVisible(),
        (visible) => visible,
        abort,
        "Settings to open for Apps you always allow",
      )
      await page.locator(SETTINGS_CATEGORY, { hasText: "Workspace" }).click()
      await page.locator(SETTINGS_TAB, { hasText: "Access" }).click()

      const trustedRow = page.locator(TRUSTED_APPS)
      await waitFor(
        async () =>
          (await trustedRow.count()) > 0
            ? ((await trustedRow.first().textContent()) ?? "")
            : "",
        (text) => text.includes(SERVER_NAME),
        abort,
        "trusted app server to appear under Settings Access",
      )

      await trustedRow
        .first()
        .getByRole("button", { name: "Revoke", exact: true })
        .click()
      await waitFor(
        () => untrustedRequests.length,
        (count) => count === 1,
        abort,
        "apps.untrust RPC to fire on Revoke",
      )
      assert.deepEqual(untrustedRequests, [SERVER_NAME])
      await waitFor(
        async () =>
          (await trustedRow.count()) > 0
            ? ((await trustedRow.first().textContent()) ?? "")
            : "",
        (text) => text.includes("None yet"),
        abort,
        "trusted apps list to return to None yet after Revoke",
      )

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

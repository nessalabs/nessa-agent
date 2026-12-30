import assert from "node:assert/strict"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"
import { tellView } from "../pages/view-follow.ts"

const CONVERSATION_ID = "2a4c6e80-1357-49bd-a246-8ace02468ace"
const SERVER_NAME = "mcptest"
const APP_TOOL = "talk_board"
const APP_APPROVAL_CARD = '.workspace-approval[data-origin="app"]'
const MESSAGE_APP_CAPTION = ".workspace-message-caption-entry[data-message-app]"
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

    const reviewKey = "4f1c0d2e9a8b7c6d5e4f3a2b1c0d9e8f"
    const initialTurn = {
      turnId: "run-1",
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
      sessionId: CONVERSATION_ID,
      revision: String(revision),
      serverNowMs: now(),
      messages: answeredAlways
        ? [
            initialTurn,
            {
              turnId: "run-2",
              turn: 1,
              userText: "Hello from talk board.",
              attachments: [],
              files: [],
              status: "completed",
              mcpApp: {
                turnId: "run-1",
                toolId: "call-1",
                server: SERVER_NAME,
                tool: APP_TOOL,
              },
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
          turnId: "run-1",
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
        : [{ reviewId: reviewKey, origin: "mcpApp", toolName: APP_TOOL }],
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
          policyCloseAgentSession: "unknown",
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
      agent: "claude",
      model: "unselected",
    })

    let followId: unknown
    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      methods: [
        "gateway.getHealth",
        "connection.get",
        "window.publish",
        "sessions.followList",
        "follows.stop",
        "sessions.get",
        "sessions.followView",
        "reviews.read",
        "reviews.answer",
        "plugins.listTrusted",
        "plugins.revokeTrust",
        "projects.list",
        "mcpServers.list",
        "terminals.list",
        "agents.listDetails",
        "agents.list",
        "voice.getStatus",
        "shares.listReceived",
        "shares.getCandidates",
        "organization.getLink",
        "budgets.list",
        "credentials.list",
      ],
      conversations: [
        {
          sessionId: CONVERSATION_ID,
          title: "Talk board huddle",
          preview: "Talk board ready.",
          updatedAtMs: now(),
          createdAtMs: now() - 10_000,
          running: false,
          archived: false,
        },
      ],
      handle: (method, params, _socket, emitEvent) => {
        if (method === "sessions.get") return { ok: true, payload: buildView() }
        if (method === "sessions.followView") {
          followId = params.followId
          queueMicrotask(() => tellView(emitEvent, followId, buildView(), revision))
          return { ok: true, payload: {} }
        }
        if (method === "reviews.read") {
          const encoded = Buffer.from(
            JSON.stringify({
              reviewId: reviewKey,
              turnId: "run-1",
              permissionId: "perm-huddle-1",
              toolId: "call-1",
              title: `The ${APP_TOOL} app on ${SERVER_NAME} asks to send a message as you`,
              toolName: APP_TOOL,
              argumentsJson: JSON.stringify({ text: "Hello from talk board." }),
              origin: { kind: "mcpApp", server: SERVER_NAME, tool: APP_TOOL },
              ask: "message",
              options: [
                { id: "allow", label: "Allow", effect: "allow", remembers: false },
                {
                  id: "always",
                  label: "Always allow this app",
                  effect: "allow",
                  remembers: true,
                },
                { id: "deny", label: "Deny", effect: "deny", remembers: false },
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
        if (method === "reviews.answer") {
          if (params.optionId === "always") {
            answeredAlways = true
            trustedServers.add(SERVER_NAME)
            revision += 1
          }
          const next = buildView()
          queueMicrotask(() => {
            tellView(emitEvent, followId, next, revision)
          })
          return {
            ok: true,
            payload: {
              requestId: String(params.requestId ?? ""),
              applied: true,
            },
          }
        }
        if (method === "plugins.listTrusted") {
          return { ok: true, payload: { items: [...trustedServers] } }
        }
        if (method === "plugins.revokeTrust") {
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
        .getByRole("button", { name: "Always allow this app", exact: true })
        .click()

      await waitFor(
        () => page.locator(MESSAGE_APP_CAPTION).count(),
        (count) => count === 1,
        abort,
        "always-allowed app message caption to land in transcript",
      )
      assert.equal(trustedServers.has(SERVER_NAME), true)

      await openSettings(page, abort, "Privacy and permissions")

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
        .getByRole("button", { name: `Revoke ${SERVER_NAME}`, exact: true })
        .click()
      await waitFor(
        () => untrustedRequests.length,
        (count) => count === 1,
        abort,
        "plugins.revokeTrust RPC to fire on Revoke",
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

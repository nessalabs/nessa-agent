import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const CONVERSATION_ID = "0b9a3c1e-5d2f-4a7b-8c6d-1e2f3a4b5c6d"
const SERVER_NAME = "mcptest"
const APP_TOOL = "show_rows"
const DESTRUCTIVE_TOOL = "delete_stale_rows"
const APP_APPROVAL_CARD = '.workspace-approval[data-origin="app"]'
const APPROVAL_HEAD = ".workspace-approval-head"
const APPROVAL_HEAD_WORDS = ".workspace-approval-head-words"
const MESSAGE_APP_CAPTION = ".workspace-message-caption-entry[data-message-app]"

function makeConversationView(
  nowMs: number,
  revision: number,
  options: {
    readonly messages: readonly Record<string, unknown>[]
    readonly permissions: readonly Record<string, unknown>[]
  },
) {
  return {
    conversationId: CONVERSATION_ID,
    revision: String(revision),
    serverNowMs: nowMs,
    messages: options.messages,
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
          resourceUri: "ui://mcptest/rows.html",
        },
      },
    ],
    artifacts: [],
    artifactsTotal: 0,
    notes: [],
    unreadable: [],
    unreadableTruncated: false,
    handoffs: [],
    permissions: options.permissions,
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
    title: "Clean up the stale rows",
    approvalMode: "ask",
    approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
    model: "unselected",
  }
}

export default story(
  {
    rule: "APPREV-001",
    scenario: "mcp-app-tool-and-message-review-cards",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const initialMessage = {
      executionId: "run-1",
      turn: 0,
      userText: "Show me the stale rows.",
      attachments: [],
      files: [],
      status: "completed",
      parts: [
        { offset: 0, kind: "tool", text: "", toolId: "call-1", noticeId: "" },
        { offset: 1, kind: "text", text: "Here they are.", toolId: "", noticeId: "" },
      ],
    }

    const toolReviewKey = "11111111111141118111111111111111"
    const messageReviewKey = "22222222222242228222222222222222"
    const reviews: Record<string, Record<string, unknown>> = {
      [toolReviewKey]: {
        review: toolReviewKey,
        executionId: "run-1",
        permissionId: "perm-tool-1",
        toolId: "call-1",
        title: `An app asks to run ${DESTRUCTIVE_TOOL} on ${SERVER_NAME}`,
        toolName: DESTRUCTIVE_TOOL,
        argumentsJson: "{}",
        origin: { kind: "app", server: SERVER_NAME, tool: DESTRUCTIVE_TOOL },
        ask: "tool",
        options: [
          { id: "allow", label: "Allow", effect: "allow", remembers: false },
          { id: "deny", label: "Deny", effect: "deny", remembers: false },
        ],
      },
      [messageReviewKey]: {
        review: messageReviewKey,
        executionId: "run-1",
        permissionId: "perm-msg-1",
        toolId: "call-1",
        title: `The ${APP_TOOL} app on ${SERVER_NAME} asks to send a message as you`,
        toolName: APP_TOOL,
        argumentsJson: JSON.stringify({ text: "Archive rows older than 30 days." }),
        origin: { kind: "app", server: SERVER_NAME, tool: APP_TOOL },
        ask: "message",
        options: [
          { id: "allow", label: "Allow", effect: "allow", remembers: false },
          { id: "deny", label: "Deny", effect: "deny", remembers: false },
        ],
      },
    }

    let phase: "tool" | "message" | "done" = "tool"
    let revision = 1
    const answers: { permissionId: string; optionId: string }[] = []

    const currentView = () => {
      if (phase === "tool") {
        return makeConversationView(now(), revision, {
          messages: [initialMessage],
          permissions: [
            { review: toolReviewKey, origin: "app", toolName: DESTRUCTIVE_TOOL },
          ],
        })
      }
      if (phase === "message") {
        return makeConversationView(now(), revision, {
          messages: [initialMessage],
          permissions: [{ review: messageReviewKey, origin: "app", toolName: APP_TOOL }],
        })
      }
      return makeConversationView(now(), revision, {
        messages: [
          initialMessage,
          {
            executionId: "run-2",
            turn: 1,
            userText: "Archive rows older than 30 days.",
            attachments: [],
            files: [],
            status: "completed",
            app: {
              executionId: "run-1",
              toolId: "call-1",
              server: SERVER_NAME,
              tool: APP_TOOL,
            },
            parts: [
              {
                offset: 0,
                kind: "text",
                text: "Archived stale rows.",
                toolId: "",
                noticeId: "",
              },
            ],
          },
        ],
        permissions: [],
      })
    }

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
          title: "Clean up the stale rows",
          preview: "Here they are.",
          createdAtMs: now() - 10_000,
          updatedAtMs: now(),
          running: false,
          archived: false,
        },
      ],
      handle: (method, params, _socket, emitEvent) => {
        if (method === "conversation.read") {
          return { ok: true, payload: currentView() }
        }
        if (method === "conversation.subscribe") {
          const subscriptionId = "100"
          queueMicrotask(() => {
            emitEvent("conversation.view", {
              subscriptionId,
              cursor: { incarnation: "inc-1", position: String(revision) },
              view: currentView(),
            })
          })
          return { ok: true, payload: { subscriptionId } }
        }
        if (method === "conversation.permissionReview") {
          const key = String(params.review ?? "")
          const found = Object.hasOwn(reviews, key) ? reviews[key] : undefined
          if (!found)
            return { ok: false, error: { code: "not_found", message: "unknown review" } }
          const bytes = Buffer.from(JSON.stringify(found), "utf8")
          const offset = Number(params.offset ?? 0)
          const maxBytes = Number(params.maxBytes ?? bytes.length)
          return {
            ok: true,
            payload: {
              offset,
              totalBytes: bytes.length,
              data: bytes.subarray(offset, offset + maxBytes).toString("base64"),
            },
          }
        }
        if (method === "conversation.answer") {
          const permissionId = String(params.permissionId ?? "")
          const optionId = String(params.optionId ?? "")
          answers.push({ permissionId, optionId })
          if (permissionId === "perm-tool-1") phase = "message"
          else if (permissionId === "perm-msg-1") phase = "done"
          revision += 1
          const next = currentView()
          queueMicrotask(() => {
            emitEvent("conversation.view", {
              subscriptionId: "100",
              cursor: { incarnation: "inc-1", position: String(revision) },
              view: next,
            })
          })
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
        "app-review conversation row to appear",
      )
      await row.click()

      await waitFor(
        () => page.locator(APP_APPROVAL_CARD).count(),
        (count) => count === 1,
        abort,
        "app-origin tool approval card to render",
      )
      const toolHead = await page
        .locator(`${APP_APPROVAL_CARD} ${APPROVAL_HEAD}`)
        .first()
        .innerText()
      assert.ok(
        toolHead.includes(SERVER_NAME) && toolHead.includes(DESTRUCTIVE_TOOL),
        `tool approval head must name server and tool: ${toolHead}`,
      )

      const fit = await page.evaluate(
        ([cardSel, wordsSel]) => {
          const el = document.querySelector(cardSel)
          const words = el?.querySelector(wordsSel)
          if (!el || !words) return null
          const box = el.getBoundingClientRect()
          const innerRight =
            box.right - (Number.parseFloat(getComputedStyle(el).paddingRight) || 0)
          const wordsBox = words.getBoundingClientRect()
          return {
            headPastCard: Math.max(0, Math.round(wordsBox.right - innerRight)),
            overflow: el.scrollWidth > el.clientWidth + 1,
          }
        },
        [APP_APPROVAL_CARD, APPROVAL_HEAD_WORDS],
      )
      assert.ok(fit !== null, "measured app approval card fit")
      assert.equal(fit.headPastCard, 0)
      assert.equal(fit.overflow, false)

      await page
        .locator(APP_APPROVAL_CARD)
        .first()
        .getByRole("button", { name: "Allow once", exact: true })
        .click()

      await waitFor(
        async () => {
          const card = page.locator(APP_APPROVAL_CARD).first()
          if ((await card.count()) === 0) return null
          return card.getAttribute("data-ask")
        },
        (ask) => ask === "message",
        abort,
        "app message approval card to render after tool approval",
      )
      await page
        .locator(APP_APPROVAL_CARD)
        .first()
        .getByRole("button", { name: "Allow once", exact: true })
        .click()

      await waitFor(
        () => page.locator(MESSAGE_APP_CAPTION).count(),
        (count) => count === 1,
        abort,
        "allowed app-authored message caption to land in transcript",
      )
      const caption = page.locator(MESSAGE_APP_CAPTION).first()
      assert.equal(
        await caption.getAttribute("data-message-app"),
        `${SERVER_NAME}/${APP_TOOL}`,
      )
      const bdiNames = await caption.evaluate((el) =>
        Array.from(el.querySelectorAll("bdi")).map((node) => node.textContent),
      )
      assert.ok(bdiNames.includes(APP_TOOL) && bdiNames.includes(SERVER_NAME))

      assert.deepEqual(answers, [
        { permissionId: "perm-tool-1", optionId: "allow" },
        { permissionId: "perm-msg-1", optionId: "allow" },
      ])
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

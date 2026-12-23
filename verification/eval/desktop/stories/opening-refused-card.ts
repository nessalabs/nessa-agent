import assert from "node:assert/strict"
import { mkdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"
import { chatRow } from "../pages/rows.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const CARD = `${FOCUSED_PANE} .agent-mark-card`
const CHAT_ID = "33333333-4444-4555-8666-777777777771"
const EVIDENCE = join(
  dirname(fileURLToPath(import.meta.url)),
  "..",
  "evidence",
  "opening-refused-card",
)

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
    rule: "FRESH-004",
    scenario: "retry-starts-fresh-then-resends",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()
    let refused = true
    const calls: string[] = []
    const emitters: Array<() => void> = []
    const view = () => ({
      conversationId: CHAT_ID,
      revision: refused ? "1" : "2",
      serverNowMs: now(),
      messages: [
        {
          turn: 0,
          executionId: "exec-earlier-1",
          userText: "Summarize the build log",
          attachments: [],
          files: [],
          status: "completed",
          parts: [
            {
              offset: 0,
              kind: "text",
              text: "The build passed on the second try.",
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
      lifecycle: refused
        ? {
            phase: "failed",
            failure: {
              code: "context_not_restored",
              message: "The agent could not reopen this conversation's saved session.",
            },
          }
        : { phase: "attached" },
      runtime: {
        model: "gpt-5-codex",
        provider: "codex",
        workspace: "/tmp/eval",
        agent: "codex",
        modelName: "GPT-5 Codex",
        contextWindowTokens: 200000,
        reasoning: true,
      },
      truncated: false,
      earlier: false,
      queueComplete: true,
      transcriptState: "complete",
      title: "Build log",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
      model: "gpt-5-codex",
    })
    let subscriptions = 0
    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      conversations: [
        {
          conversationId: CHAT_ID,
          title: "Build log",
          preview: "The build passed on the second try.",
          createdAtMs: 1_000,
          updatedAtMs: 2_000,
          running: false,
          archived: false,
        },
      ],
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "conversation.read",
        "conversation.subscribe",
        "conversation.send",
        "conversation.startFresh",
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
        if (method === "conversation.read") return { ok: true, payload: view() }
        if (method === "conversation.subscribe") {
          subscriptions += 1
          const subscriptionId = String(subscriptions)
          const emit = () =>
            emitEvent("conversation.view", {
              subscriptionId,
              cursor: { incarnation: "eval", position: refused ? "1" : "2" },
              view: view(),
            })
          emitters.push(emit)
          queueMicrotask(emit)
          return { ok: true, payload: { subscriptionId } }
        }
        if (method === "conversation.startFresh") {
          calls.push(method)
          refused = false
          queueMicrotask(() => emitters.forEach((emit) => emit()))
          return {
            ok: true,
            payload: { requestId: String(params.requestId ?? ""), applied: true },
          }
        }
        if (method === "conversation.send") {
          calls.push(method)
          return refused
            ? {
                ok: false,
                error: {
                  code: "context_not_restored",
                  message: "context_not_restored",
                  applied: "no",
                },
              }
            : undefined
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
        "the workspace to mount",
      )
      const row = chatRow(page, CHAT_ID).first()
      await waitFor(
        () => row.count(),
        (count) => count === 1,
        abort,
        "the chat row",
      )
      await row.click()
      const card = page.locator(CARD).first()
      await waitFor(
        async () => (await card.textContent().catch(() => "")) ?? "",
        (text) => text.includes("Error opening chat"),
        abort,
        "the Error opening chat card",
      )
      assert.equal(
        ((await card.locator("p").textContent()) ?? "").trim(),
        "Retry continues this chat with a new agent.",
      )
      assert.deepEqual(
        (await card.locator("button").allTextContents()).map((each) => each.trim()),
        ["Retry"],
      )
      const box = await card.boundingBox()
      assert.ok(box && box.height <= 72, `card height ${box?.height} is compact`)
      mkdirSync(EVIDENCE, { recursive: true })
      await page
        .locator(FOCUSED_PANE)
        .first()
        .screenshot({ path: join(EVIDENCE, "card-codex-dark.png") })

      await card.getByRole("button", { name: "Retry" }).click()
      await waitFor(
        () => page.locator(CARD).count(),
        (count) => count === 0,
        abort,
        "the card to go once the new session opened",
      )
      assert.deepEqual(calls, ["conversation.startFresh"])
      await page
        .locator(FOCUSED_PANE)
        .first()
        .screenshot({ path: join(EVIDENCE, "after-retry-codex-dark.png") })
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }
    assert.deepEqual(baseWindow.errors(), [])
  },
)

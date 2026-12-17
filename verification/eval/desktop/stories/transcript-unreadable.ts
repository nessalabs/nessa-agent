import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const CONVERSATION_ID = "7d1e2f3a-4b5c-4d6e-8f0a-1b2c3d4e5f61"
const SENTENCE = "Couldn't read this part of the conversation"
const MORE = "More parts of this conversation couldn't be read"
const WHOLE_CHAT = "Nessa couldn’t read this conversation just now."
const OMITTED = "Some conversation content is not shown."

const UNREADABLE_LINE = "[data-unreadable]"
const UNREADABLE_OVERFLOW = "[data-unreadable-overflow]"
const SAID = ".workspace-bubble, .workspace-prose"

export default story(
  {
    rule: "UNREADABLE-001",
    scenario: "unreadable-records-inline-with-overflow-line",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const wireView = {
      conversationId: CONVERSATION_ID,
      revision: "1",
      serverNowMs: now(),
      messages: [
        {
          turn: 0,
          executionId: "run-1",
          userText: "Plan the release.",
          attachments: [],
          files: [],
          status: "completed",
          parts: [
            {
              offset: 0,
              kind: "text",
              text: "Here is the plan.",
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
      unreadable: [{ id: "3" }, { id: "9", afterExecutionId: "run-1" }],
      unreadableTruncated: true,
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
      title: "Unreadable record",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask before tools." }],
      model: "unselected",
    }

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      conversations: [
        {
          conversationId: CONVERSATION_ID,
          title: "Unreadable record",
          preview: "Here is the plan.",
          updatedAtMs: now(),
          createdAtMs: now() - 10_000,
          running: false,
          archived: false,
        },
      ],
      handle: (method, _params, _socket, emitEvent) => {
        if (method === "conversation.read") {
          return { ok: true, payload: wireView }
        }
        if (method === "conversation.subscribe") {
          queueMicrotask(() =>
            emitEvent("conversation.view", {
              subscriptionId: "42",
              view: wireView,
              cursor: { incarnation: "inc-1", position: "1" },
            }),
          )
          return { ok: true, payload: { subscriptionId: "42" } }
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
        "unreadable conversation row to appear",
      )
      await row.click()

      await waitFor(
        () => page.locator('[data-unreadable="9"]').count(),
        (count) => count === 1,
        abort,
        "unreadable record lines to render in transcript",
      )

      const order = await page.evaluate(
        ([anyLine, said]) =>
          Array.from(document.querySelectorAll(`:is(${anyLine}, ${said})`)).map((el) =>
            el.hasAttribute("data-unreadable")
              ? el.getAttribute("data-unreadable")
              : (el.textContent ?? "").trim(),
          ),
        [UNREADABLE_LINE, SAID],
      )
      assert.deepEqual(order, ["3", "Plan the release.", "Here is the plan.", "9"])

      const lines = await page.evaluate(
        (anyLine) =>
          Array.from(document.querySelectorAll(anyLine)).map((el) => ({
            text: (el.textContent ?? "").trim(),
            report: el.getAttribute("data-unreadable-report"),
            hasButton: Boolean(el.querySelector("button")),
          })),
        UNREADABLE_LINE,
      )
      assert.equal(lines.length, 2)
      for (const line of lines) {
        assert.equal(line.text, SENTENCE)
        assert.equal(line.report, "")
        assert.equal(line.hasButton, false)
      }

      const overflow = await page.evaluate(
        (sel) =>
          Array.from(document.querySelectorAll(sel)).map((el) => ({
            text: (el.textContent ?? "").trim(),
            hasButton: Boolean(el.querySelector("button")),
          })),
        UNREADABLE_OVERFLOW,
      )
      assert.equal(overflow.length, 1)
      assert.equal(overflow[0].text, MORE)
      assert.equal(overflow[0].hasButton, false)

      const bodyText = await page.locator("body").innerText()
      assert.ok(!bodyText.includes("Nothing here yet"))
      assert.ok(!bodyText.includes(WHOLE_CHAT))
      assert.ok(!bodyText.includes(OMITTED))

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

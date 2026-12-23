import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const PANE = "[data-pane-key]"
const CONVERSATION_DOCK = ".workspace-conversation .workspace-dock"
const PANE_ACTIONS = '[aria-label^="Pane Actions"]'
const MENU = '[role="menu"]'

const TRACE_TOOLS = ["inspect_layout", "read_metrics", "write_summary"] as const

async function chooseTranscriptView(
  page: Page,
  label: "Compact" | "Detailed",
  abort: AbortSignal,
): Promise<Locator> {
  const pane = page
    .locator(PANE)
    .filter({ has: page.locator(CONVERSATION_DOCK) })
    .first()
  await pane.locator(PANE_ACTIONS).click()
  const item = page.getByRole("menuitemradio", { name: label, exact: true })
  await item.waitFor()
  await item.click()
  const expected = label.toLowerCase()
  const transcript = pane.locator(".workspace-transcript")
  await waitFor(
    async () => {
      if ((await transcript.count()) === 0) return null
      return transcript.getAttribute("data-transcript-view")
    },
    (value) => value === expected,
    abort,
    `transcript view to switch to ${expected}`,
  )
  await waitFor(
    () => page.locator(MENU).count(),
    (count) => count === 0,
    abort,
    "pane actions menu to close after picking transcript view",
  )
  return pane
}

export default story(
  {
    rule: "TRANSCRIPT-001",
    scenario: "compact-and-detailed-transcript-view",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for transcript view check",
      "transcript view ready",
      abort,
    )

    const pane = await chooseTranscriptView(page, "Compact", abort)
    const transcript = pane.locator(".workspace-transcript")

    const beforeView = await client.calls.sessions.get({ conversationId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    const replyText = "compact trace answer"

    await agent.queueTurn({
      steps: [
        { do: "tool", title: TRACE_TOOLS[0] },
        { do: "pause", ms: 2_000 },
        { do: "tool", title: TRACE_TOOLS[1] },
        { do: "tool", title: TRACE_TOOLS[2] },
        { do: "text", chunks: [replyText] },
        { do: "end" },
      ],
    })

    const field = pane.getByRole("textbox", { name: "Message" }).first()
    await field.fill("run trace in compact view")
    await pane.getByRole("button", { name: "Send" }).first().click()

    const live = await waitFor(
      () =>
        transcript.evaluate(
          (element, tools) => {
            const rows = Array.from(element.querySelectorAll(".workspace-live"))
            if (rows.length !== 1) return null
            const said = rows[0]?.textContent ?? ""
            return {
              said,
              runs: element.querySelectorAll('[data-slot="tool-trace"]').length,
              named: tools.filter((tool) => said.includes(tool)),
            }
          },
          [...TRACE_TOOLS],
        ),
      (snapshot) => snapshot !== null,
      abort,
      "compact transcript to show one live Working row",
    )
    assert.ok(live !== null, "live Working row snapshot returned")
    assert.ok(
      live.said.includes("Working"),
      `live row reads ${JSON.stringify(live.said)}`,
    )
    assert.deepEqual(live.named, [], "compact live row names no tool calls")
    assert.equal(live.runs, 0, "compact transcript draws no tool runs while working")

    const settledView = await waitFor(
      () => client.calls.sessions.get({ conversationId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "compact trace turn to complete",
    )
    const turn = settledView.messages.find(
      (message) => !seen.has(message.executionId) && message.status === "completed",
    )
    assert.ok(turn, "completed turn exists for compact trace")
    const keptTools = settledView.tools.filter(
      (tool) => tool.executionId === turn.executionId,
    )
    assert.equal(
      keptTools.length,
      TRACE_TOOLS.length,
      "gateway keeps every tool call in compact view",
    )

    const message = transcript
      .locator('.workspace-message[data-role="agent"]')
      .filter({ hasText: replyText })
    await waitFor(
      async () =>
        (await message.count()) === 1 &&
        (await transcript.locator(".workspace-live").count()) === 0,
      (done) => done,
      abort,
      "compact transcript to show reply without live row",
    )
    assert.equal(
      await transcript.locator('[data-slot="tool-trace"]').count(),
      0,
      "compact transcript draws no tool runs after completion",
    )

    await page.reload()
    const row = chatRow(page, chatId).first()
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "chat row to appear after reload",
    )
    await row.click()
    const reloaded = page
      .locator(PANE)
      .filter({ has: page.locator(CONVERSATION_DOCK) })
      .first()
      .locator(".workspace-transcript")
    await waitFor(
      async () => {
        if ((await reloaded.count()) === 0) return null
        return reloaded.getAttribute("data-transcript-view")
      },
      (value) => value === "compact",
      abort,
      "compact transcript choice to persist across reload",
    )

    await chooseTranscriptView(page, "Detailed", abort)
    const line = reloaded
      .locator('.workspace-message[data-role="agent"]')
      .filter({ hasText: replyText })
      .locator('[data-slot="tool-trace-line"]')
    await waitFor(
      async () =>
        (await line.count()) === 1 &&
        ((await line.textContent()) ?? "").includes(`Ran ${TRACE_TOOLS.length} tools`),
      (shown) => shown,
      abort,
      "Detailed view to draw the folded tool trace line",
    )

    assert.deepEqual(window.errors(), [])
  },
)

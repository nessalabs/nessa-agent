import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  STEP_MS,
  isEnded,
  replyText,
  seedConversation,
  waitForTurn,
} from "../../turns/turns.ts"

const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"
const PANEL_COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const LONG_NOTES = "final ".repeat(10_000)

export default story(
  {
    rule: "MENUPNL-002",
    scenario: "panel-allows-a-tool-answers-a-question-and-stops-a-turn",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed panel commands chat",
      abort,
      "ask",
    )
    const title = "Panel commands chat"
    await client.sessions.rename({ sessionId: conversationId, title })

    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const panel = await hostWindow.page.context().newPage()
    const errors: string[] = []
    panel.on("pageerror", (error) => errors.push(error.message))
    try {
      await panel.setViewportSize({ width: 420, height: 760 })
      await panel.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential,
        panel: true,
      })
      await panel.goto(`${new URL(hostWindow.page.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      await panel.locator(PANEL_MESSAGES).click({ timeout: STEP_MS })
      await panel
        .locator(PANEL_LIST_ROW)
        .filter({ hasText: title })
        .first()
        .click({ timeout: STEP_MS })

      const send = async (text: string) => {
        const view = await client.sessions.get({ sessionId: conversationId })
        const seen = new Set(view.messages.map((message) => message.turnId))
        await panel.locator(PANEL_COMPOSER).click({ timeout: STEP_MS })
        await panel.keyboard.type(text)
        await panel.keyboard.press("Enter")
        return seen
      }

      await claude.queueTurn({
        steps: [
          {
            do: "permission",
            title: "Edit the notes",
            kind: "edit",
            rawInput: {
              file_path: "notes.txt",
              old_string: "draft",
              new_string: LONG_NOTES,
            },
            allow: [{ do: "text", chunks: ["Tool ran after allow."] }],
            deny: [{ do: "text", chunks: ["Tool was denied."] }],
          },
          { do: "end" },
        ],
      })
      const guarded = "run the guarded tool"
      const beforeTool = await send(guarded)
      const card = panel.getByRole("group", { name: /^Approve / })
      await card.waitFor({ timeout: STEP_MS })
      await card
        .getByRole("button", { name: /^Allow/ })
        .first()
        .click()
      const allowed = await waitForTurn(
        client,
        conversationId,
        beforeTool,
        guarded,
        abort,
        "the tool allowed in the panel to run",
      )
      assert.equal(allowed.turn.status, "completed")
      assert.ok(replyText(allowed.turn).includes("Tool ran after allow."))
      await panel.getByText("Tool ran after allow.").waitFor({ timeout: STEP_MS })

      await claude.queueTurn({
        steps: [
          {
            do: "question",
            message: "When should it ship?",
            fields: [
              {
                key: "day",
                prompt: "When should it ship?",
                options: [
                  { value: "today", label: "Today" },
                  { value: "tomorrow", label: "Tomorrow" },
                ],
              },
            ],
            save: "asked",
          },
          { do: "text", chunks: ["You chose: ", "${asked}"] },
          { do: "end" },
        ],
      })
      const asking = "ask me first"
      const beforeQuestion = await send(asking)
      await panel.getByText("Tomorrow", { exact: true }).click({ timeout: STEP_MS })
      await panel.getByRole("button", { name: "Answer" }).click({ timeout: STEP_MS })
      const answered = await waitForTurn(
        client,
        conversationId,
        beforeQuestion,
        asking,
        abort,
        "the question answered in the panel to reach the agent",
      )
      assert.match(replyText(answered.turn), /You chose: .*tomorrow/i)

      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["Working on it."] }, { do: "wait-cancel" }],
      })
      const beforeStop = await send("work until I stop you")
      await panel.getByText("Working on it.").waitFor({ timeout: STEP_MS })
      await panel
        .getByRole("button", { name: "Stop active and queued work" })
        .click({ timeout: STEP_MS })
      const stopped = await waitFor(
        async () => {
          const view = await client.sessions.get({ sessionId: conversationId })
          return view.messages.find((message) => !beforeStop.has(message.turnId))
        },
        (turn) => isEnded(turn?.status),
        abort,
        "the turn stopped in the panel to end",
      )
      assert.equal(stopped?.status, "cancelled")

      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["Back again."] }, { do: "end" }],
      })
      await send("still there?")
      await panel.getByText("Back again.").waitFor({ timeout: STEP_MS })
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
    }
  },
)

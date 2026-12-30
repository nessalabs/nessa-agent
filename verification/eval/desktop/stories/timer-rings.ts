import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import { sendText } from "../../src/client-steps.ts"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { STEP_MS, seedConversation } from "../../turns/turns.ts"

const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"

const timer = (label: string, seconds: number) => ({
  do: "tool" as const,
  title: "Show a view",
  call: {
    server: "nessa-agents",
    tool: "show_view",
    arguments: {
      kind: "timer",
      timer: { label, seconds },
      fallback: `A timer called ${label} is running.`,
    },
  },
})

type Notice = { conversationId: string; title: string }
type Notices = { up: Notice[]; posted: Notice[] }

export default story(
  {
    rule: "CHATVIEW-016",
    scenario: "timer-rings-once",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed timer chat",
      abort,
    )
    const title = "Timer chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const window = hostWindow.page
    const panel = await window.context().newPage()
    const errors: string[] = []
    panel.on("pageerror", (error) => errors.push(error.message))

    const stands = (page: Page, state: string, count = 1) =>
      waitFor(
        () => page.locator(`[data-timer="${state}"]`).count(),
        (found) => found === count,
        abort,
        `${count} ${state} timer in ${page === panel ? "the panel" : "the main window"}`,
      )
    const notices = () =>
      window.evaluate(
        () => (globalThis as unknown as { __fakeHostNotices: Notices }).__fakeHostNotices,
      )
    const mine = (all: readonly Notice[]) =>
      all.filter((each) => each.conversationId === conversationId)

    const secondsLeft = async () => {
      const shown = await window.locator('[role="timer"]').innerText()
      return shown.split(":").reduce((sum, part) => sum * 60 + Number(part), 0)
    }

    try {
      await openChat(window, conversationId)
      await panel.setViewportSize({ width: 420, height: 760 })
      await panel.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential: readFileSync(served.appTokenFile, "utf8").trim(),
        panel: true,
      })
      await panel.goto(`${new URL(window.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      await panel.locator(PANEL_MESSAGES).click({ timeout: STEP_MS })
      const row = panel.locator(PANEL_LIST_ROW).filter({ hasText: title })
      await row.first().click({ timeout: STEP_MS })

      await kiro.queueTurn({
        steps: [
          timer("Tea", 1_200),
          { do: "text", chunks: ["It is running."] },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, "set a timer for 20 minutes")
      await stands(panel, "running")
      await stands(window, "running")

      const press = (page: Page, name: string) =>
        page.getByRole("button", { name, exact: true }).click({ timeout: STEP_MS })
      await press(panel, "Pause")
      await stands(window, "paused")
      await press(window, "Resume")
      await stands(panel, "running")
      await press(panel, "Pause")
      await stands(window, "paused")
      const left = await secondsLeft()
      await press(window, "Cancel the timer")
      await stands(panel, "cancelled")
      await press(panel, "Undo")
      await stands(window, "running")
      const back = await secondsLeft()
      assert.ok(back <= left && back >= left - 30, `${left} seconds came back as ${back}`)
      await stands(panel, "running")
      assert.deepEqual(mine((await notices()).posted), [])

      await kiro.queueTurn({
        steps: [
          timer("Eggs", 8),
          { do: "text", chunks: ["That one too."] },
          { do: "end" },
        ],
      })
      await sendText(client, conversationId, "and eight seconds for the eggs")
      await stands(panel, "running", 2)
      await world.server.restart({
        whileStopped: () => new Promise((resolve) => setTimeout(resolve, 9_000)),
      })
      await stands(panel, "finished")
      await stands(window, "finished")
      await panel.getByText("Time’s up", { exact: true }).waitFor({ timeout: STEP_MS })
      const rang = await waitFor(
        async () => mine((await notices()).up),
        (up) => up.length === 1,
        abort,
        "one notice that the timer rang",
      )
      assert.equal(rang[0].title, "Time’s up: Eggs")

      await press(panel, "Done")
      await window.getByRole("button", { name: "Restart" }).waitFor({ timeout: STEP_MS })
      await waitFor(
        async () => mine((await notices()).up).length,
        (up) => up === 0,
        abort,
        "the notice to go once the timer is put away",
      )
      assert.equal(mine((await notices()).posted).length, 1)
      await stands(panel, "running")
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
      await hostWindow.close()
    }
  },
)

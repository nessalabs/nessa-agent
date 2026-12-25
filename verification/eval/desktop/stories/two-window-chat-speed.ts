import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import type { Window } from "../../src/api.ts"
import { openHostPage } from "../../src/host-window.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import { clickAt, pageClock, paintedAt, watchPaint } from "../pages/paint.ts"
import { percentile } from "../pages/frame-budget.ts"
import { chatRow } from "../pages/rows.ts"
import { shapedLink } from "../../src/shaped-link.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const SAMPLES = 40
const LIMIT_MS = 350
const MISS_MS = 5_000
const LINK = { roundTripMs: 100, megabits: 10 }
const SENT = '.workspace-message[data-role="user"]'

export default story(
  {
    rule: "CHATSPEED-001",
    scenario: "sent-message-shows-in-a-second-window-in-time",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "people.window",
      "agent.mock",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, agents, abort }) => {
    const timer = realTimer()
    const origin = world.gateway
    assert.ok(origin)
    const client = await people.owner.app()
    const link = await shapedLink(origin.url, LINK)
    const opened: Window[] = []
    try {
      const { sessionId: conversationId } = await newChat(client, { agent: "codex" })
      let answered = ""
      const nextAnswer = async () => {
        const { messages } = await waitFor(
          () => client.sessions.get({ sessionId: conversationId }),
          (view) => {
            const last = view.messages.at(-1)
            return last?.status === "completed" && last.turnId !== answered
          },
          abort,
          "the next turn to complete",
        )
        answered = messages.at(-1)?.turnId ?? answered
      }
      const reply = (text: string) =>
        agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [text] }, { do: "end" }],
        })
      await reply("ready")
      await sendText(client, conversationId, "opening turn")
      await nextAnswer()

      const show = async (page: Page) => {
        const row = chatRow(page, conversationId).first()
        await waitFor(
          () => row.isVisible(),
          (visible) => visible,
          abort,
          "the chat to be listed",
        )
        await row.click()
        await waitFor(
          () => page.locator(SENT).count(),
          (count) => count === 1,
          abort,
          "the opening turn to show",
        )
      }
      const sender = await people.owner.window("chromium", { host: "desktop" })
      opened.push(sender)
      const viewer = await people.owner.window("chromium", { host: "desktop" })
      opened.push(viewer)
      await openHostPage(viewer.page, {
        url: link.url,
        credential: readFileSync(origin.appTokenFile, "utf8").trim(),
      })
      await Promise.all([show(sender.page), show(viewer.page)])
      assert.ok(link.connections() > 0, "the viewer does not use the measured link")

      const dock = sender.page.locator(
        "[data-pane-key][data-pane-focused] .workspace-dock",
      )
      const sent: number[] = []
      const behind: number[] = []
      let uncertainty = 0
      for (let sample = 1; sample <= SAMPLES; sample += 1) {
        const marker = `speed-${String(sample).padStart(3, "0")}-${conversationId}`
        await reply(`seen ${sample}`)
        await dock.locator("[data-composer-field]").fill(marker.padEnd(256, "."))
        const [here, there] = await Promise.all([
          pageClock(sender.page),
          pageClock(viewer.page),
          watchPaint(sender.page, SENT, marker),
          watchPaint(viewer.page, SENT, marker),
        ])
        uncertainty = Math.max(uncertainty, here.uncertaintyMs + there.uncertaintyMs)
        const sentAt =
          (await clickAt(
            sender.page,
            dock.getByRole("button", { name: "Send", exact: true }),
          )) + here.offsetMs
        const [first, second] = await waitFor(
          () => Promise.all([paintedAt(sender.page), paintedAt(viewer.page)]),
          (painted) =>
            painted.every((at) => at !== null) || timer.now() - sentAt > MISS_MS,
          abort,
          `${marker} to show in both windows`,
        )
        assert.ok(first !== null, `${marker} never showed in the window that sent it`)
        const at = second === null ? Number.POSITIVE_INFINITY : second + there.offsetMs
        const shown = at - sentAt > MISS_MS ? Number.POSITIVE_INFINITY : at
        sent.push(shown - sentAt)
        behind.push(shown - (first + here.offsetMs))
        await nextAnswer()
      }
      const inOrder = (taken: readonly number[]) =>
        [...taken].sort((left, right) => left - right)
      const said = (taken: readonly number[]) =>
        [0.5, 0.95, 1]
          .map((share) => percentile(inOrder(taken), share).toFixed(0))
          .join("/")
      const report = `second window behind the first ${said(behind)} ms, behind the click ${said(sent)} ms (p50/p95/worst of ${sent.length}), clocks within ${uncertainty.toFixed(1)} ms`
      console.info(`[CHATSPEED-001] ${report}`)
      assert.ok(
        Math.min(...sent) >= LINK.roundTripMs / 2,
        `faster than its link: ${report}`,
      )
      assert.ok(Number.isFinite(Math.max(...sent)), `a message never arrived: ${report}`)
      assert.ok(
        percentile(inOrder(behind), 0.5) <= LIMIT_MS,
        `over ${LIMIT_MS} ms behind: ${report}`,
      )
      for (const window of opened) assert.deepEqual(window.errors(), [])
    } finally {
      for (const window of opened) await window.close().catch(() => {})
      await link.close()
      client.close()
    }
  },
)

import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText } from "../../turns/turns.ts"
import {
  anotherAppComes,
  askAloud,
  cardLeaves,
  openPanelPage,
  showField,
  strokeShows,
} from "../pages/hold-to-ask.ts"

const use = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool" as const,
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})

export default story(
  {
    rule: "ONSCREEN-020",
    scenario: "marks-on-the-screen",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const errors: string[] = []
    const opened = (path: string, height: number) =>
      openPanelPage({
        beside: hostWindow.page,
        path,
        height,
        endpoint: served.url.replace(/^http/, "ws"),
        credential: readFileSync(served.appTokenFile, "utf8").trim(),
        errors,
      })
    const panel = await opened("index.html", 760)
    const bar = await opened("ask.html", 280)
    const card = await opened("card.html", 420)
    const view = card.getByRole("region", { name: "Nessa" })
    const answered = async (count: number) => {
      const messages = await waitFor(
        async () => {
          const [chat] = (await client.sessions.list()).items
          return chat
            ? (await client.sessions.get({ sessionId: chat.sessionId })).messages
            : []
        },
        (all) => all.length === count && all.at(-1)?.status === "completed",
        abort,
        `ask ${count} to be answered`,
      )
      const last = messages.at(-1)
      assert.ok(last)
      return replyText(last)
    }
    try {
      await panel
        .locator('[data-slot="chat-tabs-messages"]')
        .waitFor({ timeout: STEP_MS })

      await showField(panel, { app: "Numbers" })
      const mark = { kind: "circle", from: { x: 200, y: 200 }, to: { x: 400, y: 300 } }
      const show = (args: Record<string, unknown>, save: string, says: string) =>
        codex.queueTurn({
          steps: [
            use("show_card", args, save),
            { do: "text", chunks: [says] },
            { do: "end" },
          ],
        })
      await show(
        {
          text: "These two belong together.",
          at: { x: 420, y: 420 },
          marks: [
            { ...mark, label: "Total" },
            { kind: "arrow", from: { x: 100, y: 600 }, to: { x: 300, y: 500 } },
          ],
        },
        "marked",
        "It is marked.",
      )
      await askAloud(bar, "What goes with what", abort)
      await answered(1)
      const label = card.getByText("Total", { exact: true })
      await label.waitFor({ timeout: STEP_MS })
      const drawn = card.locator(".screen-card-marks g")
      assert.equal(await drawn.count(), 2)
      await strokeShows(card, 0, "rgb(239, 85, 98)")
      const pointerShows = (opacity: string) =>
        waitFor(
          () =>
            card
              .locator(".screen-card-pointer")
              .evaluate((pointer) => getComputedStyle(pointer).opacity),
          (now) => now === opacity,
          abort,
          `the pointer's opacity to be ${opacity}`,
        )
      await pointerShows("1")
      const { width, height } = card.viewportSize() ?? { width: 0, height: 0 }
      const circle = await drawn.first().boundingBox()
      assert.ok(circle)
      assert.ok(Math.abs(circle.x - 0.2 * width) < 10, "the circle begins at its corner")
      assert.ok(Math.abs(circle.y - 0.2 * height) < 10, "and at its height")
      const under = await card.evaluate(
        ({ x, y }) => document.elementFromPoint(x, y)?.closest(".screen-card-marks"),
        { x: circle.x + 1, y: circle.y + circle.height / 2 },
      )
      assert.equal(under, null, "the mouse goes through a mark")

      await anotherAppComes(card)
      await label.waitFor({ state: "detached", timeout: STEP_MS })
      assert.equal(await drawn.count(), 0)
      await pointerShows("0")
      await view.getByText("These two belong together.").waitFor({ timeout: STEP_MS })
      await view.getByRole("button", { name: "Close" }).click()
      await cardLeaves(card)

      await show(
        { text: "This.", marks: [{ ...mark, kind: "pencil" }] },
        "refused",
        "${refused.meaning}",
      )
      await askAloud(bar, "And now", abort)
      const refused = await answered(2)
      assert.match(refused, /Mark 1 has a kind that is not there/)
      await cardLeaves(card)

      assert.deepEqual(errors, [])
    } finally {
      await card.close()
      await bar.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)

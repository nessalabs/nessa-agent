import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText } from "../../turns/turns.ts"
import {
  askAloud,
  cardLeaves,
  cardPlace,
  openPanelPage,
  showField,
} from "../pages/hold-to-ask.ts"

const SIGN = new URL(
  "../../../../crates/nessa-agent-tools/tests/conversation/station-sign.json",
  import.meta.url,
)
const sign = JSON.parse(readFileSync(SIGN, "utf8"))

const use = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool" as const,
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})

export default story(
  {
    rule: "ONSCREEN-026",
    scenario: "station-sign",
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
    const card = await opened("card.html", 480)
    await card.setViewportSize({ width: 540, height: 480 })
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

      await showField(panel, { app: "Safari" })
      await codex.queueTurn({
        steps: [
          use("show_card", { ...sign, copy: "9:14" }, "refused"),
          use("show_card", sign, "shown"),
          { do: "text", chunks: [sign.text, " ${refused.error}"] },
          { do: "end" },
        ],
      })
      await askAloud(bar, "How do I get to Atlantic Avenue", abort)
      assert.equal(await answered(1), `${sign.text} invalid_request`)
      const board = view.getByRole("region", { name: sign.trips.title })
      await board.waitFor({ timeout: STEP_MS })
      assert.equal(await view.getByRole("status").innerText(), sign.text)
      assert.deepEqual(
        (await board.getByRole("listitem").allInnerTexts()).map((row) =>
          row
            .split(/\s*\n\s*/)
            .filter(Boolean)
            .join(" | "),
        ),
        [
          "2 | Times Sq-42 St | 9:14 | 9:36",
          "Q | Times Sq-42 St | 9:17 | 9:40",
          "R | Delays",
        ],
      )
      const bullets = await board.locator("b").evaluateAll((all) =>
        all.map((bullet) => {
          const { backgroundColor, color } = getComputedStyle(bullet)
          return [backgroundColor, color]
        }),
      )
      const yellow = ["rgb(252, 204, 10)", "rgb(0, 0, 0)"]
      assert.deepEqual(bullets, [
        ["rgb(238, 53, 46)", "rgb(255, 255, 255)"],
        yellow,
        yellow,
      ])
      await view.getByText("Found by Nessa on mta.info timetable").waitFor()
      const place = await cardPlace(card)
      assert.deepEqual(place, sign.at, "the pointer stands on the spot")
      await view.getByRole("button", { name: "Close" }).click()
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

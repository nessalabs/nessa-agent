import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText } from "../../turns/turns.ts"
import {
  askAloud,
  cardLeaves,
  cardPlace,
  copiedFrom,
  openPanelPage,
  showField,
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
    rule: "ONSCREEN-015",
    scenario: "line-beside-the-spot",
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
      await codex.queueTurn({
        steps: [
          use(
            "show_card",
            {
              text: "Tax is already in this total.",
              at: { x: 900, y: 900 },
              copy: "Total 41.20",
            },
            "shown",
          ),
          { do: "text", chunks: ["It is in the total."] },
          { do: "end" },
        ],
      })
      await askAloud(bar, "Is tax in this", abort)
      await answered(1)
      await view.getByText("Tax is already in this total.").waitFor({ timeout: STEP_MS })
      assert.deepEqual(await cardPlace(card), { x: 900, y: 900 })

      const close = view.getByRole("button", { name: "Close" })
      const seen = () =>
        close.evaluate((cross) => Number(getComputedStyle(cross).opacity))
      assert.equal(await seen(), 0, "the cross waits for the mouse")
      await view.getByRole("button", { name: "Copy" }).click()
      await view.getByRole("button", { name: "Copied" }).waitFor({ timeout: STEP_MS })
      assert.equal(await copiedFrom(card), "Total 41.20")
      await waitFor(seen, (opacity) => opacity === 1, abort, "the cross under the mouse")
      await close.click()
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

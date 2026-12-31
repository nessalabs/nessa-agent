import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText } from "../../turns/turns.ts"
import { askAloud, cardLeaves, openPanelPage, showField } from "../pages/hold-to-ask.ts"

const LOCK = new URL(
  "../../../../crates/nessa-agent-tools/tests/conversation/canal-lock.json",
  import.meta.url,
)
const LONGEST =
  "The boat has to reach the higher river, which lies so far above this one that it can’t simply sail on from here to there."
const lock = { ...JSON.parse(readFileSync(LOCK, "utf8")), text: LONGEST }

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
    scenario: "drawing-step-by-step",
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
          use("show_card", lock, "drawn"),
          { do: "text", chunks: ["That is how a lock works."] },
          { do: "end" },
        ],
      })
      await askAloud(bar, "How does a lock work", abort)
      await answered(1)
      const next = view.getByRole("button", { name: "Next" })
      const back = view.getByRole("button", { name: "Back" })
      const says = () => view.getByRole("status").innerText()
      const step = (number: number) =>
        view
          .getByRole("img", { name: `Step ${number} of 4` })
          .waitFor({ timeout: STEP_MS })
      await step(1)
      assert.equal(await says(), LONGEST)
      assert.ok(await back.isDisabled(), "there is nothing before the first step")
      const cornerOf = async (button: typeof next) => {
        const box = await button.boundingBox()
        return box && [box.x, box.y, box.width, box.height].map(Math.round)
      }
      await card.waitForFunction(() => {
        const drawn = document.querySelector(".screen-card")
        if (!drawn) return false
        const { transform } = getComputedStyle(drawn)
        return transform === "none" || transform === "matrix(1, 0, 0, 1, 0, 0)"
      })
      const place = await cornerOf(next)
      const boat = () =>
        view
          .locator('g[data-color="red"]')
          .evaluate((hull) => (hull as SVGElement).style.transform)
      const steps = [await boat()]
      for (const number of [2, 3, 4]) {
        await next.click()
        await step(number)
        steps.push(await boat())
      }
      assert.equal(new Set(steps).size, 4, "the boat moves in every step")
      const water = view.locator('g[data-color="blue"] rect').nth(1)
      assert.match(await water.evaluate((box) => box.style.transform), /scaleY\(2\.15/)
      const again = view.getByRole("button", { name: "See it again" })
      assert.deepEqual(await cornerOf(again), place, "the button stays under the mouse")
      await back.click()
      await step(3)
      assert.equal(await boat(), steps[2], "going back shows the same step")
      await next.click()
      await again.click()
      await step(1)
      assert.equal(await boat(), steps[0])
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

import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText } from "../../turns/turns.ts"
import { askAloud, cardLeaves, openPanelPage, showField } from "../pages/hold-to-ask.ts"

const LOCK = new URL(
  "../../../../crates/nessa-agent-tools/tests/conversation/canal-lock.json",
  import.meta.url,
)
const lock = JSON.parse(readFileSync(LOCK, "utf8")).drawing
const [, inside, { text: _, ...risen }] = lock.steps
const GUESS = {
  text: "Water runs in. Where will it stop? Drag the line.",
  drawing: {
    parts: lock.parts,
    steps: [{ moved: inside.moved }, risen],
    guess: {
      way: "height",
      answer: 393,
      within: 40,
      right: "Yes. It stops level with the higher river.",
      low: "Higher than that. It rises until it is level with the river it came from.",
      high: "Not that high. It stops level with the river it came from.",
    },
  },
}

const cornerOf = async (button: Locator) => {
  const box = await button.boundingBox()
  return box && [box.x + box.width, box.y, box.height].map(Math.round).join(" ")
}

const use = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool" as const,
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})

export default story(
  {
    rule: "ONSCREEN-021",
    scenario: "guess-before-the-answer",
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
          use("show_card", GUESS, "drawn"),
          { do: "text", chunks: ["Have a guess."] },
          { do: "end" },
        ],
      })
      await askAloud(bar, "How high does the water get", abort)
      await answered(1)
      const button = (name: string) => view.getByRole("button", { name })
      const says = () => view.getByRole("status").innerText()
      const nowSays = (text: string) =>
        view.getByRole("status").filter({ hasText: text }).waitFor({ timeout: STEP_MS })
      const water = () =>
        view
          .locator('g[data-color="blue"] rect')
          .nth(1)
          .evaluate((box) => box.style.transform)
      const line = view.getByRole("slider", { name: "Your guess" })
      await line.waitFor({ timeout: STEP_MS })
      assert.equal(await says(), GUESS.text)
      assert.equal(await button("Next").count(), 0, "nothing goes past the question")
      assert.ok(await button("Check my guess").isDisabled(), "the line has not moved")
      assert.equal(
        await line.getAttribute("aria-valuenow"),
        "450",
        "it starts in the middle",
      )
      const before = await water()

      const box = await line.boundingBox()
      assert.ok(box)
      const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
      await card.mouse.move(x, y)
      await card.mouse.down()
      await card.mouse.move(x, y - 20, { steps: 4 })
      const at = Number(await line.getAttribute("aria-valuenow"))
      assert.ok(at < 420 && at > 330, `the line follows the mouse, and is at ${at}`)
      await card.mouse.move(x, y - 400, { steps: 4 })
      assert.equal(
        await line.getAttribute("aria-valuenow"),
        "0",
        "it stays in the drawing",
      )
      await card.mouse.up()
      assert.equal(await water(), before, "nothing shows before the guess")
      const place = await cornerOf(button("Check my guess"))
      await button("Check my guess").click()

      await nowSays(GUESS.drawing.guess.high)
      assert.match(await water(), /scaleY\(2\.15/)
      assert.equal(await line.getAttribute("aria-valuenow"), "0", "the guess stays")
      assert.equal(await line.getAttribute("aria-disabled"), "true")
      assert.equal(await cornerOf(button("See it again")), place, "under the mouse")
      await button("Back").click()
      await nowSays(GUESS.text)
      await button("Next").click()
      await nowSays(GUESS.drawing.guess.high)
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

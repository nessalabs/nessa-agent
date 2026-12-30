import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText } from "../../turns/turns.ts"
import {
  askAloud,
  cardHasKeys,
  cardLeaves,
  openPanelPage,
  showField,
} from "../pages/hold-to-ask.ts"

const QUESTION = "Why does the boat go up?"
const HINT = "Not quite. Nothing pulls the boat. What is changing underneath it?"
const TOLD = "Water runs in from the higher river. The boat floats, so it rises with it."

const PERSON = '.workspace-message[data-role="user"]'

const use = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool" as const,
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})

export default story(
  {
    rule: "ONSCREEN-024",
    scenario: "say-it-back",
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

      const field = view.getByRole("textbox", { name: "Your answer" })
      const button = (name: string) => view.getByRole("button", { name })
      const canWrite = () =>
        waitFor(
          () => field.isEditable(),
          (can) => can,
          abort,
          "the card to take an answer",
        )

      await showField(panel, { text: "My notes:" })
      await codex.queueTurn({
        steps: [use("show_card", { text: QUESTION, reply: {} }, "asked"), { do: "end" }],
      })
      await askAloud(bar, "Teach me how a canal lock works", abort)
      await answered(1)
      await view.getByText(QUESTION).waitFor({ timeout: STEP_MS })
      await canWrite()
      assert.equal(await button("Show me").count(), 0, "only after a try")
      assert.ok(await button("Check").isDisabled(), "nothing is written yet")
      assert.equal(await cardHasKeys(card), false, "a card never takes the keyboard")
      await field.click()
      assert.ok(await cardHasKeys(card))
      await card.keyboard.type("Something pulls it")
      await card.keyboard.press("Shift+Enter")
      await card.keyboard.type("with a rope")

      await codex.queueTurn({
        steps: [
          use("read_field", {}, "read"),
          use("show_card", { text: HINT, reply: { tried: true } }, "hinted"),
          { do: "text", chunks: ["Still in ${read.before}"] },
          { do: "end" },
        ],
      })
      await card.keyboard.press("Enter")
      const hinted = await answered(2)
      assert.ok(hinted.includes("Still in My notes:"), hinted)
      await view.getByText(HINT).waitFor({ timeout: STEP_MS })
      assert.equal(await field.inputValue(), "", "a new card starts empty")
      assert.equal(await cardHasKeys(card), false, "the keyboard went back")

      await canWrite()
      await codex.queueTurn({
        steps: [use("show_card", { text: TOLD }, "told"), { do: "end" }],
      })
      await button("Show me").click()
      await answered(3)
      await view.getByText(TOLD).waitFor({ timeout: STEP_MS })
      assert.equal(await field.count(), 0)
      const said = await panel.locator(PERSON).allInnerTexts()
      assert.deepEqual(said.slice(-2), ["Something pulls it\nwith a rope", "Show me"])
      await button("Close").click()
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

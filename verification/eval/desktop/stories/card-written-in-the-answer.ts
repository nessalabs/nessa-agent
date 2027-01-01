import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, seedConversation } from "../../turns/turns.ts"
import { openPanelPage, showField, strokeShows } from "../pages/hold-to-ask.ts"

const COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const DRAWN = ".screen-card-marks g"
const PICTURE = "svg[aria-label='What Nessa drew on the screen']"
const FIRST = [
  "Here.\n\n```screen\nsay A small ",
  "house.\nline blue 300,500 400,400 500,500\n",
  "swirl 1,1\n",
]
const REST = ["box brown 320,500 480,600 | Home\n", "point 400,620\n```\n\nDone."]

export default story(
  {
    rule: "ONSCREEN-044",
    scenario: "drawn-while-written",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed the panel chat",
      abort,
      "full",
    )
    const title = "Panel chat"
    await client.sessions.rename({ sessionId: conversationId, title })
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
    const card = await opened("card.html", 760)
    await card.setViewportSize({ width: 1000, height: 760 })
    const say = async (words: string) => {
      await panel.locator(COMPOSER).click({ timeout: STEP_MS })
      await panel.keyboard.type(words)
      await panel.keyboard.press("Enter")
    }
    const answered = (words: string) =>
      waitFor(
        async () => {
          const { messages } = await client.sessions.get({ sessionId: conversationId })
          return messages.find((each) => each.userText === words)?.status
        },
        (status) => status === "completed",
        abort,
        `"${words}" to be answered`,
      )
    try {
      await panel.locator('[data-slot="chat-tabs-messages"]').click({ timeout: STEP_MS })
      await panel
        .locator("[data-slot=conversation-history-item]")
        .filter({ hasText: title })
        .first()
        .click({ timeout: STEP_MS })
      await showField(panel, { app: "Notes", text: "" })

      const asked = "draw a house"
      const look = {
        do: "tool" as const,
        title: "look_at_screen",
        call: { server: "nessa-agents", tool: "look_at_screen", arguments: {} },
      }
      await codex.queueTurn({
        steps: [
          look,
          { do: "text", chunks: FIRST },
          { do: "pause", ms: 4_000 },
          { do: "text", chunks: REST, continues: true },
          { do: "end" },
        ],
      })
      await say(asked)
      await card.getByText("A small house.").waitFor({ timeout: STEP_MS })
      await strokeShows(card, 0, "rgb(47, 116, 171)")
      const { messages } = await client.sessions.get({ sessionId: conversationId })
      assert.equal(
        messages.find((each) => each.userText === asked)?.status,
        "running",
        "the line shows while the agent still writes",
      )
      assert.equal(await card.locator(DRAWN).count(), 1)
      assert.equal(await card.getByText("Home", { exact: true }).count(), 0)
      await panel.locator(PICTURE).waitFor({ timeout: STEP_MS })

      await card
        .locator("[data-drawn]", { hasText: "Home" })
        .waitFor({ timeout: STEP_MS })
      await answered(asked)
      assert.equal(await card.locator(DRAWN).count(), 2)
      await strokeShows(card, 1, "rgb(123, 107, 86)")
      await panel.getByText("Done.", { exact: true }).waitFor({ timeout: STEP_MS })
      assert.equal(await panel.locator(`${PICTURE} g`).count(), 2)
      for (const line of ["line blue", "```", "point 400", "swirl"])
        assert.equal(
          await panel.getByText(line).count(),
          0,
          `the chat does not show "${line}"`,
        )

      const next = "and when should I water?"
      const picked = "At seven"
      await codex.queueTurn({
        steps: [
          {
            do: "text",
            chunks: ["```screen\nsay When?\nchoice At seven | Before the sun\n```"],
          },
          { do: "end" },
        ],
      })
      await say(next)
      const choice = card.getByRole("button", { name: picked })
      await choice.waitFor({ timeout: STEP_MS })
      await answered(next)
      const frames = (await codex.frames()).map(({ frame }) => JSON.stringify(frame))
      const heard = frames.find((frame) => frame.includes(next)) ?? ""
      assert.match(heard, /this did not show: .*swirl 1,1/)
      assert.match(heard, /this card was on their screen.*A small house/)

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Good."] }, { do: "end" }],
      })
      await choice.click({ timeout: STEP_MS })
      await answered(picked)
      assert.deepEqual(errors, [])
    } finally {
      await card.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)

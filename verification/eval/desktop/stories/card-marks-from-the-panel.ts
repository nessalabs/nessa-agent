import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText, seedConversation } from "../../turns/turns.ts"
import { openPanelPage, showField } from "../pages/hold-to-ask.ts"

const COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const ASKED = "where is the total?"
const TOLD = "In this turn you can"

const use = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool" as const,
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})

export default story(
  {
    rule: "ONSCREEN-036",
    scenario: "marks-from-the-panel",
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
    const card = await opened("card.html", 420)
    const say = async (words: string) => {
      await panel.locator(COMPOSER).click({ timeout: STEP_MS })
      await panel.keyboard.type(words)
      await panel.keyboard.press("Enter")
      const answered = await waitFor(
        async () => {
          const { messages } = await client.sessions.get({ sessionId: conversationId })
          return messages.find((each) => each.userText === words)
        },
        (turn) => turn?.status === "completed" || turn?.status === "failed",
        abort,
        `"${words}" to be answered`,
      )
      assert.ok(answered)
      return replyText(answered)
    }
    const told = async (words: string) => {
      const frames = (await codex.frames()).map(({ frame }) => JSON.stringify(frame))
      return frames.filter((frame) => frame.includes(TOLD) && frame.includes(words))
        .length
    }
    try {
      await panel.locator('[data-slot="chat-tabs-messages"]').click({ timeout: STEP_MS })
      await panel
        .locator("[data-slot=conversation-history-item]")
        .filter({ hasText: title })
        .first()
        .click({ timeout: STEP_MS })

      await showField(panel, { app: "Numbers", text: "Total 12" })
      const mark = {
        kind: "circle",
        from: { x: 200, y: 200 },
        to: { x: 400, y: 300 },
        label: "Total",
      }
      const shown = { text: "Here it is.", marks: [mark] }
      await codex.queueTurn({
        steps: [
          use("show_card", shown, "early"),
          use("type_text", { text: "13", reading: 1 }, "typed"),
          use("look_at_screen", {}, "looked"),
          use("show_card", shown, "marked"),
          {
            do: "text",
            chunks: [
              "${early.error} / ${typed.error} / ${looked.spots} / ${looked.safe.to.x} / ${marked.shown}",
            ],
          },
          { do: "end" },
        ],
      })
      const said = await say(ASKED)
      assert.match(said, /^look_first \/ not_asked_here \/ Count at.* \/ 700 \/ true$/)
      await card.getByText("Total", { exact: true }).waitFor({ timeout: STEP_MS })
      assert.equal(await card.locator(".screen-card-marks g").count(), 1)
      assert.ok(
        (await told(ASKED)) > 0,
        "the agent is told what this message lets it use",
      )

      for (const [code, words, meaning] of [
        ["moved", "and once more?", /^moved \/ The line shows, but nothing points/],
        ["on_panel", "and under here?", /^on_panel \/ The line shows.* own panel/],
      ] as const) {
        await panel.evaluate(
          (hides) => Object.assign(window, { __fakeHostHidesMarks: hides }),
          code,
        )
        await codex.queueTurn({
          steps: [
            use("look_at_screen", {}, "looked"),
            use("show_card", { ...shown, text: "Look here." }, "marked"),
            { do: "text", chunks: ["${marked.error} / ${marked.meaning}"] },
            { do: "end" },
          ],
        })
        assert.match(await say(words), meaning)
        await card.getByText("Look here.").waitFor({ timeout: STEP_MS })
        assert.equal(await card.locator(".screen-card-marks g").count(), 0)
      }
      const frames = (await codex.frames()).map(({ frame }) => JSON.stringify(frame))
      const asked = (words: string) =>
        frames.find((frame) => frame.includes(TOLD) && frame.includes(words)) ?? ""
      assert.doesNotMatch(asked(ASKED), /this card was on their screen/)
      const next = asked("and once more?")
      assert.match(next, /this card was on their screen.*Here it is\..*circle.*Total/)
      const last = asked("and under here?")
      assert.match(last, /this card was on their screen.*Look here\./)
      assert.doesNotMatch(last, /circle/, "marks that left are not told of")

      await showField(panel, null)
      const plain = "and what is it for?"
      await codex.queueTurn({
        steps: [
          use("look_at_screen", {}, "looked"),
          { do: "text", chunks: ["${looked.error}"] },
          { do: "end" },
        ],
      })
      assert.equal(await say(plain), "not_asked_here")
      assert.equal(await told(plain), 0, "and nothing when there is no screen to use")
      assert.deepEqual(errors, [])
    } finally {
      await card.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)

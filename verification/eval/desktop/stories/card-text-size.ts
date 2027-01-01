import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import { STEP_MS, seedConversation } from "../../turns/turns.ts"
import { openPanelPage, showField } from "../pages/hold-to-ask.ts"

const COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const SIZE = ".screen-card-text-size"

export default story(
  {
    rule: "ONSCREEN-049",
    scenario: "text-size",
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

      const shown = async (words: string, size: number) => {
        const line = card.getByText(words)
        await line.waitFor({ timeout: STEP_MS })
        await waitFor(
          () => line.evaluate((element) => getComputedStyle(element).fontSize),
          (now) => now === `${size}px`,
          abort,
          `"${words}" to be ${size} points`,
        )
      }
      const writes = async (asked: string, lines: string) => {
        await codex.queueTurn({
          steps: [
            { do: "text", chunks: [`\`\`\`screen\n${lines}\n\`\`\`\n\nDone.`] },
            { do: "end" },
          ],
        })
        await say(asked)
        await answered(asked)
      }

      const long = "Plugins is in the list on the left, under Settings."
      await writes("where are my plugins?", `say ${long}`)
      await shown(long, 14)
      const before = await card.locator(".screen-card").boundingBox()
      await card.getByText(long).hover({ timeout: STEP_MS })
      const button = await card.locator(SIZE).boundingBox()
      assert.ok(button && before)
      const at = { x: button.x + button.width / 2, y: button.y + button.height / 2 }
      await card.mouse.move(at.x, at.y)
      for (const size of [16, 19, 23]) {
        await card.mouse.down()
        await card.mouse.up()
        await shown(long, size)
        const under = await card.evaluate(
          ({ x, y }) => document.elementFromPoint(x, y)?.getAttribute("aria-label"),
          at,
        )
        assert.match(under ?? "", /^Text size/, "the button stays under the mouse")
      }
      const after = await card.locator(".screen-card").boundingBox()
      assert.ok(after && after.width > before.width && after.height > before.height)

      const better = "Is this better?"
      await writes("even bigger please", `text larger\nsay ${better}`)
      await shown(better, 28)
      assert.equal(await panel.getByText("text larger").count(), 0)

      const settings = hostWindow.page
      await openSettings(settings, abort, "Appearance")
      const slider = settings.getByRole("slider", { name: "Text on Nessa’s cards" })
      await slider.waitFor({ timeout: STEP_MS })
      assert.equal(await slider.getAttribute("aria-valuetext"), "Largest")
      await slider.press("Home")
      await settings.getByText("Small", { exact: true }).waitFor({ timeout: STEP_MS })
      const last = "All small again."
      await writes("and now?", `say ${last}`)
      await shown(last, 13)
      assert.deepEqual(errors, [])
    } finally {
      await card.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)

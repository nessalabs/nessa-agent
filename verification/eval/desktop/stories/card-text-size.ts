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
            {
              do: "tool",
              title: "look_at_screen",
              call: { server: "nessa-agents", tool: "look_at_screen", arguments: {} },
            },
            { do: "text", chunks: [`\`\`\`screen\n${lines}\n\`\`\`\n\nDone.`] },
            { do: "end" },
          ],
        })
        await say(asked)
        await answered(asked)
      }
      const presses = async (words: string, sizes: readonly number[]) => {
        await card.getByText(words).hover({ timeout: STEP_MS })
        const button = await card.locator(SIZE).boundingBox()
        assert.ok(button)
        const at = { x: button.x + button.width / 2, y: button.y + button.height / 2 }
        await card.mouse.move(at.x, at.y)
        for (const [turn, size] of sizes.entries()) {
          await card.mouse.down()
          await card.mouse.up()
          await shown(words, size)
          const there = { x: at.x + (turn % 2 ? 0 : 1), y: at.y }
          await card.mouse.move(there.x, there.y)
          await card.evaluate(
            () =>
              new Promise((done) => requestAnimationFrame(() => setTimeout(done, 50))),
          )
          const under = await card.evaluate(({ x, y }) => {
            const found = document.elementFromPoint(x, y)
            return {
              is: found?.getAttribute("aria-label"),
              isOver: found?.closest("[data-over]") !== null,
            }
          }, there)
          assert.match(
            under.is ?? "",
            /^Text size/,
            `at ${size} the button is under the mouse`,
          )
          assert.ok(under.isOver, `at ${size} the card takes the next press`)
        }
        await card.mouse.move(5, 5)
      }

      const long = "Plugins is in the list on the left, under Settings."
      await writes("where are my plugins?", `say ${long}\npoint 100,100`)
      await shown(long, 14)
      const box = () => card.locator(".screen-card").boundingBox()
      const before = await box()
      await presses(long, [16, 19, 23, 28])
      const after = await box()
      assert.ok(before && after)
      assert.ok(after.width > before.width && after.height > before.height)
      await presses(long, [13, 14, 16])

      const far = "And this is where you turn one of them off again."
      await writes("and how do I turn one off?", `say ${far}\npoint 950,900`)
      await shown(far, 16)
      await presses(far, [19, 23, 28, 13, 14, 16, 19, 23])

      await card.setViewportSize({ width: 1000, height: 190 })
      await shown(far, 19)
      const fitted = await box()
      assert.ok(fitted && fitted.height <= 190 - 96, "a card too tall is made to fit")
      await card.setViewportSize({ width: 440, height: 760 })
      await shown(far, 16)
      const narrow = await box()
      assert.ok(narrow && narrow.width <= 440 - 40, "a card too wide is made to fit")
      await card.setViewportSize({ width: 1000, height: 760 })
      await shown(far, 23)

      const quickly = (times: number) =>
        card.locator(SIZE).evaluate((button: HTMLElement, clicks) => {
          for (let click = 0; click < clicks; click++) button.click()
        }, times)
      await quickly(5)
      await shown(far, 19)
      await quickly(1)
      await shown(far, 23)

      await card.getByText(far).hover({ timeout: STEP_MS })
      const clicked = await card.locator(SIZE).evaluate((button: HTMLElement) => {
        const { left, top, width, height } = button.getBoundingClientRect()
        const at = { clientX: left + width / 2, clientY: top + height / 2, bubbles: true }
        button.dispatchEvent(new MouseEvent("click", { ...at, detail: 1 }))
        window.dispatchEvent(new PointerEvent("pointermove", at))
        return { x: at.clientX, y: at.clientY }
      })
      await shown(far, 28)
      const kept = await card.locator(SIZE).boundingBox()
      assert.ok(kept)
      const off = Math.hypot(
        kept.x + kept.width / 2 - clicked.x,
        kept.y + kept.height / 2 - clicked.y,
      )
      assert.ok(off <= 2, `a click before the next mouse reading moved it ${off} points`)
      await quickly(5)
      await shown(far, 23)

      const better = "Is this better? You can read it from a little further away now."
      await writes("even bigger please", `text larger\nsay ${better}`)
      await shown(better, 28)
      await card.getByText(better).hover({ timeout: STEP_MS })
      assert.equal(await panel.getByText("text larger").count(), 0)

      const settings = hostWindow.page
      await settings.bringToFront()
      await openSettings(settings, abort, "Appearance")
      const slider = settings.getByRole("slider", { name: "Text on Nessa’s cards" })
      await slider.waitFor({ timeout: STEP_MS })
      assert.equal(await slider.getAttribute("aria-valuetext"), "Largest")
      await slider.press("Home")
      await settings.getByText("Small", { exact: true }).waitFor({ timeout: STEP_MS })
      await card.bringToFront()
      await shown(better, 13)
      await card.mouse.move(5, 5)
      const last = "All small again."
      await panel.bringToFront()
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

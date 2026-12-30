import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, isEnded, seedConversation } from "../../turns/turns.ts"
import { selectWordsIn } from "../pages/transcript.ts"

const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"
const PANEL_COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const REPLY = "The cache lives in the gateway process memory and resets on restart."
const PASSAGE = "The cache lives in the gateway process memory"

export default story(
  {
    rule: "QUOTE-005",
    scenario: "panel-quote-comment-edit-send",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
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
      "seed panel quotes chat",
      abort,
      "ask",
    )
    const title = "Panel quotes chat"
    await client.sessions.rename({ sessionId: conversationId, title })

    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const panel = await hostWindow.page.context().newPage()
    const errors: string[] = []
    panel.on("pageerror", (error) => errors.push(error.message))
    try {
      await panel.setViewportSize({ width: 420, height: 760 })
      await panel.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential,
        panel: true,
      })
      await panel.goto(`${new URL(hostWindow.page.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      await panel.locator(PANEL_MESSAGES).click({ timeout: STEP_MS })
      await panel
        .locator(PANEL_LIST_ROW)
        .filter({ hasText: title })
        .first()
        .click({ timeout: STEP_MS })

      const composer = panel.locator(PANEL_COMPOSER)
      const type = async (text: string, key: string) => {
        await composer.click({ timeout: STEP_MS })
        await panel.keyboard.type(text)
        await panel.keyboard.press(key)
      }
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [REPLY] }, { do: "end" }],
      })
      await type("where is the cache?", "Enter")
      const reply = panel.locator("p").filter({ hasText: REPLY }).first()
      await reply.waitFor({ timeout: STEP_MS })

      const pill = panel.locator("[data-quote-selection]")
      const tile = panel.locator("[data-quote-tile]")
      const field = pill.getByRole("textbox", { name: "Comment on the selection" })
      const quote = async (comment: string) => {
        await selectWordsIn(reply, PASSAGE)
        await pill
          .getByRole("button", { name: "Comment", exact: true })
          .click({ timeout: STEP_MS })
        await field.fill(comment)
        await field.press("Enter")
        await tile.waitFor({ timeout: STEP_MS })
        assert.equal(await pill.count(), 0, "the pill goes once the quote is held")
      }

      await reply.click({ clickCount: 3, timeout: STEP_MS })
      await pill.waitFor({ timeout: STEP_MS })
      const [pillBox, panelBox] = await Promise.all([
        pill.boundingBox(),
        panel.locator(".nessa-panel").boundingBox(),
      ])
      assert.ok(
        pillBox &&
          panelBox &&
          pillBox.x >= panelBox.x &&
          pillBox.x + pillBox.width <= panelBox.x + panelBox.width,
        `the pill is inside the panel: ${JSON.stringify({ pillBox, panelBox })}`,
      )
      await panel.keyboard.press("Escape")
      await pill.waitFor({ state: "detached", timeout: STEP_MS })

      await selectWordsIn(reply, "The")
      await pill.getByRole("button", { name: "Comment", exact: true }).click()
      await field.waitFor({ timeout: STEP_MS })
      const inside = async () => {
        const box = await pill.boundingBox()
        return !!box && !!panelBox && box.x >= panelBox.x + 8
      }
      await waitFor(inside, (kept) => kept, abort, "the open field to keep off the edge")
      await field.press("Escape")
      await panel.keyboard.press("Escape")
      await pill.waitFor({ state: "detached", timeout: STEP_MS })

      await quote("Is that safe?")
      await tile.getByRole("button", { name: "Open quote: Is that safe?" }).click()
      const sheet = panel.locator(".nessa-detail-sheet")
      const comment = sheet.getByRole("textbox", { name: "Comment" })
      assert.equal(await comment.inputValue(), "Is that safe?")
      assert.equal((await sheet.locator("blockquote").textContent())?.trim(), PASSAGE)
      await comment.fill("Is that safe across restarts?")
      await sheet.getByRole("button", { name: "Done" }).click()
      await sheet.waitFor({ state: "detached", timeout: STEP_MS })

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Checked."] }, { do: "end" }],
      })
      await type("Please check.", "Enter")
      await tile.waitFor({ state: "detached", timeout: STEP_MS })
      const written = (said: string, words: string) =>
        `<chat-quote>\n> ${PASSAGE}\n\n${said}\n</chat-quote>\n\n${words}`
      const answered = (text: string) =>
        waitFor(
          async () => {
            for (const { sessionId } of (await client.sessions.list()).items) {
              const view = await client.sessions.get({ sessionId })
              const turn = view.messages.find((message) => message.userText === text)
              if (turn) return { sessionId, turn }
            }
            return undefined
          },
          (found) => found !== undefined && isEnded(found.turn.status),
          abort,
          `the agent to answer: ${text}`,
        )
      const here = await answered(
        written("Is that safe across restarts?", "Please check."),
      )
      assert.equal(here?.sessionId, conversationId)

      const sent = panel.locator("[data-sent-quote]")
      await sent
        .filter({ hasText: "Is that safe across restarts?" })
        .waitFor({ timeout: STEP_MS })
      assert.equal(
        await panel.getByText("<chat-quote>").count(),
        0,
        "the message never shows the block as written",
      )
      await sent.click()
      assert.equal((await sheet.locator("blockquote").textContent())?.trim(), PASSAGE)
      assert.equal(await comment.count(), 0, "a sent quote is only read")
      await sheet.getByRole("button", { name: "Done" }).click()
      await sheet.waitFor({ state: "detached", timeout: STEP_MS })

      await quote("Look into this")
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Looked."] }, { do: "end" }],
      })
      await type("in a new tab", "ControlOrMeta+Enter")
      await tile.waitFor({ state: "detached", timeout: STEP_MS })
      const beside = await answered(written("Look into this", "in a new tab"))
      assert.notEqual(beside?.sessionId, conversationId, "the quote went to the new tab")
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
    }
  },
)

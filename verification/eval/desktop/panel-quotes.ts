import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../src/desktop-host.mjs"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { STEP_MS, isEnded, seedConversation } from "../turns/turns.ts"
import { giveMicrophone, openMicrophones, say, SPEAK } from "./pages/dictation.ts"
import { selectWordsIn } from "./pages/transcript.ts"

const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"
const PANEL_COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const REPLY = "The cache lives in the gateway process memory and resets on restart."
const PASSAGE = "The cache lives in the gateway process memory"

export async function repliesToSelectedWords(
  { world, people, abort }: CheckContext,
  engine: "chromium" | "webkit",
) {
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

  const hostWindow = await people.owner.window(engine, { host: "desktop" })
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
    const field = pill.getByRole("textbox", { name: "Write a reply" })
    const speak = pill.getByRole("button", { name: SPEAK, exact: true })
    const DRAFT = "half a thought"
    await composer.click({ timeout: STEP_MS })
    await panel.keyboard.type(DRAFT)

    await reply.click({ clickCount: 3, timeout: STEP_MS })
    await field.waitFor({ timeout: STEP_MS })
    await speak.waitFor({ timeout: STEP_MS })
    assert.equal(await pill.getByRole("button").count(), 1, "only the microphone")
    const panelBox = await panel.locator(".nessa-panel").boundingBox()
    const inside = async () => {
      const box = await pill.boundingBox()
      return (
        !!box &&
        !!panelBox &&
        box.x >= panelBox.x + 4 &&
        box.x + box.width <= panelBox.x + panelBox.width - 4
      )
    }
    assert.ok(await inside(), "the reply is inside the panel")
    assert.equal(
      (await panel.evaluate(() => getSelection()?.toString()))?.trim(),
      REPLY,
      "the words stay selected, to copy",
    )
    await panel.keyboard.press("Escape")
    await pill.waitFor({ state: "detached", timeout: STEP_MS })

    await selectWordsIn(reply, "The")
    await field.waitFor({ timeout: STEP_MS })
    assert.ok(await inside(), "the reply keeps off the edge")

    const written = (words: string) =>
      `<chat-quote>\n> ${PASSAGE}\n</chat-quote>\n\n${words}`
    const answered = (text: string) =>
      waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).messages.find(
            (message) => message.userText === text,
          ),
        (found) => found !== undefined && isEnded(found.status),
        abort,
        `the agent to answer: ${text}`,
      )
    const answers = (words: string) =>
      codex.queueTurn({ steps: [{ do: "text", chunks: [words] }, { do: "end" }] })
    const keptDraft = async () =>
      assert.equal((await composer.textContent())?.trim(), DRAFT, "the draft stays")

    await answers("Checked.")
    await reply.click({ timeout: STEP_MS })
    await selectWordsIn(reply, PASSAGE)
    await field.waitFor({ timeout: STEP_MS })
    await panel.keyboard.type("Is that safe?")
    assert.equal(await field.inputValue(), "Is that safe?")
    await panel.keyboard.press("Enter")
    await pill.waitFor({ state: "detached", timeout: STEP_MS })
    await answered(written("Is that safe?"))
    await keptDraft()

    const sent = panel.locator("[data-sent-quote]")
    await sent.first().waitFor({ timeout: STEP_MS })
    assert.equal(
      await panel.getByText("<chat-quote>").count(),
      0,
      "the message never shows the block as written",
    )
    const sheet = panel.locator(".nessa-detail-sheet")
    await sent.first().click()
    assert.equal((await sheet.locator("blockquote").textContent())?.trim(), PASSAGE)
    await sheet.getByRole("button", { name: "Done" }).click()
    await sheet.waitFor({ state: "detached", timeout: STEP_MS })

    await giveMicrophone(panel)
    await answers("Heard.")
    await selectWordsIn(reply, PASSAGE)
    await speak.click({ timeout: STEP_MS })
    await say(panel, "What about restarts?")
    await waitFor(
      () => field.inputValue(),
      (words) => words === "What about restarts?",
      abort,
      "the spoken words to show in the reply",
    )
    await panel.keyboard.press("Enter")
    await speak.waitFor({ timeout: STEP_MS })
    assert.equal(await openMicrophones(panel), 0, "the microphone is off")
    assert.equal(await field.inputValue(), "What about restarts?")
    await panel.keyboard.press("Enter")
    await pill.waitFor({ state: "detached", timeout: STEP_MS })
    await answered(written("What about restarts?"))
    await keptDraft()
    assert.deepEqual(errors, [])
  } finally {
    await panel.close()
  }
}

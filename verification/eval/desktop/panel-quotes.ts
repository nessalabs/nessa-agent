import assert from "node:assert/strict"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { STEP_MS, isEnded, seedConversation } from "../turns/turns.ts"
import { giveMicrophone, openMicrophones, say, SPEAK } from "./pages/dictation.ts"
import { openPanel } from "./panel.ts"
import { selectWordsIn } from "./pages/transcript.ts"

const REPLY = "The cache lives in the gateway process memory and resets on restart."
const PASSAGE = "The cache lives in the gateway process memory"

export async function repliesToSelectedWords(
  { world, people, abort }: CheckContext,
  engine: "chromium" | "webkit",
) {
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
  const { panel, errors, composer, type } = await openPanel(
    hostWindow.page,
    world.gateway,
    title,
  )
  try {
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
    assert.equal(
      await pill.evaluate((drawn) => getComputedStyle(drawn).willChange),
      "transform",
      "the field has a layer of its own",
    )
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

    const size = { width: 420, height: 760 }
    const isBeside = async () => {
      const box = await pill.boundingBox()
      const words = await reply.boundingBox()
      if (!box || !words) return false
      const gap = words.y - box.y - box.height
      return gap >= 0 && gap <= 12
    }
    for (const height of [700, 560]) {
      await panel.setViewportSize({ ...size, height })
      await waitFor(
        isBeside,
        (beside) => beside,
        abort,
        "the reply to stay beside its words when the panel gets shorter",
      )
    }
    await panel.setViewportSize(size)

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
    await answers(
      Array.from({ length: 30 }, (_, index) => `Entry ${index} expires.`).join("\n\n"),
    )
    await selectWordsIn(reply, PASSAGE)
    await field.fill("List them")
    await field.press("Enter")
    await answered(written("List them"))
    const transcript = panel.locator("[data-slot=message-scroller-viewport]")
    const entry = panel.locator("p").filter({ hasText: "Entry 20 expires." })
    await entry.evaluate((element) => element.scrollIntoView({ block: "end" }))
    await selectWordsIn(entry, "Entry 20")
    await field.fill("Why so soon?")
    await panel.setViewportSize({ ...size, height: 560 })
    await waitFor(
      async () => {
        const box = await pill.boundingBox()
        const shown = await transcript.boundingBox()
        return !!box && !!shown && box.y + box.height <= shown.y + shown.height
      },
      (inSight) => inSight,
      abort,
      "the reply to stay in sight in a long chat when the panel gets shorter",
    )
    await panel.setViewportSize(size)
    assert.deepEqual(errors, [])
  } finally {
    await panel.close()
  }
}

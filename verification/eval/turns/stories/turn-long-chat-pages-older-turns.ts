import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, isEnded, replyText, sendFromDock, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const LONG_TURNS = 20
const LONG_CHUNKS = 40
const LONG_CHUNK_BYTES = 300
const OVERSIZED_CHUNKS = 240
const FILL = "x".repeat(LONG_CHUNK_BYTES)

function makeChunks(prefix: string, count: number): string[] {
  const chunks = [prefix]
  for (let index = 0; index < count; index += 1) {
    chunks.push(` ${index} ${FILL}`)
  }
  return chunks
}

export default story(
  {
    rule: "TURN-008",
    scenario: "long-chat-pages-older-turns",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    let client = await people.owner.app()
    const codex = world.agent("codex")

    const { sessionId: conversationId } = await newChat(client, { agent: "codex" })
    const phrase = "long-eval-turn"
    let lastPrompt = ""
    for (let turnIndex = 0; turnIndex < LONG_TURNS; turnIndex += 1) {
      lastPrompt = `${phrase} t${turnIndex}`
      await codex.queueTurn({
        steps: [
          { do: "text", chunks: makeChunks(`Long:${lastPrompt}`, LONG_CHUNKS) },
          { do: "end" },
        ],
      })
      const before = new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await sendText(client, conversationId, lastPrompt)
      const { turn } = await waitForTurn(
        client,
        conversationId,
        before,
        lastPrompt,
        abort,
        `long turn ${turnIndex} to complete`,
      )
      assert.equal(turn.status, "completed")
    }

    const view = await client.sessions.get({ sessionId: conversationId })
    const lastAnswer = view.messages.find((each) => each.userText === lastPrompt)
    assert.ok(lastAnswer)
    const said = replyText(lastAnswer)
    const chunkIndices = [
      ...said.matchAll(new RegExp(` (\\d+) x{${LONG_CHUNK_BYTES}}`, "g")),
    ].map((match) => Number(match[1]))
    assert.ok(said.startsWith(`Long:${lastPrompt}`))
    assert.equal(chunkIndices.length, LONG_CHUNKS)
    assert.equal(
      chunkIndices.some((index, at) => index !== at),
      false,
    )

    await world.server.restart()
    client = await people.owner.app()
    const reopened = await waitFor(
      async () => {
        const read = await client.sessions
          .get({ sessionId: conversationId })
          .catch(() => null)
        return read?.transcriptState === "complete" ? read : undefined
      },
      (read) => read !== undefined,
      abort,
      "reopened long conversation transcriptState to be complete",
    )
    assert.ok(reopened)
    const kept = reopened.messages.find((each) => each.userText === lastPrompt)
    assert.ok(kept)
    assert.equal(replyText(kept), said)

    const oversizedPrompt = "oversized-eval-answer"
    await codex.queueTurn({
      steps: [
        { do: "text", chunks: makeChunks("Oversized:", OVERSIZED_CHUNKS) },
        { do: "end" },
      ],
    })
    const { turnId: oversizedId } = await sendText(
      client,
      conversationId,
      oversizedPrompt,
    )
    const oversizedDone = await waitFor(
      async () => {
        const shown = await client.sessions.get({ sessionId: conversationId })
        const found = shown.messages.find((each) => each.turnId === oversizedId)
        return found !== undefined && isEnded(found.status) ? found : undefined
      },
      (found) => found !== undefined,
      abort,
      "oversized answer turn to complete",
    )
    assert.equal(oversizedDone?.status, "completed")

    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      const scroller = window.page
        .locator(`${chat.focusedPane} .workspace-transcript`)
        .first()
      await scroller.waitFor({ state: "visible", timeout: STEP_MS })

      const atFirstTurn = async () =>
        (await scroller.count()) > 0
          ? await scroller
              .evaluate(
                (element) => {
                  const title = element.querySelector(".workspace-heading h2")
                  return title !== null && title.getClientRects().length > 0
                },
                undefined,
                { timeout: 1_000 },
              )
              .catch(() => false)
          : false

      const olderUnread = async () =>
        (await scroller.count()) > 0
          ? await scroller
              .getAttribute("data-older-unread", { timeout: 1_000 })
              .catch(() => null)
          : null

      const scrollToTopAndAnchor = () =>
        scroller.evaluate(async (element) => {
          const frame = () =>
            new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
          element.scrollTop = 0
          await frame()
          await frame()
          for (const each of Array.from(element.querySelectorAll("[data-eval-anchor]"))) {
            each.removeAttribute("data-eval-anchor")
          }
          const box = element.getBoundingClientRect()
          const row = Array.from(element.querySelectorAll(".workspace-message")).find(
            (each) => each.getBoundingClientRect().top >= box.top,
          )
          row?.setAttribute("data-eval-anchor", "")
          return {
            anchor: row ? row.getBoundingClientRect().bottom : null,
          }
        })

      const anchoredBottom = () =>
        scroller.evaluate(
          (element) =>
            element.querySelector("[data-eval-anchor]")?.getBoundingClientRect().bottom ??
            null,
        )

      await waitFor(
        async () => !(await atFirstTurn()),
        (belowTop) => belowTop,
        abort,
        "long conversation to open below its first turn",
      )
      let pages = 0
      let top = false
      while (!top && !abort.aborted) {
        const beforeEdge = await olderUnread()
        const marked = await scrollToTopAndAnchor()
        await waitFor(
          async () => (await olderUnread()) !== beforeEdge || (await atFirstTurn()),
          (progressed) => progressed,
          abort,
          "older turns page to load above current scroll position",
        )
        pages += 1
        const afterAnchor = await anchoredBottom()
        if (marked.anchor !== null && afterAnchor !== null) {
          assert.ok(
            Math.abs(afterAnchor - marked.anchor) <= 4,
            `anchor jumped from ${marked.anchor} to ${afterAnchor}`,
          )
        }
        top = await atFirstTurn()
      }
      assert.equal(top, true, "scrollback must reach the first turn")
      assert.ok(pages > 0, "scrollback must load at least one older page")

      const collectedTurns = new Set<number>()
      let omitted = false
      let oversizedText = ""
      await scroller.evaluate(async (element) => {
        const frame = () =>
          new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
        element.scrollTop = 0
        await frame()
        await frame()
      })
      for (;;) {
        const snap = await scroller.evaluate(async (element, needle) => {
          const frame = () =>
            new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
          const saidNums = Array.from(
            element.querySelectorAll('.workspace-message[data-role="user"]'),
          )
            .map((node) => node.textContent ?? "")
            .filter((text) => text.includes(needle))
            .map((text) => Number(/ t(\d+) /.exec(`${text} `)?.[1] ?? -1))
            .filter((num) => num >= 0)
          const agentTexts = Array.from(
            element.querySelectorAll('.workspace-message[data-role="agent"]'),
          ).map((node) => node.textContent ?? "")
          const oversized = agentTexts.find((text) => text.includes("Oversized:")) ?? ""
          const hasOmitted = Boolean(
            element.querySelector('[data-history-extent="omitted"]'),
          )
          const atBottom =
            element.scrollTop + element.clientHeight >= element.scrollHeight - 2
          if (!atBottom) {
            element.scrollTop += Math.max(200, Math.floor(element.clientHeight * 0.7))
            await frame()
            await frame()
          }
          return { saidNums, oversized, hasOmitted, atBottom }
        }, phrase)
        for (const num of snap.saidNums) collectedTurns.add(num)
        if (snap.hasOmitted) omitted = true
        if (snap.oversized.length > oversizedText.length) oversizedText = snap.oversized
        if (snap.atBottom || abort.aborted) break
      }

      assert.equal(omitted, false, "no history extent may be marked omitted")
      assert.equal(collectedTurns.size, LONG_TURNS)
      const drawnPieces = [
        ...oversizedText.matchAll(new RegExp(`(\\d+) x{${LONG_CHUNK_BYTES}}`, "g")),
      ].map((match) => Number(match[1]))
      assert.equal(drawnPieces.length, OVERSIZED_CHUNKS)
      assert.equal(
        drawnPieces.some((index, at) => index !== at),
        false,
      )

      const afterPrompt = "message after long chat scrollback"
      const afterReply = "Answered after long chat."
      await codex.queueTurn({
        steps: [{ do: "text", chunks: [afterReply] }, { do: "end" }],
      })
      const seenAfter = await sendFromDock(client, conversationId, dock, afterPrompt)
      const { turn: afterTurn } = await waitForTurn(
        client,
        conversationId,
        seenAfter,
        afterPrompt,
        abort,
        "follow-up message after long chat to complete",
      )
      assert.equal(afterTurn.status, "completed")
      await window.page.getByText(afterReply).first().waitFor({ timeout: STEP_MS })
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)

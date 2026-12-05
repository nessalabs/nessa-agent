import { css } from "../lib/selectors.mjs"
import { demoPlan, demoSpec } from "../lib/demo-plan.mjs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { seedChat } from "../lib/demo-seed.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { backToMain } from "../lib/stress-shared.mjs"

export const LONG_CHAT_TURNS = 40
/** Most messages the page may hold at once: a few screens of them, never the whole chat of twice as many. */
export const DRAWN_MESSAGES = LONG_CHAT_TURNS

export const plan = {
  knob: "longChats",
  default: 1,
  what: `chats of ${LONG_CHAT_TURNS} demo turns (code, tool runs, diffs, plans, a table) scrolled back to their first turn and down again in the window: the page draws only the turns near the screen, every turn shows once and in order on the way down, the reader's place holds as earlier turns load above it, a diff opens to its changes and takes its colours and is still open after scrolling away and back, and Jump to Latest lands on the newest turn`,
  after: 320,
}

const FIRST_LINE = (text) => text.split("\n")[0]

/**
 * Samples what each frame paints: after layout and the page's own resize
 * observers (the transcript holds the reader's place in one), not at the
 * frame's start, where a row that changed size since the last frame has not
 * been answered yet. A 1px box resized every frame wakes an observer made
 * after the transcript's, so it runs after them.
 */
function watchPlace({ transcript, message }) {
  const watched = { moves: [], last: null, on: true }
  window.__longChatPlace = watched
  const beat = document.createElement("div")
  beat.style.cssText =
    "position:fixed;left:0;top:0;height:1px;width:1px;pointer-events:none;visibility:hidden"
  document.body.append(beat)
  const sample = () => {
    const scroller = document.querySelector(transcript)
    if (!scroller) return
    const held = watched.last
    if (
      held &&
      held.element.isConnected &&
      Math.abs(scroller.scrollTop - held.scroll) < 1
    ) {
      const top = held.element.getBoundingClientRect().top
      if (Math.abs(top - held.top) > 2) watched.moves.push(Math.round(top - held.top))
    }
    const box = scroller.getBoundingClientRect()
    const under = document
      .elementFromPoint(box.left + box.width / 2, box.top + 8)
      ?.closest(message)
    watched.last = under
      ? {
          element: under,
          top: under.getBoundingClientRect().top,
          scroll: scroller.scrollTop,
        }
      : null
  }
  const observer = new ResizeObserver(() => {
    if (watched.on) sample()
  })
  observer.observe(beat)
  watched.stop = () => {
    observer.disconnect()
    beat.remove()
  }
  let wide = false
  const tick = () => {
    if (!watched.on) return
    wide = !wide
    beat.style.width = wide ? "2px" : "1px"
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
}

function stopWatching() {
  const watched = window.__longChatPlace
  delete window.__longChatPlace
  if (!watched) return []
  watched.on = false
  watched.stop?.()
  return watched.moves
}

/** Wheels the transcript a step at a time until `done` holds or a minute passes. */
async function wheelUntil(page, transcript, delta, done) {
  const box = await transcript.boundingBox()
  if (!box) return false
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  return waitFor(async () => {
    if (await done()) return true
    await page.mouse.wheel(0, delta)
    return false
  }, 60_000)
}

/**
 * From the first turn down to the end a screen at a time, the user lines in
 * the order they come into the page, and the most messages the page held at once.
 * Only the turns near the screen are drawn, so the chat is read on the way.
 */
async function sweepDown(page, transcript) {
  const shown = []
  let most = 0
  const read = async () => {
    const lines = await userLines(transcript)
    most = Math.max(most, await transcript.locator(css.message).count())
    const from = lines.findIndex((line) => !shown.includes(line))
    if (from >= 0)
      for (const line of lines.slice(from)) if (!shown.includes(line)) shown.push(line)
    return transcript.evaluate(
      (element) => element.scrollHeight - element.scrollTop - element.clientHeight < 2,
    )
  }
  await wheelUntil(page, transcript, 400, read)
  await read()
  return { shown, most }
}

const userLines = (transcript) =>
  transcript
    .locator(`${css.message}[data-role="user"]`)
    .evaluateAll((nodes) => nodes.map((node) => node.innerText.trim().split("\n")[0]))

export default async function longChatStep(run, step, failures) {
  const spec = demoSpec({
    size: "small",
    seed: (run.knobs.seed + step.index) >>> 0,
    projects: 0,
    loose: 0,
    longTurns: LONG_CHAT_TURNS,
  })
  const chat = {
    ...demoPlan(spec).long,
    title: `Long chat r${step.index} s${run.knobs.seed}`,
    agent: run.stack.agent,
  }
  const seeded = await seedChat(run.client, chat)
  run.checked.push(seeded.conversationId)
  const page = run.page
  await openStressConversation(page, seeded.conversationId, chat.title)
  const transcript = page.locator(css.transcript).first()
  const newest = FIRST_LINE(chat.prompts.at(-1).text)
  // Only the rows near the screen are drawn, so a newest reply taller than a
  // few screens leaves its prompt undrawn: the chat opened on its newest turn
  // when it sits at its end, that turn's reply is the last message, and any
  // prompt drawn last is the newest one.
  const opened = await waitFor(async () => {
    const lines = await userLines(transcript)
    const end = await transcript.evaluate((element, message) => {
      const messages = element.querySelectorAll(message)
      return {
        atEnd: element.scrollHeight - element.scrollTop - element.clientHeight < 2,
        last: messages[messages.length - 1]?.getAttribute("data-role") ?? null,
      }
    }, css.message)
    return (
      end.atEnd && end.last === "agent" && (lines.length === 0 || lines.at(-1) === newest)
    )
  }, 20_000)
  if (!opened) {
    failures.push("the long chat did not open on its newest turn")
    return
  }
  if (!(await transcript.locator(css.historyEarlier).count()))
    failures.push(
      `the long chat of ${LONG_CHAT_TURNS} turns showed no earlier turns to load`,
    )
  await page.evaluate(watchPlace, { transcript: css.transcript, message: css.message })
  let atTop = false
  let moves
  try {
    const box = await transcript.boundingBox()
    if (box) {
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
      atTop = await waitFor(async () => {
        await page.mouse.wheel(0, -20_000)
        return transcript.evaluate(
          (element, earlier) => !element.querySelector(earlier) && element.scrollTop < 1,
          css.historyEarlier,
        )
      }, 60_000)
    }
  } finally {
    moves = await page.evaluate(stopWatching)
  }
  if (!atTop) failures.push("wheeling up never reached the long chat's first turn")
  if (moves.length)
    failures.push(
      `the message under the top edge moved ${JSON.stringify(moves.slice(0, 5))} px while the scroll stood still`,
    )
  const sent = chat.prompts.map((each) => FIRST_LINE(each.text))
  const { shown, most } = await sweepDown(page, transcript)
  if (most > DRAWN_MESSAGES)
    failures.push(
      `the long chat held ${most} messages in the page at once, more than ${DRAWN_MESSAGES}`,
    )
  const missing = sent.filter((text) => !shown.includes(text))
  const order = shown.filter((line) => sent.includes(line))
  if (missing.length)
    failures.push(
      `${missing.length} sent turns never showed, first ${JSON.stringify(missing[0])}`,
    )
  if (order.length !== sent.length || order.some((line, at) => line !== sent[at]))
    failures.push(
      `the long chat shows ${order.length} turns, not the ${sent.length} sent once each in order`,
    )
  const diffTurn = chat.prompts.find((each) => each.kind === "diff")
  let reply
  if (diffTurn) {
    reply = transcript
      .locator(`${css.message}[data-role="agent"]`)
      // "turn 3" must not also match "turn 38", another diff turn near the end.
      .filter({
        hasText: new RegExp(
          `${FIRST_LINE(diffTurn.text).replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?!\\d)`,
        ),
      })
      .first()
    await wheelUntil(page, transcript, -600, async () => (await reply.count()) > 0)
    await reply.scrollIntoViewIfNeeded()
    const trace = reply.locator('[data-slot="tool-trace"]')
    await trace.locator('[data-slot="tool-trace-line"]').first().click()
    await trace.getByText("Edit src/compute.ts").first().click()
    const changed = await waitFor(
      async () => /\+16\s*-16/.test(await reply.innerText()),
      10_000,
    )
    if (!changed) failures.push("the diff turn's edit did not open to its changed lines")
    // Highlighting runs in workers: the diff draws as plain text first and
    // must still take its colours.
    const coloured = await waitFor(
      () =>
        reply.evaluate((element) =>
          [...element.querySelectorAll('[data-slot="tool-call-diff"] *')].some(
            (node) => (node.shadowRoot?.querySelectorAll("span[style]").length ?? 0) > 0,
          ),
        ),
      10_000,
    )
    if (!coloured) failures.push("the diff turn's edit never took its colours")
    if (run.evidence)
      await reply.screenshot({
        path: join(run.evidence, `long-chat-diff-r${step.index}.png`),
      })
  }
  await page.getByRole("button", { name: "Jump to Latest" }).first().click()
  const latest = await waitFor(
    () =>
      transcript.evaluate(
        (element) => element.scrollHeight - element.scrollTop - element.clientHeight < 2,
      ),
    15_000,
  )
  if (!latest) failures.push("Jump to Latest did not land at the long chat's end")
  if (reply && latest) {
    // The diff turn left the page on the way to the end: what the reader
    // opened in it is kept with its row, so it comes back open.
    if (await reply.count())
      failures.push("the diff turn was still in the page at the long chat's end")
    else {
      await wheelUntil(page, transcript, -600, async () => (await reply.count()) > 0)
      await reply.scrollIntoViewIfNeeded()
      const kept = await waitFor(
        async () =>
          (await reply
            .locator('[data-slot="tool-trace-line"]')
            .first()
            .getAttribute("aria-expanded")) === "true" &&
          (await reply
            .locator('[data-slot="tool-call-diff"], [data-slot="tool-call-diff-pending"]')
            .count()) > 0,
        5_000,
      )
      if (!kept)
        failures.push(
          "the diff turn's tool run and edit, opened by the reader, came back closed after scrolling away",
        )
    }
  }
  await backToMain(run)
  log(
    `long chat: ${seeded.turns} turns, ${shown.length} read on the way down, at most ${most} messages in the page, ${moves.length} place moves`,
  )
}

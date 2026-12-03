import { css } from "../lib/selectors.mjs"
import { demoPlan, demoSpec } from "../lib/demo-plan.mjs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { seedChat } from "../lib/demo-seed.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { backToMain } from "../lib/stress-shared.mjs"

export const LONG_CHAT_TURNS = 40

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "longChats",
  default: 1,
  what: `chats of ${LONG_CHAT_TURNS} demo turns (code, tool runs, diffs, plans, a table) scrolled back to their first turn and returned to the latest in the window: every turn shows once and in order, the reader's place holds as earlier turns load above it, a diff opens to its changes, and Jump to Latest lands on the newest turn`,
  after: 320,
}

const FIRST_LINE = (text) => text.split("\n")[0]

function watchPlace() {
  const watched = { moves: [], last: null, on: true }
  window.__longChatPlace = watched
  const tick = () => {
    if (!watched.on) return
    const scroller = document.querySelector(".workspace-transcript")
    if (scroller) {
      const box = scroller.getBoundingClientRect()
      const under = document
        .elementFromPoint(box.left + box.width / 2, box.top + 8)
        ?.closest(".workspace-message")
      if (under) {
        const top = under.getBoundingClientRect().top
        const held = watched.last
        if (
          held &&
          held.element === under &&
          Math.abs(scroller.scrollTop - held.scroll) < 1 &&
          Math.abs(top - held.top) > 2
        )
          watched.moves.push(Math.round(top - held.top))
        watched.last = { element: under, top, scroll: scroller.scrollTop }
      }
    }
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
}

/**
 * longChat: another conversation takes `LONG_CHAT_TURNS` demo turns through
 * the gateway (`lib/demo-plan.mjs`, `lib/demo-seed.mjs`). Opened in the
 * window it shows the latest turns first; wheeled back to the top, earlier
 * pages load above the reader until the first turn shows, and the message
 * under the top edge never moves while the scroll stands still. Every
 * prompt then shows once, in the order sent. A diff turn's run opens to its
 * edit and the edit to its changed lines. Jump to Latest returns to the
 * newest turn.
 */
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
  const opened = await waitFor(
    async () =>
      (await transcript.locator(`${css.message}[data-role="user"]`).last().innerText())
        .trim()
        .startsWith(FIRST_LINE(chat.prompts.at(-1).text)),
    20_000,
  )
  if (!opened) {
    failures.push("the long chat did not open on its newest turn")
    return
  }
  if (!(await transcript.locator("[data-history-earlier]").count()))
    failures.push(
      `the long chat of ${LONG_CHAT_TURNS} turns showed no earlier turns to load`,
    )
  await page.evaluate(watchPlace)
  const box = await transcript.boundingBox()
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  const atTop = await waitFor(async () => {
    await page.mouse.wheel(0, -20_000)
    return transcript.evaluate(
      (element) =>
        !element.querySelector("[data-history-earlier]") && element.scrollTop < 1,
    )
  }, 60_000)
  const moves = await page.evaluate(() => {
    window.__longChatPlace.on = false
    return window.__longChatPlace.moves
  })
  if (!atTop) failures.push("wheeling up never reached the long chat's first turn")
  if (moves.length)
    failures.push(
      `the message under the top edge moved ${JSON.stringify(moves.slice(0, 5))} px while the scroll stood still`,
    )
  const shown = (
    await transcript
      .locator(`${css.message}[data-role="user"]`)
      .evaluateAll((nodes) => nodes.map((node) => node.innerText.trim()))
  ).map(FIRST_LINE)
  const sent = chat.prompts.map((each) => FIRST_LINE(each.text))
  const missing = sent.filter((text) => !shown.some((line) => line.startsWith(text)))
  const order = shown.filter((line) => sent.some((text) => line.startsWith(text)))
  if (missing.length)
    failures.push(
      `${missing.length} sent turns never showed, first ${JSON.stringify(missing[0])}`,
    )
  if (
    order.length !== sent.length ||
    order.some((line, at) => !line.startsWith(sent[at]))
  )
    failures.push(
      `the long chat shows ${order.length} turns, not the ${sent.length} sent once each in order`,
    )
  const diffTurn = chat.prompts.find((each) => each.kind === "diff")
  if (diffTurn) {
    const reply = transcript
      .locator(`${css.message}[data-role="agent"]`)
      .filter({ hasText: FIRST_LINE(diffTurn.text) })
      .first()
    await reply.scrollIntoViewIfNeeded()
    const trace = reply.locator('[data-slot="tool-trace"]')
    await trace.locator('[data-slot="tool-trace-line"]').first().click()
    await trace.getByText("Edit src/compute.ts").first().click()
    const changed = await waitFor(
      async () => /\+16\s*-16/.test(await reply.innerText()),
      10_000,
    )
    if (!changed) failures.push("the diff turn's edit did not open to its changed lines")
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
  await backToMain(run)
  log(
    `long chat: ${seeded.turns} turns, ${shown.length} shown after wheeling to the top, ${moves.length} place moves`,
  )
}

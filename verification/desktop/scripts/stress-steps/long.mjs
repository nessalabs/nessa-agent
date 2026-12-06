import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css } from "../lib/selectors.mjs"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  LONG_CHUNKS,
  LONG_CHUNK_BYTES,
  OVERSIZED_CHUNKS,
  ended,
  expectShown,
  prompt,
  send,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "long",
  default: 30,
  what: "turns of long streamed answers one conversation takes before it is talked to in the window",
  shuffled: 670,
  make: (knobs) => (knobs.long > 0 ? [{ kind: "long", turns: knobs.long }] : []),
}

/**
 * long: another conversation takes `--long` turns of long streamed
 * answers through the gateway; the last answer is whole, and
 * still whole after its agent is closed and its history opened
 * again, no slower for its length than `reopenGrowthMs`
 * allows; the message sent in the window after them is answered
 */
export default async function longStep(run, step, failures) {
  const conversationId = randomUUID()
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  run.checked.push(conversationId)
  // Each answer streams LONG_CHUNKS chunks, so the history grows by about
  // 12 KB a turn and every save comes after a long one.
  const took = []
  let text
  for (let turn = 0; turn < step.turns; turn += 1) {
    text = prompt(run, STRESS.long, step, ` t${turn}`)
    const started = Date.now()
    await run.client.conversation.submit(
      run.client.conversation.prepare(conversationId, text),
    )
    const before = failures.length
    const { turn: done } = await settled(
      run,
      conversationId,
      new Set(),
      text,
      "completed",
      failures,
    )
    took.push(Date.now() - started)
    if (!done || failures.length > before) return
  }
  log(
    `long conversation: ${step.turns} turns, first ${took[0]} ms, last ${took.at(-1)} ms`,
  )
  // The newest answer is whole: every chunk, in order, once.
  const view = await run.client.conversation.read(conversationId)
  const answer = view.messages.find((each) => each.userText === text)
  const said = (answer?.parts ?? []).map((part) => part.text ?? "").join("")
  const chunks = [
    ...said.matchAll(new RegExp(` (\\d+) x{${LONG_CHUNK_BYTES}}`, "g")),
  ].map((match) => Number(match[1]))
  if (
    !said.startsWith(`${SAYS.long}${text}`) ||
    chunks.length !== LONG_CHUNKS ||
    chunks.some((index, at) => index !== at)
  )
    failures.push(
      `the last long answer came back with ${chunks.length} of ${LONG_CHUNKS} chunks: ${JSON.stringify(said.slice(0, 80))}`,
    )
  // Its agent is closed, so the next opening replays the whole saved
  // history: that takes no longer for its length than the budget allows,
  // and the answer read back after it is still whole.
  const short = randomUUID()
  await run.client.conversation.create({
    conversationId: short,
    agent: run.stack.agent,
  })
  run.checked.push(short)
  const one = prompt(run, STRESS.long, step, " alone")
  await run.client.conversation.submit(run.client.conversation.prepare(short, one))
  await settled(run, short, new Set(), one, "completed", failures)
  const alone = await reopened(run, short)
  const again = await reopened(run, conversationId)
  log(`long conversation reopened in ${again.ms} ms; one turn in ${alone.ms} ms`)
  const growth = reopenGrowthMs(step.turns)
  if (again.ms - alone.ms > growth)
    failures.push(
      `reopening ${step.turns} turns took ${again.ms} ms, one turn ${alone.ms} ms: over ${growth} ms more`,
    )
  if (again.view.transcriptState !== "complete")
    failures.push(
      `the reopened long conversation was read ${again.reads} times and is still ${again.view.transcriptState}`,
    )
  else {
    const kept = again.view.messages.find((each) => each.userText === text)
    if ((kept?.parts ?? []).map((part) => part.text ?? "").join("") !== said)
      failures.push("the last long answer changed when the conversation was opened again")
  }
  // Last, an answer longer than one view's frame: the view starts partway
  // through it, and its start is read back as earlier too.
  // Its view no longer lists the person's message, so the turn is followed
  // by its id.
  const oversized = prompt(run, STRESS.oversized, step)
  const { executionId } = await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, oversized),
  )
  const answered = await waitFor(async () => {
    const shown = await run.client.conversation.read(conversationId)
    const turn = shown.messages.find((each) => each.executionId === executionId)
    return turn && ended(turn) ? turn : undefined
  }, 60_000)
  if (answered?.status !== "completed")
    failures.push(`the oversized answer ended ${answered?.status ?? "never"}`)
  // A person opens the long conversation and writes in it.
  await openStressConversation(
    run.page,
    conversationId,
    await titleOf(run, conversationId),
  )
  // Its view lists only the newest answers. Scrolled back, the window reads
  // the rest a page at a time until the first turn shows.
  const drawn = await readBackToStart(run, STRESS.long, step, failures, conversationId)
  // The oversized answer, joined from its pieces, is drawn whole.
  const pieces = [
    ...(drawn ?? "").matchAll(new RegExp(`(\\d+) x{${LONG_CHUNK_BYTES}}`, "g")),
  ].map((match) => Number(match[1]))
  if (pieces.length !== OVERSIZED_CHUNKS || pieces.some((index, at) => index !== at))
    failures.push(
      `the oversized answer is drawn with ${pieces.length} of ${OVERSIZED_CHUNKS} chunks in order`,
    )
  const last = prompt(run, STRESS.reply, step, " after the long answers")
  const seen = await send(run, conversationId, last, failures)
  await settled(run, conversationId, seen, last, "completed", failures)
  await expectShown(run.page, `${SAYS.echo}${last}`, failures)
  await openStressConversation(run.page, run.main.id, run.main.title)
}

/**
 * How much longer opening the `long` conversation again may take than
 * opening one of a single long turn, both closed first so their whole saved
 * history is replayed: half a second of noise, and a little for each turn.
 * Measured against the short one in the same run, so a loaded machine slows
 * both. On a 4-core machine, replayed in pages each turn adds about 15 ms;
 * replayed fact by fact (#1006) each added about 60 ms, past this.
 */
const reopenGrowthMs = (turns) => 500 + 20 * turns

/**
 * Scrolls the open conversation back to its top until its first turn shows:
 * the window reads the turns before those its view lists a page at a time as
 * the reader nears the top. Every turn of `step` (`phrase` … ` t<n>`) is then
 * drawn once, in order. A page that arrives keeps the reader on what they
 * were reading, and nothing says content was left out. The window draws only
 * the turns near the screen, so the turns are read on a pass from the top
 * down; that pass also returns the oversized answer's text as drawn.
 */
async function readBackToStart(run, phrase, step, failures, conversationId) {
  // The pane showing this conversation: an earlier step can leave other
  // panes open, a hidden one among them.
  // Named once: the window draws only the turns near the screen, so the
  // phrase is not always in the page to find the pane by.
  await run.page
    .locator("[data-stress-long]")
    .evaluateAll((elements) =>
      elements.forEach((element) => element.removeAttribute("data-stress-long")),
    )
  await run.page
    .locator(`${css.transcript}:visible`)
    .filter({ hasText: phrase })
    .first()
    .evaluate((element) => element.setAttribute("data-stress-long", ""))
  const scroller = run.page.locator("[data-stress-long]")
  const turns = () =>
    scroller.evaluate(
      (element, { phrase, unread }) => {
        const said = [...element.querySelectorAll('.workspace-message[data-role="user"]')]
          .map((message) => message.textContent ?? "")
          .filter((text) => text.includes(phrase))
          .map((text) => Number(/ t(\d+) /.exec(`${text} `)?.[1] ?? -1))
        return {
          said,
          loading: Boolean(element.querySelector(unread)),
          omitted: Boolean(element.querySelector('[data-history-extent="omitted"]')),
        }
      },
      { phrase, unread: css.unreadTurn },
    )
  const findStandIn = () =>
    scroller.evaluate(async (element, unread) => {
      const frame = () => new Promise((resolve) => requestAnimationFrame(resolve))
      const onScreen = () => {
        const box = element.getBoundingClientRect()
        const row = [...element.querySelectorAll(unread)].find((each) => {
          const at = each.getBoundingClientRect()
          return at.bottom > box.top && at.top < box.bottom
        })
        if (!row) return null
        const key = row.closest("[data-virtual-row]")?.getAttribute("data-key") ?? ""
        const below = [...element.querySelectorAll(".workspace-message")].find((each) => {
          const at = each.getBoundingClientRect()
          return at.top >= row.getBoundingClientRect().bottom && at.top < box.bottom
        })
        below?.setAttribute("data-stress-anchor", "")
        return { key, anchor: below ? below.getBoundingClientRect().top : null }
      }
      let drawn = null
      const drawing = new MutationObserver(() => {
        drawn ??= onScreen()
      })
      drawing.observe(element, { childList: true, subtree: true })
      try {
        for (let top = 0; ; top += element.clientHeight / 2) {
          element.scrollTop = top
          drawn ??= onScreen()
          for (let waited = 0; waited < 2 && !drawn; waited += 1) {
            await frame()
            drawn ??= onScreen()
          }
          if (drawn) return drawn
          if (element.scrollTop + element.clientHeight >= element.scrollHeight - 1)
            return null
        }
      } finally {
        drawing.disconnect()
      }
    }, css.unreadTurn)
  const anchored = () =>
    scroller.evaluate(
      (element) =>
        element.querySelector("[data-stress-anchor]")?.getBoundingClientRect().top ??
        null,
    )
  const gone = (key) =>
    scroller.evaluate(
      (element, key) =>
        ![...element.querySelectorAll("[data-virtual-row]")].some(
          (row) => row.getAttribute("data-key") === key,
        ),
      key,
    )
  let found = await waitFor(findStandIn, 30_000)
  if (!found) {
    failures.push(
      `the long conversation never showed a turn not read yet; ${await describeScroller(run, scroller, phrase, conversationId)}`,
    )
    return ""
  }
  const end = Date.now() + 60_000
  let pages = 0
  while (found && Date.now() < end) {
    const { key, anchor } = found
    if (!(await waitFor(() => gone(key), 15_000))) {
      failures.push(`a turn not read yet was never read after ${pages} pages`)
      return ""
    }
    pages += 1
    const after = await anchored()
    if (anchor !== null && after !== null && Math.abs(after - anchor) > 2)
      failures.push(
        `a page of earlier turns moved what was being read by ${Math.round(after - anchor)}px`,
      )
    await scroller.evaluate((element) =>
      element
        .querySelector("[data-stress-anchor]")
        ?.removeAttribute("data-stress-anchor"),
    )
    found = await findStandIn()
  }
  const shown = { loading: found !== null, omitted: (await turns()).omitted }
  const { said, oversized } = await readDown(run, scroller, phrase)
  const expected = Array.from({ length: step.turns }, (_, turn) => turn)
  if (shown.loading || JSON.stringify(said) !== JSON.stringify(expected))
    failures.push(
      `read back over ${pages} pages, the window shows turns ${JSON.stringify(said)}${shown.loading ? ", still loading" : ""}; ${await describeScroller(run, scroller, phrase, conversationId)}`,
    )
  if (shown.omitted) failures.push("the long conversation says some content is not shown")
  log(`long conversation read back to its first turn in ${pages} pages`)
  // Away from the end, the way back floats over words: solid at rest and
  // under the pointer, so nothing shows through it.
  await scroller.evaluate((element) => {
    element.scrollTop = 0
  })
  const jump = scroller
    .locator("xpath=..")
    .getByRole("button", { name: "Jump to Latest" })
  const faces = []
  faces.push(await jump.evaluate((button) => getComputedStyle(button).backgroundColor))
  await jump.hover()
  // Its colour eases in, so wait for the hovered face rather than read mid-way.
  await waitFor(
    async () =>
      (await jump.evaluate((button) => getComputedStyle(button).backgroundColor)) !==
      faces[0],
    2_000,
  )
  faces.push(await jump.evaluate((button) => getComputedStyle(button).backgroundColor))
  await run.page.mouse.move(0, 0)
  for (const [state, face] of [
    ["at rest", faces[0]],
    ["hovered", faces[1]],
  ])
    if (!opaque(face))
      failures.push(`Jump to Latest shows the words through it ${state} (${face})`)
  // Back at the end, where the person writes next.
  await scroller.evaluate((element) => {
    element.scrollTop = element.scrollHeight
    element.removeAttribute("data-stress-long")
  })
  return oversized
}

/**
 * From the top of the conversation down to its end most of a screen at a
 * time: the turns of `phrase` in the order they come into the page, and the
 * oversized answer's text once it is drawn.
 */
async function describeScroller(run, scroller, phrase, conversationId) {
  const matching = await run.page
    .locator(`${css.transcript}:visible`)
    .filter({ hasText: phrase })
    .count()
  const seen = await scroller.evaluate(async (element) => {
    element.scrollTop = 0
    const frame = () => new Promise((resolve) => requestAnimationFrame(resolve))
    await frame()
    await frame()
    await frame()
    const messages = [...element.querySelectorAll(".workspace-message")]
    const roles = {}
    for (const message of messages) {
      const role = message.getAttribute("data-role") ?? "none"
      roles[role] = (roles[role] ?? 0) + 1
    }
    const user = messages.find((message) => message.getAttribute("data-role") === "user")
    return {
      roles,
      rows: element.querySelectorAll("[data-virtual-row]").length,
      keys: [...element.querySelectorAll("[data-virtual-row]")]
        .slice(0, 8)
        .map((row) => row.getAttribute("data-key")),
      user: (user?.textContent ?? "").slice(0, 80),
      height: [element.scrollHeight, element.clientHeight],
      pane: element.closest("[class*=pane]")?.className ?? "",
    }
  })
  const view = await run.client.conversation.read(conversationId).catch(() => null)
  const listed = view && {
    earlier: view.earlier,
    truncated: view.truncated,
    state: view.transcriptState,
    messages: view.messages.map((message) => ({
      turn: message.turn,
      startsAt: message.startsAt,
      user: (message.userText ?? "").slice(0, 24),
      parts: message.parts?.length,
      status: message.status,
    })),
  }
  const notes = await scroller.evaluate((element) => ({
    spaces: element.querySelectorAll("[data-virtual-space]").length,
    history: [...element.querySelectorAll("[data-history-extent]")].map((note) =>
      note.getAttribute("data-history-extent"),
    ),
  }))
  return `${matching} visible transcripts hold the phrase; at the top ${JSON.stringify(seen)}; ${JSON.stringify(notes)}; gateway ${JSON.stringify(listed)}`
}

async function readDown(run, scroller, phrase) {
  const said = []
  let oversized = ""
  await scroller.evaluate((element) => {
    element.scrollTop = 0
  })
  await run.page.waitForTimeout(100)
  for (let step = 0; step < 2_000; step += 1) {
    const seen = await scroller.evaluate(
      (element, { phrase, marker }) => {
        const messages = [...element.querySelectorAll(".workspace-message")]
        const turns = messages
          .filter((message) => message.getAttribute("data-role") === "user")
          .map((message) => message.textContent ?? "")
          .filter((text) => text.includes(phrase))
          .map((text) => Number(/ t(\d+) /.exec(`${text} `)?.[1] ?? -1))
        const big = messages.find((message) => message.textContent?.includes(marker))
        const atEnd = element.scrollHeight - element.scrollTop - element.clientHeight < 2
        if (!atEnd) element.scrollTop += Math.max(1, element.clientHeight * 0.8)
        return { turns, big: big?.textContent ?? "", atEnd }
      },
      { phrase, marker: SAYS.oversized },
    )
    for (const turn of seen.turns) if (!said.includes(turn)) said.push(turn)
    if (seen.big.length > oversized.length) oversized = seen.big
    if (seen.atEnd) break
    await run.page.waitForTimeout(30)
  }
  return { said, oversized }
}

/**
 * Whether a computed colour has no transparency: `rgba(…, a)` or a modern
 * `fn(… / a)` below 1, or `transparent`, lets what is behind show through.
 */
function opaque(color) {
  if (color === "transparent") return false
  const alpha =
    /\/\s*([\d.]+%?)\s*\)$/.exec(color)?.[1] ??
    /^rgba\([^)]*,\s*([\d.]+)\s*\)$/.exec(color)?.[1]
  if (alpha === undefined) return true
  return alpha.endsWith("%") ? Number.parseFloat(alpha) >= 100 : Number(alpha) >= 1
}

/**
 * Close `conversationId`'s agent, then open it again with a read, timed;
 * the view is read on to the head, as one read takes a bounded number of
 * records.
 */
async function reopened(run, conversationId) {
  await run.client.conversation.close(conversationId)
  const started = Date.now()
  let view = await run.client.conversation.read(conversationId)
  const ms = Date.now() - started
  let reads = 1
  for (; view.transcriptState !== "complete" && reads < 20; reads += 1) {
    await sleep(100)
    view = await run.client.conversation.read(conversationId)
  }
  return { ms, view, reads }
}

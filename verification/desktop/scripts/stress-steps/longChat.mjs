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
  what: `chats of ${LONG_CHAT_TURNS} demo turns (code, tool runs, diffs, plans, a table) scrolled back to their first turn and down again in the window: the whole chat is laid out from the start with a stand-in for each turn not read yet, wheeling up ends on the first turn with the heading shown once, the page draws only the turns near the screen, every turn shows once and in order on the way down, the reader's place holds as turns are read around it, a diff opens to its changes and takes its colours and is still open after scrolling away and back, Jump to Top lands on the first turn, Jump to Latest lands on the newest turn and holds there against a trackpad's momentum still running when it was pressed, a fresh wheel moves away after either jump from idle, a turn that is shorter for a moment at the end leaves the reader following it, and so does the screen getting taller, for a moment or for good, as a turn grows, and so does what sits before the turns getting taller or shorter`,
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
function watchPlace({ transcript, message, heading }) {
  const watched = { moves: [], last: null, on: true, headings: 0, headingShown: null }
  window.__longChatPlace = watched
  const beat = document.createElement("div")
  beat.style.cssText =
    "position:fixed;left:0;top:0;height:1px;width:1px;pointer-events:none;visibility:hidden"
  document.body.append(beat)
  const sample = () => {
    const scroller = document.querySelector(transcript)
    if (!scroller) return
    const title = scroller.querySelector(heading)
    const view = scroller.getBoundingClientRect()
    const titleBox = title?.getBoundingClientRect()
    const headingShown = Boolean(
      titleBox && titleBox.bottom > view.top && titleBox.top < view.bottom,
    )
    if (headingShown && watched.headingShown === false) watched.headings += 1
    watched.headingShown = headingShown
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
  if (!watched) return { moves: [], headings: 0 }
  watched.on = false
  watched.stop?.()
  return { moves: watched.moves, headings: watched.headings }
}

async function wheelStream(page, transcript, { from, frames, decay }) {
  const box = await transcript.boundingBox()
  if (!box) return
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  let delta = from
  for (let frame = 0; frame < frames && Math.abs(delta) >= 1; frame += 1) {
    await page.mouse.wheel(0, delta)
    await page.waitForTimeout(16)
    delta *= decay
  }
}

async function trackpadMomentum(page, transcript, engine, { from, frames, decay }) {
  if (engine !== "chromium") return wheelStream(page, transcript, { from, frames, decay })
  const box = await transcript.boundingBox()
  if (!box) return
  const x = box.x + box.width / 2
  const y = box.y + box.height / 2
  await page.mouse.move(x, y)
  const input = await page.context().newCDPSession(page)
  const startedAt = Date.now() / 1000
  let delta = from
  try {
    for (let frame = 0; frame < frames && Math.abs(delta) >= 1; frame += 1) {
      await input.send("Input.dispatchMouseEvent", {
        type: "mouseWheel",
        x,
        y,
        deltaX: 0,
        deltaY: delta,
        timestamp: startedAt + frame * 0.016,
      })
      await page.waitForTimeout(16)
      delta *= decay
    }
  } finally {
    await input.detach()
  }
}

const atEnd = (transcript) =>
  transcript.evaluate(
    (element) => element.scrollHeight - element.scrollTop - element.clientHeight < 2,
  )

const firstUserLine = (transcript) =>
  transcript.evaluate((element, message) => {
    const first = element.querySelector(`${message}[data-role="user"]`)
    return first ? first.innerText.trim().split("\n")[0] : null
  }, css.message)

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
    let overlap = Math.min(lines.length, shown.length)
    while (
      overlap > 0 &&
      lines
        .slice(0, overlap)
        .some((line, at) => line !== shown[shown.length - overlap + at])
    )
      overlap -= 1
    shown.push(...lines.slice(overlap))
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
  const sent = chat.prompts.map((each) => FIRST_LINE(each.text))
  const toLatest = async (when) => {
    await page.getByRole("button", { name: "Jump to Latest" }).first().click()
    const landed = await waitFor(() => atEnd(transcript), 15_000)
    await page.waitForTimeout(300)
    if (!landed || !(await atEnd(transcript)))
      failures.push(`Jump to Latest did not land and stay at the long chat's end ${when}`)
  }
  const wheelAfterJump = async (button, edge, delta) => {
    await page.waitForTimeout(300)
    await transcript.evaluate((element) =>
      element.style.setProperty("--desktop-slow", "0ms"),
    )
    try {
      await button.evaluate((element) => element.click())
      const distance = () =>
        transcript.evaluate(
          (element, target) =>
            target === "top"
              ? element.scrollTop
              : element.scrollHeight - element.clientHeight - element.scrollTop,
          edge,
        )
      const landed = await distance()
      await wheelStream(page, transcript, { from: delta, frames: 3, decay: 1 })
      const moved = await waitFor(async () => (await distance()) > 24, 1500)
      const traveled = await distance()
      log(
        `${run.engine} Jump to ${edge} from idle: landed ${landed}px from edge, wheeled ${traveled}px away`,
      )
      if (landed > 2 || !moved)
        failures.push(
          `Jump to ${edge} from idle landed ${landed}px from the edge and wheeled ${traveled}px away`,
        )
    } finally {
      await transcript.evaluate((element) =>
        element.style.removeProperty("--desktop-slow"),
      )
    }
  }
  const startLaidOut = await transcript.evaluate(
    async (element, { unread, heading, message }) => {
      element.scrollTop = 0
      for (let frame = 0; frame < 3; frame += 1)
        await new Promise((resolve) => requestAnimationFrame(resolve))
      const top = element.getBoundingClientRect().top
      const title = element.querySelector(heading)?.getBoundingClientRect()
      const firstRow = element.querySelector(`${unread}, ${message}[data-role="user"]`)
      return {
        atTop: element.scrollTop < 1,
        titleShown: !!title && title.bottom > top,
        first:
          firstRow?.getAttribute("data-unread-turn") ??
          firstRow?.innerText.trim().split("\n")[0] ??
          null,
      }
    },
    { unread: css.unreadTurn, heading: css.conversationTitle, message: css.message },
  )
  if (
    !startLaidOut.atTop ||
    !startLaidOut.titleShown ||
    (startLaidOut.first !== "0" && startLaidOut.first !== sent[0])
  )
    failures.push(
      `the long chat was not laid out whole when it opened: its top showed ${JSON.stringify(startLaidOut)}`,
    )
  await toLatest("before the place check")
  await wheelStream(page, transcript, { from: -600, frames: 4, decay: 1 })
  await page.waitForTimeout(300)
  const marked = await transcript.evaluate((element, message) => {
    const top = element.getBoundingClientRect().top
    const row = [...element.querySelectorAll(message)].find(
      (each) => each.getBoundingClientRect().top >= top,
    )
    if (!row) return null
    window.__longChatMark = row
    return row.getBoundingClientRect().top - top
  }, css.message)
  const settled = await waitFor(
    () =>
      transcript.evaluate((element, unread) => {
        const box = element.getBoundingClientRect()
        return ![...element.querySelectorAll(unread)].some((row) => {
          const at = row.getBoundingClientRect()
          return at.bottom > box.top - box.height && at.top < box.bottom + box.height
        })
      }, css.unreadTurn),
    15_000,
  )
  if (!settled) failures.push("the turns around the reader's place were never read in")
  await page.waitForTimeout(200)
  const still = await transcript.evaluate((element) => {
    const row = window.__longChatMark
    delete window.__longChatMark
    if (!row?.isConnected) return null
    return row.getBoundingClientRect().top - element.getBoundingClientRect().top
  })
  if (marked === null || still === null || Math.abs(still - marked) > 2)
    failures.push(
      `the message the reader stopped on did not stay put as turns around it were read (${marked} then ${still} px from the top)`,
    )
  const earlyTop = page.locator(css.transcriptToTop).first()
  if ((await earlyTop.getAttribute("aria-hidden")) === "true")
    failures.push("Jump to Top was not offered several screens up a chat not read yet")
  else {
    await earlyTop.evaluate((button) => button.click())
    const reachedFirst = await waitFor(
      async () =>
        (await transcript.evaluate((element) => element.scrollTop < 1)) &&
        (await firstUserLine(transcript)) === sent[0],
      15_000,
    )
    if (!reachedFirst)
      failures.push(
        "Jump to Top, pressed before the chat was read, did not land on its first turn",
      )
  }
  await toLatest("before wheeling up")
  await page.evaluate(watchPlace, {
    transcript: css.transcript,
    message: css.message,
    heading: css.conversationTitle,
  })
  let atTop = false
  let moves
  let headings
  try {
    const box = await transcript.boundingBox()
    if (box) {
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
      atTop = await waitFor(async () => {
        await page.mouse.wheel(0, -2_000)
        const top = await transcript.evaluate(
          (element, unread) => !element.querySelector(unread) && element.scrollTop < 1,
          css.unreadTurn,
        )
        return top && (await firstUserLine(transcript)) === sent[0]
      }, 60_000)
    }
  } finally {
    ;({ moves, headings } = await page.evaluate(stopWatching))
  }
  if (!atTop) failures.push("wheeling up never reached the long chat's first turn")
  if (headings > 1)
    failures.push(
      `the chat's heading came into view ${headings} times on the way up, not once at the top`,
    )
  if (moves.length)
    failures.push(
      `the message under the top edge moved ${JSON.stringify(moves.slice(0, 5))} px while the scroll stood still`,
    )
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
    const line = trace.locator('[data-slot="tool-trace-line"]').first()
    const opened = await waitFor(async () => {
      if ((await line.getAttribute("aria-expanded")) === "true") return true
      await line.click()
      return (await line.getAttribute("aria-expanded")) === "true"
    }, 10_000)
    if (!opened) failures.push("the diff turn's tool run did not open")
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
  const momentum = trackpadMomentum(page, transcript, run.engine, {
    from: -120,
    frames: 60,
    decay: 0.95,
  })
  await page.waitForTimeout(150)
  await page
    .getByRole("button", { name: "Jump to Latest" })
    .first()
    .evaluate((button) => {
      button.focus()
      button.click()
    })
  await momentum
  const landed = await waitFor(() => atEnd(transcript), 15_000)
  await page.waitForTimeout(300)
  const latest = landed && (await atEnd(transcript))
  if (!latest)
    failures.push(
      "Jump to Latest, pressed while a trackpad's momentum still ran, did not land and stay at the long chat's end",
    )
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
  await wheelAfterJump(
    page.getByRole("button", { name: "Jump to Latest" }).first(),
    "latest",
    -120,
  )
  await wheelStream(page, transcript, { from: -600, frames: 12, decay: 1 })
  const toTop = page.locator(css.transcriptToTop).first()
  const offered = await waitFor(
    async () => (await toTop.getAttribute("aria-hidden")) !== "true",
    5_000,
  )
  if (!offered)
    failures.push("Jump to Top was not offered after wheeling up several screens")
  else {
    await toTop.click()
    const top = await waitFor(
      async () =>
        (await transcript.evaluate((element) => element.scrollTop < 1)) &&
        (await firstUserLine(transcript)) === sent[0],
      15_000,
    )
    if (!top) failures.push("Jump to Top did not land on the long chat's first turn")
    await toLatest("before checking a fresh wheel after Jump to Top")
    await wheelStream(page, transcript, { from: -600, frames: 12, decay: 1 })
    await wheelAfterJump(toTop, "top", 120)
  }
  await toLatest("at the close")
  const shortened = await transcript.evaluate(async (element) => {
    const frame = () => new Promise((resolve) => requestAnimationFrame(resolve))
    const rows = element.querySelectorAll("[data-virtual-row]")
    const last = rows[rows.length - 1]
    const height = last.getBoundingClientRect().height
    const less = Math.min(60, height / 2)
    const before = element.scrollTop
    last.style.overflow = "hidden"
    last.style.height = `${height - less}px`
    const during = element.scrollTop
    last.style.height = `${height + 200}px`
    for (let frames = 0; frames < 4; frames += 1) await frame()
    const fromEnd = element.scrollHeight - element.scrollTop - element.clientHeight
    last.style.height = ""
    last.style.overflow = ""
    for (let frames = 0; frames < 4; frames += 1) await frame()
    const settled = element.scrollHeight - element.scrollTop - element.clientHeight
    return { lowered: before - during, fromEnd, settled }
  })
  if (shortened.lowered > 0.5 || shortened.fromEnd > 2 || shortened.settled > 2)
    failures.push(
      `a turn shorter for a moment at the long chat's end lowered the position by ${Math.round(shortened.lowered)}px and left it ${Math.round(shortened.fromEnd)}px from the end once the turn had grown, ${Math.round(shortened.settled)}px at rest`,
    )
  for (const { more, lasts } of [
    { more: 40, lasts: true },
    { more: 10, lasts: false },
  ]) {
    const taller = await transcript.evaluate(
      async (element, { more, lasts }) => {
        const frame = () => new Promise((resolve) => requestAnimationFrame(resolve))
        const rows = element.querySelectorAll("[data-virtual-row]")
        const last = rows[rows.length - 1]
        const height = last.getBoundingClientRect().height
        const before = element.scrollTop
        const screen = element.clientHeight
        const outer = element.offsetHeight
        element.style.flex = "none"
        element.style.height = `${outer + more}px`
        const grew = element.clientHeight - screen
        const lowered = before - element.scrollTop
        if (!lasts) {
          element.style.flex = ""
          element.style.height = ""
        }
        last.style.overflow = "hidden"
        last.style.height = `${height + 200}px`
        for (let frames = 0; frames < 4; frames += 1) await frame()
        const fromEnd = element.scrollHeight - element.scrollTop - element.clientHeight
        element.style.flex = ""
        element.style.height = ""
        last.style.height = ""
        last.style.overflow = ""
        for (let frames = 0; frames < 4; frames += 1) await frame()
        const settled = element.scrollHeight - element.scrollTop - element.clientHeight
        return { grew, lowered, fromEnd, settled }
      },
      { more, lasts },
    )
    const how = `${more}px taller${lasts ? "" : " for a moment"}`
    if (Math.abs(taller.grew - more) > 1 || taller.lowered < 1)
      failures.push(
        `the long chat's screen was made ${how} at its end but grew ${Math.round(taller.grew)}px and the position was lowered ${Math.round(taller.lowered)}px`,
      )
    else if (taller.fromEnd > 2 || taller.settled > 2)
      failures.push(
        `a screen ${how} at the long chat's end left it ${Math.round(taller.fromEnd)}px from the end once the turn had grown, ${Math.round(taller.settled)}px at rest`,
      )
  }
  const lifted = await transcript.evaluate(async (element) => {
    const frame = () => new Promise((resolve) => requestAnimationFrame(resolve))
    const stack = element.querySelector('[data-slot="virtual-stack"]')
    const rows = element.querySelectorAll("[data-virtual-row]")
    const last = rows[rows.length - 1]
    const height = last.getBoundingClientRect().height
    const above = document.createElement("div")
    above.style.height = "42px"
    stack.before(above)
    element.scrollTop -= 2
    last.style.overflow = "hidden"
    last.style.height = `${height + 100}px`
    for (let frames = 0; frames < 4; frames += 1) await frame()
    const held = element.scrollHeight - element.scrollTop - element.clientHeight
    const before = element.scrollTop
    above.remove()
    const lowered = before - element.scrollTop
    last.style.overflow = "hidden"
    last.style.height = `${height + 200}px`
    for (let frames = 0; frames < 4; frames += 1) await frame()
    const fromEnd = element.scrollHeight - element.scrollTop - element.clientHeight
    last.style.height = ""
    last.style.overflow = ""
    for (let frames = 0; frames < 4; frames += 1) await frame()
    const settled = element.scrollHeight - element.scrollTop - element.clientHeight
    return { held, lowered, fromEnd, settled }
  })
  if (lifted.held > 2 || lifted.lowered < 30)
    failures.push(
      `a 42px block arriving before the long chat's turns as a turn grew left it ${Math.round(lifted.held)}px from the end, and taking it away lowered the position ${Math.round(lifted.lowered)}px`,
    )
  else if (lifted.fromEnd > 2 || lifted.settled > 2)
    failures.push(
      `a block before the long chat's turns going away at its end left it ${Math.round(lifted.fromEnd)}px from the end once the turn had grown, ${Math.round(lifted.settled)}px at rest`,
    )
  await backToMain(run)
  log(
    `long chat: ${seeded.turns} turns, ${shown.length} read on the way down, at most ${most} messages in the page, ${moves.length} place moves, heading shown ${headings} times`,
  )
}

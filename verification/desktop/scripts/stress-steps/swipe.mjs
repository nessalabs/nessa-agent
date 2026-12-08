import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css, keys, selectorFor } from "../lib/selectors.mjs"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled } from "../lib/stress-shared.mjs"
import { codeBlocksShowTheirCode, returnToLatest } from "../lib/stress-shared/desktop.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "swipes",
  default: 1,
  what: "times two-finger sideways swipes over the chat, the sidebar and the session list are checked to move no side column and not the right panel (all open, or the sidebars folded), while a wide table and a wide code block still take their own swipes and a session row takes none",
  after: 30,
}

/**
 * swipe: with the right panel open and every side
 * column open, two-finger swipes left and right (one, a
 * fling, two back to back) over the chat, the sidebar and
 * the session list's head move no column: a sideways swipe
 * is no way to switch columns or the panel; with the
 * sidebar and the list folded by their keys a swipe right
 * opens nothing; a wide table and a wide code block (its
 * lines in a shadow root) still scroll under a swipe, and a
 * session row takes no swipe: nothing slides or uncovers
 */
export default async function swipeStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    // An answer with a table wider than the reply: its panel scrolls
    // sideways, and a swipe over it scrolls it.
    const text = prompt(run, STRESS.table, step)
    const seen = await send(run, run.main.id, text, failures)
    const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
    if (!turn) return
    const message = page
      .locator('.workspace-message[data-role="agent"]')
      .filter({ hasText: `${SAYS.table}${text}` })
    const port = message
      .locator('[data-slot="markdown-table"]')
      .nth(1)
      .locator('[data-slot="table-container"]')
    if (!(await waitFor(async () => (await port.count()) === 1, 15_000))) {
      failures.push("the wide table to swipe over was not drawn")
      return
    }
    // The wide code block must have drawn its line before a swipe over it
    // can say anything about who took the swipe.
    await codeBlocksShowTheirCode(message, failures)
    if (failures.length) return
    const code = message.locator('[data-slot="code-block"]').nth(1)
    await sidewaysSwipes(run, step, message, port, code, failures)
  })
}

/**
 * The `swipe` step's swipes, with the wide table drawn in
 * `message` (its scroller `port`) beside the wide code block `code`: a
 * sideways two-finger swipe moves no side column and not the right panel,
 * whether everything is open or the sidebars are folded, while the table
 * and the code still take their own swipes, and a session row takes none.
 */
async function sidewaysSwipes(run, step, message, port, code, failures) {
  const page = run.page
  const columns = () =>
    page.evaluate(
      (workspace) => ({
        panel: document.querySelector(workspace)?.dataset.panel,
        sidebar: document.querySelector(workspace)?.dataset.sidebar,
        list: document.querySelector(workspace)?.dataset.list,
      }),
      css.workspace,
    )
  // Every column open to start: the sidebar and the list by their keys.
  const start = await columns()
  if (start.sidebar !== "open") await page.keyboard.press(keys.toggleSidebar)
  if (start.list !== "open") await page.keyboard.press(keys.toggleSessionList)
  // The right panel open too: a swipe moves none of them.
  if (start.panel !== "open") await page.keyboard.press(keys.togglePanel)
  const open = { panel: "open", sidebar: "open", list: "open" }
  const at = async (want) => {
    const now = await columns()
    return Object.keys(want).every((each) => now[each] === want[each])
  }
  if (!(await waitFor(() => at(open), 5_000))) {
    failures.push(`the side columns did not all open: ${JSON.stringify(await columns())}`)
    return
  }
  const all = open
  // Two fingers over the reply's words: `x` positive is the fingers
  // moving left (the Mac's natural scrolling, which Chromium assumes).
  // On Chromium the events go in through the browser's input with their
  // own times 16 ms apart, as a trackpad sends them, so a slow machine
  // cannot split one gesture in two; elsewhere they are sent as they
  // come. The pause after outlasts the gesture's end, so each is its own
  // swipe.
  const words = message.locator("p").first()
  const input =
    run.engine === "chromium" || run.engine === undefined
      ? await page.context().newCDPSession(page)
      : null
  let clock = Date.now() / 1000
  const swipe = async (over, x, y = 0, events = 8) => {
    await over.scrollIntoViewIfNeeded()
    const box = await over.boundingBox()
    const point = box && {
      x: Math.round(box.x + Math.min(box.width / 2, 120)),
      y: Math.round(box.y + Math.min(box.height / 2, 12)),
    }
    const onIt =
      point &&
      (await over.evaluate(
        (element, { x, y }) =>
          element.contains(document.elementFromPoint(x, y)) &&
          document
            .elementFromPoint(x, y)
            ?.closest(".workspace-chat, .workspace-sidebar, .workspace-list") !== null,
        point,
      ))
    if (!onIt) {
      failures.push(
        `nothing to swipe over in the chat or a side column at ${JSON.stringify(point)}`,
      )
      return
    }
    await page.mouse.move(point.x, point.y)
    clock = Math.max(clock + 1, Date.now() / 1000)
    // `x` is each event's travel, or a list of them for a gesture whose
    // events differ (a fling's momentum dying down, then the next swipe).
    const xs = Array.isArray(x) ? x : Array.from({ length: events }, () => x)
    if (!input && Array.isArray(x))
      // Elsewhere a gesture with no pause in it goes in from the page, one
      // wheel event a frame, as a trackpad sends them: a slow round trip
      // from the script cannot open a pause, and the window draws between
      // events as it would.
      await page.evaluate(
        async ({ point, xs, y }) => {
          const target = document.elementFromPoint(point.x, point.y)
          for (const deltaX of xs) {
            await new Promise((done) => requestAnimationFrame(done))
            target?.dispatchEvent(
              new WheelEvent("wheel", {
                bubbles: true,
                cancelable: true,
                clientX: point.x,
                clientY: point.y,
                deltaX,
                deltaY: y,
              }),
            )
          }
        },
        { point, xs, y },
      )
    else
      for (const [i, each] of xs.entries()) {
        if (input)
          await input.send("Input.dispatchMouseEvent", {
            type: "mouseWheel",
            x: point.x,
            y: point.y,
            deltaX: each,
            deltaY: y,
            timestamp: clock + i * 0.016,
          })
        else await page.mouse.wheel(each, y)
      }
    await page.waitForTimeout(400)
  }
  // Each swipe has waited out its gesture (`swipe`'s pause), so the
  // columns read now are the ones it left.
  const expect = async (label, want) => {
    const now = await columns()
    if (!(await at(want)))
      failures.push(
        `${label}: the columns are ${JSON.stringify(now)}, not ${JSON.stringify(want)}`,
      )
  }
  // Over the wide table the swipe is the table's: it scrolls, nothing folds.
  // First, with every column open, where the reply is narrowest.
  const hidden = await port.evaluate((each) => each.scrollWidth - each.clientWidth)
  if (hidden <= 1) failures.push(`the wide table does not scroll (${hidden} px hidden)`)
  const scrolled = await port.evaluate((each) => each.scrollLeft)
  await swipe(port, 15)
  await expect("a swipe over the wide table", all)
  if ((await port.evaluate((each) => each.scrollLeft)) <= scrolled)
    failures.push("a swipe over the wide table did not scroll it")
  // Over a wide code block the same. The highlighter draws its lines in a
  // shadow root, where the wheel's target is only the root's host and its
  // scroller is out of reach of the target's own parents.
  const codeScroll = () =>
    code.evaluate((block) => {
      const walk = (root) => {
        for (const each of root.querySelectorAll("*")) {
          const overflow = getComputedStyle(each).overflowX
          if (
            each.scrollWidth > each.clientWidth + 1 &&
            (overflow === "auto" || overflow === "scroll")
          )
            return each.scrollLeft
          const inner = each.shadowRoot && walk(each.shadowRoot)
          if (inner !== null && inner !== undefined) return inner
        }
        return null
      }
      return walk(block)
    })
  // The highlighter draws a block's lines only once it is in view.
  await code.scrollIntoViewIfNeeded()
  if (!(await waitFor(async () => (await codeScroll()) !== null, 15_000)))
    failures.push("the wide code block does not scroll")
  else {
    const before = await codeScroll()
    await swipe(code, 15)
    await expect("a swipe over the wide code block", all)
    if ((await codeScroll()) <= before)
      failures.push("a swipe over the wide code block did not scroll it")
  }
  // Over the reply's words a swipe either way moves nothing: one swipe, a
  // fling, two back to back, and one picking up as the last one's momentum
  // fades. The right panel stays too.
  const fling = [15, 15, 15, 15, 15, 15, 8, 4, 2, 1, 0.5]
  const fading = [15, 15, 15, 15, 15, 15, 12, 10, 8, 6, 5, 4, 3]
  const picking = [4, 8, 14, 18, 18, 18, 18, 18]
  const neg = (xs) => xs.map((each) => -each)
  for (const [label, x, events] of [
    ["a swipe left", 15, 8],
    ["a fling left", 15, 30],
    ["two swipes left back to back", [...fling, ...fling]],
    ["a second swipe left as the first one's momentum fades", [...fading, ...picking]],
    ["a swipe right", -15, 8],
    ["two swipes right back to back", neg([...fling, ...fling])],
  ]) {
    await swipe(words, x, 0, events)
    await expect(`${label} over the chat`, all)
  }
  // Over the side columns the same: the sidebar and the list's head.
  const inSidebar = page.locator(css.overviewEntry).first()
  const listHead = page.locator(`${css.sessionList} .desktop-column-title`).first()
  for (const [label, over] of [
    ["the sidebar", inSidebar],
    ["the session list", listHead],
  ]) {
    await swipe(over, 15)
    await expect(`a swipe left over ${label}`, all)
    await swipe(over, -15)
    await expect(`a swipe right over ${label}`, all)
  }
  // A session row takes no swipe of its own: a swipe either way over it
  // uncovers no actions, moves no row and no column, and opens nothing.
  // Each swipe goes in from the page as one burst, as session-rows.mjs
  // sends them, and waits past the 140 ms a wheel gesture takes to end.
  const row = page.locator(selectorFor.sessionListRowFor(run.main.id))
  const rowSwipe = async (deltaX) => {
    await row.scrollIntoViewIfNeeded()
    await row.hover()
    await row.evaluate((element, deltaX) => {
      for (let i = 0; i < 6; i += 1)
        element.dispatchEvent(
          new WheelEvent("wheel", { deltaX, bubbles: true, cancelable: true }),
        )
    }, deltaX)
    await page.waitForTimeout(400)
  }
  const rowAt = async () => (await row.boundingBox())?.x
  const rowStart = await rowAt()
  for (const [label, deltaX] of [
    ["a swipe left over a session row", 40],
    ["a swipe right over a session row", -40],
  ]) {
    await rowSwipe(deltaX)
    await expect(label, all)
    const at = await rowAt()
    if (at === undefined || Math.abs(at - rowStart) > 1)
      failures.push(`${label} moved it to ${at}, from ${rowStart}`)
    const uncovered = await row
      .locator("xpath=..")
      .locator('[data-slot*="swipe"]')
      .count()
    if (uncovered) failures.push(`${label} drew ${uncovered} swipe action(s)`)
  }
  // Folded by their keys, the sidebar and the list stay folded under a
  // swipe right, as they once would have opened.
  await page.keyboard.press(keys.toggleSessionList)
  await page.keyboard.press(keys.toggleSidebar)
  const none = { ...all, sidebar: "closed", list: "closed" }
  if (!(await waitFor(() => at(none), 5_000)))
    failures.push(
      `the sidebars did not fold by their keys: ${JSON.stringify(await columns())}`,
    )
  else {
    await swipe(words, -15)
    await expect("a swipe right with the sidebars folded", none)
    await swipe(words, -15, 0, 30)
    await expect("a fling right with the sidebars folded", none)
  }
  await page.keyboard.press(keys.toggleSidebar)
  await page.keyboard.press(keys.toggleSessionList)
  if (!(await waitFor(() => at(all), 5_000)))
    failures.push(
      `the sidebars did not open by their keys: ${JSON.stringify(await columns())}`,
    )
  if (run.evidence)
    await page.screenshot({ path: join(run.evidence, "swipe-all-open.png") })
  // The panel as the step found it, for the steps after.
  if (start.panel !== "open") await page.keyboard.press(keys.togglePanel)
  // Back to the newest turn the swipes scrolled away from, for the reply
  // and the steps after.
  await returnToLatest(run, failures)
  // The conversation still takes a message.
  await replyStep(run, { ...step, extra: " after swiping" }, failures)
}

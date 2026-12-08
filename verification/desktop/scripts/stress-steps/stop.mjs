import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls, css } from "../lib/selectors.mjs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  MAIN_CHANNEL,
  dock,
  expectShown,
  prompt,
  send,
  settled,
} from "../lib/stress-shared.mjs"
import { sendShown, stopShown } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "stops",
  default: 2,
  what: "turns stopped with the composer's Stop",
  shuffled: 10,
}

/**
 * stop: Send turns into Stop while the turn runs; Stop cancels it.
 * While it runs, the window shows work one way, shimmering
 * words, with no turning arc in a pane's header, the sidebar
 * or the line under the turn: the chat's channel name
 * shimmers, its settings show only under the pointer;
 * stopped, the name is plain again
 */
export default async function stopStep(run, step, failures) {
  const text = prompt(run, STRESS.wait, step)
  const seen = await send(run, run.main.id, text, failures)
  await expectShown(run.page, SAYS.waiting, failures)
  if (!(await stopShown(run.page))) {
    failures.push("Send did not turn into Stop while the turn ran")
    return
  }
  await oneWorkingSign(run, run.main.id, failures)
  await channelRunning(run.page, MAIN_CHANNEL, true, failures)
  await dock(run.page)
    .getByRole(...composerControls.stop)
    .click({ timeout: 10_000 })
  await settled(run, run.main.id, seen, text, "cancelled", failures)
  if (!(await sendShown(run.page))) failures.push("Stop did not turn back into Send")
  // Background turns run in the same channel and keep it running: the
  // channel is idle only once they are drained and held.
  await run.exclusive(() => channelRunning(run.page, MAIN_CHANNEL, false, failures))
}

/**
 * A channel in the sidebar shows that something runs in it by its name
 * shimmering, with no glyph at its row's end, and its name says "Running" to
 * a reader. Its settings stay hidden until the row is pointed at. Without a
 * running turn the name is plain.
 */
async function channelRunning(page, name, running, failures) {
  const row = page
    .locator(`${css.sidebar} ${css.kitRowFrame}`)
    .filter({ has: page.getByText(name, { exact: true }) })
    .filter({ has: page.locator(".workspace-row-icon") })
    .first()
  const read = () =>
    row.evaluate((frame) => {
      // How much of an element shows: its opacity times every ancestor's.
      const shown = (element) => {
        if (!element) return null
        let opacity = 1
        for (let at = element; at; at = at.parentElement)
          opacity *= Number(getComputedStyle(at).opacity)
        return opacity
      }
      return {
        counted: frame.querySelector("[data-trailing='count']") !== null,
        shimmer: frame.querySelector(".workspace-shimmer[data-working]") !== null,
        spinner: frame.querySelectorAll('.workspace-status[data-status="running"]')
          .length,
        settings: shown(frame.querySelector("[data-channel-settings-open]")),
        said: (
          frame.querySelector("[data-size]")?.getAttribute("aria-label") ?? ""
        ).includes("Running"),
      }
    })
  if (!(await row.count())) {
    // The tree layout draws its channels as branches, whose controls already
    // show only under the pointer; this check is the columns layout's.
    const branch = page.locator(`${css.sidebar} [data-row="channel"]`, { hasText: name })
    if (!(await branch.count())) failures.push(`no channel ${name} in the sidebar`)
    return
  }
  // Away from the window's left edge, where the pointer would peek the sidebar out.
  await page.mouse.move(600, 400)
  const wanted = (now) =>
    now.spinner === 0 && now.shimmer === running && now.said === running
  let now = await read()
  await waitFor(async () => wanted((now = await read())), 10_000)
  if (now.spinner > 0)
    failures.push(
      `channel ${name} draws a turning arc (${now.spinner}): ${JSON.stringify(now)}`,
    )
  else if (!wanted(now))
    failures.push(
      `channel ${name}'s name ${running ? "does not shimmer while" : "still shimmers after"} a turn runs: ${JSON.stringify(now)}`,
    )
  if (now.settings === null) {
    failures.push(`channel ${name} has no settings`)
    return
  }
  // Settled, not after a fixed wait: the kit fades them over its transition.
  const atRest =
    (await waitFor(async () => {
      const at = await read()
      return at.settings === 0 ? at : null
    }, 5_000)) ?? (await read())
  if (atRest.settings !== 0)
    failures.push(`channel ${name} shows its settings at rest (${atRest.settings})`)
  await row.locator(":scope > [data-size]").hover({ timeout: 10_000 })
  const pointed =
    (await waitFor(async () => {
      const at = await read()
      return at.settings === 1 ? at : null
    }, 5_000)) ?? (await read())
  if (pointed.settings !== 1)
    failures.push(`channel ${name} pointed at shows its settings at ${pointed.settings}`)
  // The name keeps saying it works under the pointer: nothing takes its place.
  if (pointed.shimmer !== running)
    failures.push(
      `channel ${name} pointed at ${running ? "stops" : "starts"} shimmering: ${JSON.stringify(pointed)}`,
    )
  await page.mouse.move(600, 400)
}

/**
 * While a turn runs, the window shows work one way: shimmering words, with no
 * turning arc in a pane's header, the sidebar, or the line under the turn.
 * A line under the turn, where one is drawn, is its words alone; a session
 * row in the sidebar's tree, where one lists the chat, shimmers its title.
 */
async function oneWorkingSign(run, conversationId, failures) {
  const read = () =>
    run.page.evaluate(
      ({ header, sidebar, id }) => {
        const arcs = (scope) =>
          [...document.querySelectorAll(scope)].reduce(
            (sum, at) =>
              sum +
              at.querySelectorAll('.workspace-status[data-status="running"]').length,
            0,
          )
        const lines = [...document.querySelectorAll(".workspace-live")]
        const row = document.querySelector(
          `${sidebar} .workspace-thread-row[data-session-row="${id}"]`,
        )
        return {
          header: arcs(header),
          sidebar: arcs(sidebar),
          lines: lines.length,
          lineArcs: arcs(".workspace-live"),
          plainLines: lines.filter((line) => !line.querySelector(".workspace-shimmer"))
            .length,
          row: row
            ? row.querySelector(".workspace-shimmer[data-working]") !== null
            : null,
        }
      },
      { header: css.paneHeader, sidebar: css.sidebar, id: conversationId },
    )
  // The tree's row learns of the turn from the list's next frame.
  const now =
    (await waitFor(async () => {
      const at = await read()
      return at.row !== false ? at : null
    }, 5_000)) ?? (await read())
  if (now.header > 0) failures.push(`a pane header draws a turning arc (${now.header})`)
  if (now.sidebar > 0) failures.push(`the sidebar draws a turning arc (${now.sidebar})`)
  if (now.lineArcs > 0)
    failures.push(`the line under the turn draws a turning arc (${now.lineArcs})`)
  if (now.plainLines > 0)
    failures.push(`${now.plainLines} line(s) under a running turn do not shimmer`)
  if (now.row === false)
    failures.push("the running chat's sidebar row does not shimmer its title")
  log(
    `one working sign: ${now.lines} live line(s), sidebar row ${now.row === null ? "not listed" : "shimmers"}`,
  )
  if (run.evidence)
    await run.page
      .screenshot({
        path: join(run.evidence, `working-${run.engine ?? "window"}.png`),
        timeout: 4_000,
        animations: "allow",
      })
      .catch((error) => log(`working screenshot: ${error.message.split("\n")[0]}`))
}

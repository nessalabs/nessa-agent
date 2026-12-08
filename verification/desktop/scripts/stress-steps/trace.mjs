import {
  SAYS,
  STRESS,
  TRACE_CALLS,
  TRACE_PAUSE_MS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled } from "../lib/stress-shared.mjs"
import { liveShot } from "../lib/stress-shared/desktop.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "traces",
  default: 1,
  what: "turns whose tool calls the window draws as a waterfall, with their times and input kept by the gateway",
  shuffled: 360,
}

/**
 * trace: the agent makes three calls, one failing, then answers: the
 * gateway's view keeps each call's start and end time and the
 * input it was made with; the window draws them as one folded
 * line, "Ran 3 tools", that opens to a row per call, each with
 * its status and a bar on the shared time axis (at least as
 * wide as it is tall, ending inside the axis), and a call's
 * card shows its input. While the run is still at work it
 * alone says so: its line reads "Working", open or folded, the
 * call at work is named once, and no live row repeats it
 */
export default async function traceStep(run, step, failures) {
  const text = prompt(run, STRESS.trace, step)
  const seen = await send(run, run.main.id, text, failures)
  await traceWhileLive(run, failures)
  const { view, turn } = await settled(
    run,
    run.main.id,
    seen,
    text,
    "completed",
    failures,
  )
  if (!turn) return
  // The gateway keeps every call of the turn with when it started and
  // ended, and the input it was made with.
  const tools = view.tools.filter((tool) => tool.executionId === turn.executionId)
  if (tools.length !== TRACE_CALLS.length) {
    failures.push(`the trace turn kept ${tools.length} calls, not ${TRACE_CALLS.length}`)
    return
  }
  for (const [index, tool] of tools.entries()) {
    const call = TRACE_CALLS[index]
    const name = `call ${index + 1} (${call.tool})`
    if (tool.status !== call.status)
      failures.push(`${name} is ${tool.status}, not ${call.status}`)
    if (typeof tool.startedAtMs !== "number" || typeof tool.endedAtMs !== "number") {
      failures.push(
        `${name} kept no start or end: ${tool.startedAtMs}, ${tool.endedAtMs}`,
      )
      continue
    }
    if (tool.endedAtMs < tool.startedAtMs)
      failures.push(
        `${name} ended ${tool.startedAtMs - tool.endedAtMs} ms before it started`,
      )
    let input
    try {
      input = JSON.parse(tool.input)
    } catch {
      failures.push(`${name} kept no input: ${JSON.stringify(tool.input)}`)
      continue
    }
    // A harness reports the arguments themselves (Claude) or its own
    // record of the call, naming the tool (Codex): either way the input is
    // this call's, not another's.
    const own =
      input && typeof input === "object" && "arguments" in input && "tool" in input
        ? input.tool === call.tool && JSON.stringify(input.arguments)
        : JSON.stringify(input)
    if (own !== JSON.stringify(call.arguments))
      failures.push(
        `${name}'s input ${tool.input} is not ${JSON.stringify(call.arguments)}`,
      )
  }
  // The pause runs after the previous call's end is queued and before the
  // next call is queued. Both times are that queue time on the process
  // timeline, so a late read cannot shrink the gap. The next call starts
  // no sooner than the pause.
  for (let index = 1; index < tools.length; index += 1) {
    const gap = tools[index].startedAtMs - tools[index - 1].endedAtMs
    if (gap < TRACE_PAUSE_MS - 100)
      failures.push(
        `call ${index + 1} started ${gap} ms after the one before, not after the pause`,
      )
  }
  // The window draws the run as one line, folded once the agent wrote past
  // it, that opens to a row per call, each with its bar and status.
  const message = run.page
    .locator('.workspace-message[data-role="agent"]')
    .filter({ hasText: `${SAYS.trace}${text}` })
  const line = message.locator('[data-slot="tool-trace-line"]')
  const folded = await waitFor(
    async () =>
      (await line.count()) === 1 &&
      (await line.getAttribute("aria-expanded")) === "false" &&
      (await line.textContent()).includes(`Ran ${TRACE_CALLS.length} tools`),
    15_000,
  )
  if (run.evidence)
    await message.screenshot({
      path: join(run.evidence, `trace-${run.engine ?? "window"}-folded.png`),
    })
  if (!folded) {
    failures.push(
      `the window does not draw the run as one folded line: ${JSON.stringify(
        (await line.count()) ? await line.textContent() : null,
      )}`,
    )
    return
  }
  // The line stays where it was clicked, including when the reader is at the
  // end (`tool-disclosure.ts`). It must not move up. A close at the end may
  // move it down only as far as the browser clamps scrollTop.
  const place = (locator) =>
    locator.evaluate((element) => {
      const scroller = element.closest(".workspace-transcript")
      return {
        top: element.getBoundingClientRect().top,
        scroll: scroller instanceof HTMLElement ? scroller.scrollTop : 0,
      }
    })
  const stayed = (before, after, what) => {
    const up = before.top - after.top
    const down = after.top - before.top
    const scrollDelta = after.scroll - before.scroll
    if (up > 1) failures.push(`${what} moved up ${up.toFixed(1)}px`)
    if (down > 1 && scrollDelta > -down + 1)
      failures.push(
        `${what} moved down ${down.toFixed(1)}px while scroll moved ${scrollDelta.toFixed(1)}px`,
      )
  }
  const disclosureSettled = () =>
    run.page.waitForFunction(() => {
      const scroller = document.querySelector(".workspace-transcript")
      const moving = [
        ...(scroller?.querySelectorAll("[data-slot='tool-trace']") ?? []),
      ].some((trace) => {
        const animations =
          trace.getAnimations?.({ subtree: true }) ?? trace.getAnimations?.() ?? []
        return animations.some((animation) => animation.playState === "running")
      })
      return (
        Boolean(scroller) && !scroller.hasAttribute("data-disclosure-hold") && !moving
      )
    })
  await line.scrollIntoViewIfNeeded()
  const lineAt = await place(line)
  await line.evaluate((element) => element.click())
  await disclosureSettled()
  stayed(lineAt, await place(line), "opening the run")
  const rows = message.locator('[data-slot="tool-trace-step"]')
  const opened = await waitFor(
    async () =>
      (await line.getAttribute("aria-expanded")) === "true" &&
      (await rows.count()) === TRACE_CALLS.length,
    5_000,
  )
  if (!opened) {
    failures.push(
      `the run opened to ${await rows.count()} rows, not ${TRACE_CALLS.length}`,
    )
    return
  }
  // Each bar starts where its call started on the shared axis, as a share
  // of the run: a settled run's axis spans the first call's start to the
  // last call's end (`ToolTrace`'s domain), so a clock read wrong — the
  // wrong sign, seconds for milliseconds — moves the bars.
  const drawn = await rows.evaluateAll((elements) =>
    elements.map((row) => {
      const bar = row.querySelector('[data-slot="tool-trace-bar"]')
      const track = bar?.parentElement?.getBoundingClientRect()
      const box = bar?.getBoundingClientRect()
      return {
        status: row.dataset.status,
        at: bar && track.width ? (box.left - track.left) / track.width : null,
        width: box?.width ?? 0,
        height: box?.height ?? 0,
        over: bar && track ? box.right - track.right : 0,
        // The name column: how far its label and detail reach past the
        // start of the bar's track, and whether the label is cut.
        name: (() => {
          const column = row.children[1]
          if (!(column instanceof HTMLElement) || !track) return null
          const parts = [...column.children].filter(
            (part) => !part.classList.contains("sr-only"),
          )
          const label = parts[0]
          return {
            text: label?.textContent ?? "",
            past: Math.max(
              ...[column, ...parts].map(
                (part) => part.getBoundingClientRect().right - track.left,
              ),
            ),
            cut: label ? label.scrollWidth > label.clientWidth : false,
            color: label ? getComputedStyle(label).color : "",
            detail: (() => {
              const detail = column.querySelector("[data-cut]")
              return detail
                ? { text: detail.textContent ?? "", from: detail.dataset.cut }
                : null
            })(),
          }
        })(),
      }
    }),
  )
  const first = tools[0].startedAtMs
  const span = Math.max(1, ...tools.map((tool) => tool.endedAtMs - first))
  for (const [index, row] of drawn.entries()) {
    if (row.status !== TRACE_CALLS[index].status)
      failures.push(
        `row ${index + 1} is drawn ${row.status}, not ${TRACE_CALLS[index].status}`,
      )
    const expected = (tools[index].startedAtMs - first) / span
    if (row.at === null) failures.push(`row ${index + 1} has no bar on the time axis`)
    else if (Math.abs(row.at - expected) > 0.03)
      failures.push(
        `row ${index + 1}'s bar starts ${(row.at * 100).toFixed(1)}% along the axis, not ${(expected * 100).toFixed(1)}%`,
      )
    // An instant call is still a round dot, never a hairline, and the
    // last one stays inside the axis.
    if (row.at !== null && row.width + 0.5 < row.height)
      failures.push(
        `row ${index + 1}'s bar is ${row.width.toFixed(1)} px wide, narrower than its ${row.height.toFixed(1)} px height`,
      )
    if (row.over > 0.5)
      failures.push(`row ${index + 1}'s bar ends ${row.over.toFixed(1)} px past the axis`)
    // A name never runs under the bar: a long one is cut where the track
    // starts, and keeps its whole text for a reader.
    const title = TRACE_CALLS[index].title
    if (!row.name) failures.push(`row ${index + 1} has no name column`)
    else {
      if (row.name.past > 0.5)
        failures.push(
          `row ${index + 1}'s name runs ${row.name.past.toFixed(1)} px under the bar`,
        )
      if (title && !row.name.cut)
        failures.push(
          `row ${index + 1}'s long name ${JSON.stringify(row.name.text)} is not cut`,
        )
      if (title && row.name.text !== title)
        failures.push(
          `row ${index + 1}'s name reads ${JSON.stringify(row.name.text)}, not its title`,
        )
    }
  }
  // The verb is never cut (only a long title of its own is). A path gives
  // way from its start, keeping the file name; anything else from its end.
  // A failed call is told by its glyph and bar: its words keep the tone of
  // a call that went well (UI audit #24).
  for (const [index, row] of drawn.entries()) {
    if (!row.name) continue
    if (!TRACE_CALLS[index].title && row.name.cut)
      failures.push(`row ${index + 1}'s verb ${JSON.stringify(row.name.text)} is cut`)
    const detail = row.name.detail
    if (detail) {
      const path = !/\s/.test(detail.text) && detail.text.includes("/")
      if (detail.from !== (path ? "start" : "end"))
        failures.push(
          `row ${index + 1}'s detail ${JSON.stringify(detail.text)} is cut from its ${detail.from}`,
        )
    }
  }
  const fine = drawn.find((row) => row.status !== "failed" && row.name)
  for (const [index, row] of drawn.entries())
    if (row.status === "failed" && fine && row.name?.color !== fine.name.color)
      failures.push(
        `row ${index + 1} failed and its words are drawn ${row.name?.color}, not ${fine.name.color}`,
      )
  // A call's card shows the input it was made with.
  const asked = TRACE_CALLS.findIndex((call) => Object.keys(call.arguments).length)
  const row = rows.nth(asked)
  const rowAt = await place(row)
  await row.evaluate((element) => element.click())
  await disclosureSettled()
  stayed(rowAt, await place(row), "opening the call")
  const card = message.locator(`[id="${await row.getAttribute("aria-controls")}"]`)
  await card.getByRole("tab", { name: "Input" }).click()
  const value = String(Object.values(TRACE_CALLS[asked].arguments)[0])
  const shown = await waitFor(
    async () =>
      (
        await card.locator('[role="tabpanel"][data-state="active"]').textContent()
      )?.includes(value),
    5_000,
  )
  if (!shown) failures.push(`call ${asked + 1}'s card does not show its input ${value}`)
  if (run.evidence)
    await message.screenshot({
      path: join(run.evidence, `trace-${run.engine ?? "window"}-opened.png`),
    })
  // Folded again, as the person left it. The line does not jump up.
  const foldAt = await place(line)
  await line.evaluate((element) => element.click())
  await disclosureSettled()
  stayed(foldAt, await place(line), "closing the run")
  if (
    !(await waitFor(
      async () => (await line.getAttribute("aria-expanded")) === "false",
      5_000,
    ))
  )
    failures.push("the run does not fold again")
}

/**
 * The `trace` turn's run while it is still at work, after its last call: the
 * run's trace alone says so. Open, it reads "Working" over a row per call,
 * and the call at work is named once, in the run, with no live row under it
 * saying the same; folded, its line still reads "Working". The run is live
 * only for the turn's hold, so what it draws is read in one go, and nothing
 * after that waits on it still being live.
 */
async function traceWhileLive(run, failures) {
  const drawn = await waitFor(
    () =>
      run.page.evaluate(
        (tools) => {
          const works = document.querySelectorAll(
            '.workspace-work[data-status="running"]',
          )
          if (works.length !== 1) return null
          const work = works[0]
          const rows = work.querySelectorAll('[data-slot="tool-trace-step"]')
          if (rows.length !== tools.length) return null
          const last = rows[rows.length - 1].textContent ?? ""
          const label = tools.find((tool) => last.includes(tool)) ?? null
          const count = (text) => (label ? (text ?? "").split(label).length - 1 : 0)
          // The turn's own message, and any live row drawn in its transcript:
          // an earlier run of the same calls is not this one.
          const live = [
            ...(work
              .closest(".workspace-transcript")
              ?.querySelectorAll(".workspace-live") ?? []),
          ]
          return {
            label,
            last,
            line: work.querySelector('[data-slot="tool-trace-line"]')?.textContent ?? "",
            rows: live.length,
            times:
              count(work.closest(".workspace-message")?.textContent) +
              live.reduce((sum, row) => sum + count(row.textContent), 0),
          }
        },
        TRACE_CALLS.map((call) => call.tool),
      ),
    15_000,
  )
  if (!drawn) {
    failures.push(
      `the window never drew the trace turn's ${TRACE_CALLS.length} calls as a live run`,
    )
    return
  }
  if (drawn.rows !== 0)
    failures.push(`a live row repeats the running trace under it (${drawn.rows})`)
  if (drawn.times !== 1)
    failures.push(
      `the call at work, ${drawn.label ?? JSON.stringify(drawn.last)}, is named ${drawn.times} times, not once`,
    )
  if (!drawn.line.includes("Working"))
    failures.push(`the live run's line reads ${JSON.stringify(drawn.line)}`)
  const work = run.page.locator('.workspace-work[data-status="running"]')
  const transcript = run.page.locator(".workspace-transcript").filter({ has: work })
  const line = work.locator('[data-slot="tool-trace-line"]')
  if (run.evidence) await liveShot(run, transcript, "live")
  // Folded while it works, its line is the one sign of it, still "Working".
  // A turn that ended first has nothing left to fold.
  try {
    await line.click({ timeout: 2_000 })
  } catch {
    if ((await work.count()) === 0) return
    throw new Error("the live run's line cannot be clicked")
  }
  const folded = await waitFor(
    async () =>
      (await work.count()) === 0 ||
      ((await line.getAttribute("aria-expanded", { timeout: 500 }).catch(() => null)) ===
        "false" &&
        ((await line.textContent({ timeout: 500 }).catch(() => "")) ?? "").includes(
          "Working",
        ) &&
        (await transcript.locator(".workspace-live").count()) === 0),
    2_000,
  )
  if (!folded) failures.push("the live run, folded, does not read Working on its own")
  else if (run.evidence) await liveShot(run, transcript, "live-folded")
}

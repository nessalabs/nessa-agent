import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  RUN_COMMAND,
  RUN_PRINTS,
} from "../../../../scripts/mcp-test-server/scenarios/stress/desktop.mjs"
import { css } from "../lib/selectors.mjs"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled } from "../lib/stress-shared.mjs"
import {
  gridRows,
  returnToLatest,
  showMainAgain,
  terminalsBuilt,
} from "../lib/stress-shared/desktop.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "runs",
  default: 1,
  what: "replies with shell fences the person runs: Run shows the output inline and ends with its exit and time, the stop icon interrupts a console fence's command, Run again starts anew and the terminal icon opens the run in a pane",
  shuffled: 540,
}

export default async function runStep(run, step, failures) {
  if (!(await terminalsBuilt(run, failures))) return
  const asked = prompt(run, STRESS.runBlock, step)
  const seen = await send(run, run.main.id, asked, failures)
  const { turn } = await settled(run, run.main.id, seen, asked, "completed", failures)
  if (!turn) return
  await run.exclusive(async () => {
    const page = run.page
    const message = page
      .locator('.workspace-message[data-role="agent"]')
      .filter({ hasText: `${SAYS.runBlock}${asked}` })
    const blocks = message.locator("[data-run-block]")
    if (!(await waitFor(async () => (await blocks.count()) === 2, 15_000))) {
      failures.push(`the reply drew ${await blocks.count()} Run blocks, not 2`)
      return
    }
    const [prints, waits] = [blocks.nth(0), blocks.nth(1)]
    // Run: the output shows under the block, then its exit and time.
    await prints.locator("[data-run-button]").click()
    const finished = await waitFor(
      async () => (await prints.getAttribute("data-run-state")) === "exited",
      20_000,
    )
    if (!finished) {
      failures.push(
        `the first Run never ended: it reads ${await prints.getAttribute("data-run-state")}, its bar says ${JSON.stringify(
          await prints
            .locator(".workspace-run-bar")
            .innerText()
            .catch(() => null),
        )}`,
      )
      return
    }
    const grid = prints.locator('[data-slot="terminal-grid"]')
    const printed = await waitFor(
      async () => (await gridRows(grid)).some((row) => row.trim() === RUN_PRINTS),
      10_000,
    )
    if (!printed)
      failures.push(
        `Run's output does not show ${RUN_PRINTS}: ${JSON.stringify((await gridRows(grid)).filter((row) => row.trim()))}`,
      )
    // Scrolling the chat over the output scrolls the chat, not its history.
    await grid.hover()
    await run.page.mouse.wheel(0, -400)
    await run.page.waitForTimeout(300)
    if (await prints.locator('[data-slot="terminal-scrolled"]').count())
      failures.push("scrolling the chat over Run's output scrolled the output back")
    // As typed in a terminal: the prompt, then the command, above its output.
    // A long prompt wraps the command onto the next row, so the rows above
    // the output are read as one run of text.
    const rows = await gridRows(grid)
    const printedAt = rows.findIndex((row) => row.trim() === RUN_PRINTS)
    const above = rows.slice(0, Math.max(printedAt, 0)).join("").trimEnd()
    const prompted =
      above.endsWith(RUN_COMMAND) && above.slice(0, -RUN_COMMAND.length).trim().length > 0
    if (printedAt < 0 || !prompted)
      failures.push(
        `Run's output does not show the command after a prompt above what it printed: ${JSON.stringify(rows.filter((row) => row.trim()))}`,
      )
    const status = prints.locator("[data-run-exit]")
    const words = (await status.count()) ? await status.innerText() : ""
    if (!/^exit 0 · \d/.test(words))
      failures.push(`the finished Run says ${JSON.stringify(words)}`)
    const runs = (await run.client.terminals.list()).filter(
      (each) => each.kind === "run" && each.conversationId === run.main.id,
    )
    if (!runs.some((each) => each.state === "exited" && each.exitStatus === 0))
      failures.push("the gateway does not list the finished run as exited 0")
    if (!(await prints.locator("[data-run-button]").innerText()).includes("Run again"))
      failures.push("a finished Run does not offer Run again")
    // The box stops at the last printed row, and the bar folds it away.
    await foldsItsOutput(
      prints,
      failures,
      run.evidence
        ? (state) =>
            message.screenshot({
              path: join(run.evidence, `run-${run.engine}-${step.index}-${state}.png`),
            })
        : undefined,
    )
    if (run.evidence)
      await message.screenshot({
        path: join(run.evidence, `run-${run.engine}-${step.index}.png`),
      })
    // The console fence runs its $ line only, and the stop icon interrupts it.
    await waits.locator("[data-run-button]").click()
    const running = await waitFor(
      async () => (await waits.getAttribute("data-run-state")) === "running",
      15_000,
    )
    if (!running) failures.push("the console fence's Run never started")
    else {
      await waits.getByRole("button", { name: "Stop" }).click()
      const stopped = await waitFor(
        async () => (await waits.getAttribute("data-run-state")) === "exited",
        10_000,
      )
      const exit = stopped
        ? await waits.locator("[data-run-exit]").getAttribute("data-run-exit")
        : ""
      if (!stopped) failures.push("Stop did not end the console fence's run")
      else if (exit === "0") failures.push("a stopped run says it exited 0")
    }
    // Run again starts a new run under the same block; the terminal icon opens it in a pane.
    await prints.locator("[data-run-button]").click()
    const again = await waitFor(async () => {
      const now = (await run.client.terminals.list()).filter(
        (each) => each.kind === "run" && each.conversationId === run.main.id,
      )
      return now.length === runs.length + 2
    }, 15_000)
    if (!again) failures.push("Run again did not start a new run")
    // Beside the chat: the chat stays in its own pane.
    const panesBefore = await page.locator(css.pane).count()
    await prints.getByRole("button", { name: "Open Beside" }).click()
    const pane = page.locator(".workspace-terminal-pane")
    if (
      !(await pane
        .first()
        .waitFor({ timeout: 5_000 })
        .then(
          () => true,
          () => false,
        ))
    )
      failures.push("the Run's terminal icon opened no pane")
    else {
      if ((await page.locator(css.pane).count()) !== panesBefore + 1)
        failures.push("the Run's terminal icon took the chat's pane, not one beside it")
      if (await prints.locator("[data-run-output]").count())
        failures.push("the Run still draws its output inline while a pane shows it")
      if (run.evidence)
        await page.screenshot({
          path: join(run.evidence, `run-${run.engine}-${step.index}-beside.png`),
        })
      const close = pane.first().getByRole("button", { name: /^(Close|End Terminal)$/ })
      await close.click()
    }
    // Leave no runs behind.
    for (const each of await run.client.terminals.list())
      if (each.kind === "run" && each.conversationId === run.main.id)
        await run.client.terminals.close(each.terminalId).catch(() => {})
    await showMainAgain(run, failures)
    // The wheel above scrolled the chat up: back to its newest turn, which
    // later steps send to.
    await returnToLatest(run, failures)
  })
}

/**
 * A watched Run that ended stays open, its box no taller than what it
 * printed; the bar's chevron folds the output away and brings it back.
 */
async function foldsItsOutput(block, failures, shot) {
  const output = block.locator("[data-run-output]")
  const fold = block.locator("[data-run-fold]")
  if (!(await output.count())) {
    failures.push("a Run that ended while watched folded its output away")
    return
  }
  const fitted = await waitFor(async () => {
    const [box, grid] = await Promise.all([
      output.boundingBox(),
      output.locator('[data-slot="terminal-grid"]').boundingBox(),
    ])
    return box && grid && box.height < grid.height
  }, 5_000)
  if (!fitted) failures.push("an ended Run's box keeps the blank rows under its output")
  await shot?.("open")
  await fold.click()
  if (
    !(await waitFor(async () => (await output.count()) === 0, 3_000)) ||
    (await fold.getAttribute("aria-expanded")) !== "false"
  )
    failures.push("the Run bar's chevron did not fold the output away")
  await shot?.("folded")
  await fold.click()
  if (!(await waitFor(async () => (await output.count()) === 1, 3_000)))
    failures.push("the Run bar's chevron did not bring the output back")
}

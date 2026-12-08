import { css, keys } from "../lib/selectors.mjs"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  gridRows,
  showMainAgain,
  terminalLog,
  terminalsBuilt,
} from "../lib/stress-shared/desktop.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "terminals",
  default: 1,
  what: "terminals opened with ⌘J in the channel in front: a real shell in the pane that runs what is typed, listed in the session list and by the gateway, its details naming its folder, ended by its pane's ×",
  shuffled: 530,
}

export default async function terminalStep(run, step, failures) {
  if (!(await terminalsBuilt(run, failures))) return
  await run.exclusive(async () => {
    const page = run.page
    const word = `stress-terminal-r${step.index}-s${run.knobs.seed}`
    const listed = await run.client.terminals.list()
    // The main chat in front, so ⌘J opens in its (default) channel and not
    // in one an earlier step left in front.
    await showMainAgain(run, failures)
    const warned = []
    const onConsole = (message) => {
      if (/terminal/i.test(message.text())) warned.push(message.text())
    }
    page.on("console", onConsole)
    // ⌘J opens a shell in the channel in front, in the focused pane.
    await page.keyboard.press(keys.newTerminal)
    const pane = page.locator(`.workspace-terminal-pane${css.focusedPane}`)
    const grid = pane.locator('[data-slot="terminal-grid"]')
    const shown = await grid.waitFor({ timeout: 15_000 }).then(
      () => true,
      () => false,
    )
    page.off("console", onConsole)
    if (!shown) {
      failures.push(
        `⌘J showed no terminal in the focused pane${warned.length ? `: ${warned.join(" | ")}` : ""}; the gateway said ${JSON.stringify(terminalLog(run))}`,
      )
      return
    }
    const opened = await waitFor(async () => {
      const now = await run.client.terminals.list()
      return now.find(
        (each) =>
          each.kind === "shell" &&
          !listed.some((old) => old.terminalId === each.terminalId),
      )
    }, 10_000)
    if (!opened) {
      failures.push("the gateway does not list the terminal ⌘J opened")
      return
    }
    // The pane sizes the terminal before anyone clicks it: a narrower
    // window reflows the shell to the pane, never shrinks its text.
    await reflowsToItsPane(page, grid, failures)
    // A real shell: what is typed runs, and its output is a row of its own.
    await grid.click()
    await page.keyboard.type(`echo ${word}`)
    await page.keyboard.press(keys.enter)
    const ran = await waitFor(
      async () => (await gridRows(grid)).some((row) => row.trim() === word),
      15_000,
    )
    if (!ran)
      failures.push(
        `the terminal never printed ${word}: ${JSON.stringify((await gridRows(grid)).filter((row) => row.trim()).slice(-4))}`,
      )
    if (run.evidence)
      await page.screenshot({
        path: join(run.evidence, `terminal-${run.engine}-${step.index}.png`),
      })
    // Listed in the channel's session list, with no path on the row.
    const row = page.locator(`[data-terminal-row="${opened.terminalId}"]`)
    if (
      !(await row.waitFor({ timeout: 5_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("the session list has no row for the terminal")
    else if ((await row.innerText()).includes(opened.folder))
      failures.push("the terminal's session row shows its folder")
    // Switching: a second ⌘J shell takes the pane; the first one's row
    // brings it back, its own output showing without a click in the pane.
    if (!(await switchesBack(run, grid, row, listed, opened, word)))
      failures.push(
        `the first terminal's row did not show its own output in the pane: ${JSON.stringify((await gridRows(grid)).filter((each) => each.trim()).slice(-3))}`,
      )
    // The details popover names its folder and shell.
    await pane.getByRole("button", { name: "Terminal Details" }).click()
    const details = page.locator(".workspace-terminal-details")
    const said = await details.waitFor({ timeout: 5_000 }).then(
      () => details.innerText(),
      () => "",
    )
    for (const part of ["Runs on", opened.folder, opened.shell])
      if (!said.includes(part)) failures.push(`the terminal's details do not say ${part}`)
    await page.keyboard.press(keys.escape)
    // Renamed from its row: the gateway keeps the name and the row and the
    // pane's title show it.
    const name = `stress shell ${step.index}`
    await row.hover()
    // The row's buttons are hover chrome, hidden from the accessibility tree.
    await row.locator(`button[aria-label="Rename ${opened.title}"]`).click()
    const field = row.getByRole("textbox", { name: "Terminal name" })
    await field.fill(name)
    await field.press(keys.enter)
    const renamed = await waitFor(async () => {
      const now = await run.client.terminals.list()
      return now.find((each) => each.terminalId === opened.terminalId)?.title === name
    }, 5_000)
    if (!renamed) failures.push("the gateway did not keep the terminal's new name")
    else if (
      !(await waitFor(
        async () =>
          (await row.innerText()).includes(name) &&
          (await pane.locator(".workspace-pane-title").innerText()) === name,
        5_000,
      ))
    )
      failures.push("the terminal's row or pane does not show its new name")
    await opensBeside(run, opened, name, listed, failures)
    // The pane's × ends it: the gateway lists it no more, nor does the window.
    await pane.getByRole("button", { name: "End Terminal" }).click()
    const ended = await waitFor(async () => {
      const now = await run.client.terminals.list()
      return !now.some((each) => each.terminalId === opened.terminalId)
    }, 10_000)
    if (!ended) failures.push("the terminal is still listed after its pane's × ended it")
    if (
      !(await row.waitFor({ state: "detached", timeout: 5_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("the session list still shows the ended terminal")
    await showMainAgain(run, failures)
  })
}

/**
 * The turn sent as `text`, once it ends, checked: `text` is in the
 * conversation exactly once, and its turn ended `status`. A turn stopped
 * behind a failure is followed to the turn that carries it on. `seen` are the
 * turns from before the send, left out of what a failure lists.
 */
/**
 * Whether the gateway was built with terminals; a failure naming how to
 * build it when not (`scripts/terminal/ghostty.sh`).
 */
/**
 * ⌘\ offers terminals: the open one by its name, under the terminal glyph,
 * chats under their agent's tile, and a new terminal, which opens beside.
 * The new one is ended from its own pane, leaving `opened`'s in front.
 */
async function opensBeside(run, opened, name, listed, failures) {
  const page = run.page
  await page
    .locator(`.workspace-terminal-pane${css.focusedPane} .workspace-pane-title`)
    .click()
  const panes = await page.locator(css.pane).count()
  await page.keyboard.press(keys.openBeside)
  const dialog = page.getByRole("dialog", { name: "Open beside" })
  if (
    !(await dialog.waitFor({ timeout: 5_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("⌘\\ beside a terminal opened no Open beside picker")
    return
  }
  const terminalRow = dialog.getByRole("option", { name: new RegExp(`^${name}`) })
  if (!(await terminalRow.count()))
    failures.push(`the Open beside picker does not offer the terminal "${name}"`)
  else if (!(await terminalRow.locator("svg").count()))
    failures.push("the Open beside picker's terminal row has no icon")
  if (!(await dialog.locator('[role="option"] .workspace-agent-tile').count()))
    failures.push("the Open beside picker shows no agent tile on its chats")
  const fresh = dialog.getByRole("option", { name: /^New terminal in #/ })
  if (!(await fresh.count())) {
    failures.push("the Open beside picker offers no New terminal")
    await page.keyboard.press(keys.escape)
    return
  }
  await fresh.click()
  const made = await waitFor(async () => {
    const now = await run.client.terminals.list()
    return now.find(
      (each) =>
        each.kind === "shell" &&
        each.terminalId !== opened.terminalId &&
        !listed.some((old) => old.terminalId === each.terminalId),
    )
  }, 10_000)
  if (!made) {
    failures.push("New terminal in the Open beside picker opened no terminal")
    return
  }
  if (
    !(await waitFor(
      async () => (await page.locator(css.pane).count()) === panes + 1,
      5_000,
    ))
  )
    failures.push("New terminal in the Open beside picker did not open a pane beside")
  const beside = page.locator(`.workspace-terminal-pane${css.focusedPane}`)
  if ((await beside.locator(".workspace-pane-title").innerText()) === name)
    failures.push("the new terminal did not take the focus beside")
  await beside.getByRole("button", { name: "End Terminal" }).click()
  if (
    !(await waitFor(async () => (await page.locator(css.pane).count()) === panes, 5_000))
  )
    failures.push("ending the terminal opened beside left its pane")
}

/**
 * Whether the terminal in `grid` reflows to its pane: with the window made
 * narrower, the grid draws at full size (no scale) and holds fewer columns,
 * which only a resize of the terminal itself gives. A pane that never took
 * the terminal's size scales it down instead.
 */
async function reflowsToItsPane(page, grid, failures) {
  const look = () =>
    grid.evaluate((element) => ({
      width: element.getBoundingClientRect().width,
      scaled: getComputedStyle(element).transform !== "none",
    }))
  const settled = await waitFor(
    async () => (await look()).width > 0 && !(await look()).scaled,
    5_000,
  )
  if (!settled) {
    failures.push("the terminal opened scaled down: its pane never took its size")
    return
  }
  const before = await look()
  const size = page.viewportSize()
  if (!size) return
  await page.setViewportSize({ width: size.width - 320, height: size.height })
  try {
    const reflowed = await waitFor(async () => {
      const now = await look()
      return !now.scaled && now.width < before.width - 100 ? now : null
    }, 5_000)
    if (!reflowed)
      failures.push(
        `a narrower window did not reflow the terminal (${JSON.stringify({ before, after: await look() })})`,
      )
  } finally {
    await page.setViewportSize(size)
  }
}

/**
 * Opens a second shell with ⌘J (it takes the focused pane), then clicks the
 * first terminal's row: the pane shows the first terminal again, `word` and
 * all, with no click inside it. The second shell is ended through the
 * gateway after. Whether the pane came back.
 */
async function switchesBack(run, grid, row, listed, opened, word) {
  const page = run.page
  await page.keyboard.press(keys.newTerminal)
  const second = await waitFor(async () => {
    const now = await run.client.terminals.list()
    return now.find(
      (each) =>
        each.kind === "shell" &&
        each.terminalId !== opened.terminalId &&
        !listed.some((old) => old.terminalId === each.terminalId),
    )
  }, 10_000)
  const away = await waitFor(
    async () => !(await gridRows(grid)).some((each) => each.trim() === word),
    10_000,
  )
  await row.click()
  const back = await waitFor(
    async () => (await gridRows(grid)).some((each) => each.trim() === word),
    10_000,
  )
  if (second) await run.client.terminals.close(second.terminalId).catch(() => {})
  return Boolean(second && away && back)
}

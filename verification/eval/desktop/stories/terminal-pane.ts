import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"

async function gridRows(grid: Locator): Promise<readonly string[]> {
  if ((await grid.count()) === 0) return []
  return grid
    .locator('[data-slot="terminal-row"]')
    .evaluateAll((rows) => rows.map((row) => row.textContent ?? ""))
}

export default story(
  {
    rule: "TERM-001",
    scenario: "terminal-pane-shell-reflow-switch-details-rename-beside-and-end",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const openedWindow = await people.owner.window("chromium")
    const page = openedWindow.page

    await createChatInWindow(
      page,
      client,
      agent,
      "open chat for terminal pane check",
      "terminal pane check ready",
      abort,
    )

    const listed = (await client.calls.window.listTerminals()).terminals
    const word = "eval-terminal-shell-output"

    await page.keyboard.press("ControlOrMeta+KeyJ")
    const pane = page.locator(`.workspace-terminal-pane${FOCUSED_PANE}`)
    const grid = pane.locator('[data-slot="terminal-grid"]')
    await waitFor(
      () => grid.count(),
      (count) => count > 0,
      abort,
      "ControlOrMeta+KeyJ to open a terminal pane",
    )

    const opened = await waitFor(
      async () =>
        (await client.calls.window.listTerminals()).terminals.find(
          (each) =>
            each.kind === "shell" &&
            !listed.some((old) => old.terminalId === each.terminalId),
        ),
      (terminal) => terminal !== undefined,
      abort,
      "gateway to list the opened shell terminal",
    )
    assert.ok(opened, "gateway listed opened shell terminal")

    const readGridMetrics = async () => {
      if ((await grid.count()) === 0) return null
      return grid.evaluate((element) => ({
        width: element.getBoundingClientRect().width,
        scaled: getComputedStyle(element).transform !== "none",
      }))
    }

    const beforeMetrics = await waitFor(
      readGridMetrics,
      (metrics) => metrics !== null && metrics.width > 0 && !metrics.scaled,
      abort,
      "terminal grid to settle unscaled",
    )
    assert.ok(beforeMetrics, "terminal opened at unscaled width")

    const viewport = page.viewportSize()
    assert.ok(viewport, "page has a viewport size")
    await page.setViewportSize({ width: viewport.width - 320, height: viewport.height })
    try {
      await waitFor(
        readGridMetrics,
        (metrics) =>
          metrics !== null &&
          !metrics.scaled &&
          metrics.width < beforeMetrics.width - 100,
        abort,
        "narrower window to reflow terminal without scaling",
      )
    } finally {
      await page.setViewportSize(viewport)
    }

    await grid.click()
    await page.keyboard.type(`echo ${word}`)
    await page.keyboard.press("Enter")
    await waitFor(
      () => gridRows(grid),
      (rows) => rows.some((row) => row.trim() === word),
      abort,
      `terminal shell to print ${word}`,
    )

    const row = page.locator(`[data-terminal-row="${opened.terminalId}"]`)
    await waitFor(
      () => row.count(),
      (count) => count === 1,
      abort,
      "session list to show a row for the terminal",
    )
    assert.ok(
      !(await row.innerText()).includes(opened.folder),
      "terminal session row does not display its folder path",
    )

    await page.keyboard.press("ControlOrMeta+KeyJ")
    const second = await waitFor(
      async () =>
        (await client.calls.window.listTerminals()).terminals.find(
          (each) =>
            each.kind === "shell" &&
            each.terminalId !== opened.terminalId &&
            !listed.some((old) => old.terminalId === each.terminalId),
        ),
      (terminal) => terminal !== undefined,
      abort,
      "second shell terminal to open",
    )
    assert.ok(second, "second shell terminal opened")
    await waitFor(
      () => gridRows(grid),
      (rows) => !rows.some((each) => each.trim() === word),
      abort,
      "second shell to replace first shell output in focused pane",
    )
    await row.click()
    await waitFor(
      () => gridRows(grid),
      (rows) => rows.some((each) => each.trim() === word),
      abort,
      "clicking first terminal row to restore its output",
    )
    await client.calls.window
      .closeTerminal({ terminalId: second.terminalId })
      .catch(() => undefined)

    await pane.getByRole("button", { name: "Terminal Details" }).click()
    const details = page.locator(".workspace-terminal-details")
    await waitFor(
      () => details.count(),
      (count) => count > 0,
      abort,
      "Terminal Details popover to open",
    )
    const detailsText = await details.innerText()
    for (const part of ["Runs on", opened.folder, opened.shell]) {
      assert.ok(detailsText.includes(part), `terminal details includes ${part}`)
    }
    await page.keyboard.press("Escape")

    const newName = "eval shell renamed"
    await row.hover()
    await row.locator(`button[aria-label="Rename ${opened.title}"]`).click()
    const renameField = row.getByRole("textbox", { name: "Terminal name" })
    await renameField.fill(newName)
    await renameField.press("Enter")
    await waitFor(
      async () =>
        (await client.calls.window.listTerminals()).terminals.find(
          (each) => each.terminalId === opened.terminalId,
        )?.title,
      (title) => title === newName,
      abort,
      "gateway to persist terminal rename",
    )
    await waitFor(
      async () => {
        if ((await row.count()) === 0) return false
        const titleLocator = pane.locator(".workspace-pane-title")
        if ((await titleLocator.count()) === 0) return false
        return (
          (await row.innerText()).includes(newName) &&
          (await titleLocator.innerText()) === newName
        )
      },
      (matched) => matched,
      abort,
      "terminal row and pane title to show renamed title",
    )

    await pane.locator(".workspace-pane-title").click()
    const panesBefore = await page.locator(PANE).count()
    await page.keyboard.press("ControlOrMeta+Backslash")
    const dialog = page.getByRole("dialog", { name: "Open beside" })
    await waitFor(
      () => dialog.count(),
      (count) => count > 0,
      abort,
      "ControlOrMeta+Backslash to open Open beside dialog",
    )
    const terminalOption = dialog.getByRole("option", { name: new RegExp(`^${newName}`) })
    assert.ok(
      (await terminalOption.count()) > 0,
      "Open beside lists the renamed terminal",
    )
    assert.ok(
      (await terminalOption.locator("svg").count()) > 0,
      "Open beside terminal option has an icon",
    )
    assert.ok(
      (await dialog
        .getByRole("option")
        .filter({ hasNotText: newName })
        .filter({ hasNotText: /^New terminal/ })
        .locator(".app-face[data-agent]")
        .count()) > 0,
      "Open beside chat options show agent tiles",
    )
    const freshOption = dialog.getByRole("option", { name: /^New terminal in / })
    assert.ok((await freshOption.count()) > 0, "Open beside offers New terminal")
    await freshOption.click()

    await waitFor(
      async () =>
        (await client.calls.window.listTerminals()).terminals.some(
          (each) =>
            each.kind === "shell" &&
            each.terminalId !== opened.terminalId &&
            !listed.some((old) => old.terminalId === each.terminalId),
        ),
      (created) => created,
      abort,
      "New terminal in Open beside to create a shell",
    )
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === panesBefore + 1,
      abort,
      "New terminal in Open beside to add a pane",
    )
    const besidePane = page.locator(`.workspace-terminal-pane${FOCUSED_PANE}`)
    assert.notEqual(
      await besidePane.locator(".workspace-pane-title").innerText(),
      newName,
      "new terminal beside takes focus",
    )
    await besidePane.getByRole("button", { name: "End Terminal" }).click()
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === panesBefore,
      abort,
      "ending terminal beside to close its pane",
    )

    await pane.getByRole("button", { name: "End Terminal" }).click()
    await waitFor(
      async () =>
        (await client.calls.window.listTerminals()).terminals.some(
          (each) => each.terminalId === opened.terminalId,
        ),
      (present) => !present,
      abort,
      "gateway to remove ended terminal",
    )
    await waitFor(
      () => row.count(),
      (count) => count === 0,
      abort,
      "session list to remove ended terminal row",
    )

    assert.deepEqual(openedWindow.errors(), [])
  },
)

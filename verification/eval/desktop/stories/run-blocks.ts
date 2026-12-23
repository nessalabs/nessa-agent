import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const PANE = "[data-pane-key]"
const RUN_COMMAND = "echo stress-run-$((6 * 7))"
const RUN_PRINTS = "stress-run-42"
const RUN_FENCES = [
  "```bash",
  RUN_COMMAND,
  "```",
  "",
  "```console",
  "$ sleep 30",
  "(it waits)",
  "```",
].join("\n")

async function gridRows(grid: Locator): Promise<readonly string[]> {
  if ((await grid.count()) === 0) return []
  return grid
    .locator('[data-slot="terminal-row"]')
    .evaluateAll((rows) => rows.map((row) => row.textContent ?? ""))
}

export default story(
  {
    rule: "RUNBLK-001",
    scenario: "run-shell-and-console-fences-inline-stop-and-beside",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const page = opened.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for run blocks check",
      "run blocks check ready",
      abort,
    )

    const beforeView = await client.calls.sessions.get({ conversationId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    const marker = "runnable shell and console blocks"
    await agent.queueTurn({
      steps: [
        { do: "text", chunks: [`Runnable: ${marker}\n\n${RUN_FENCES}\n`] },
        { do: "end" },
      ],
    })
    await page.getByRole("textbox", { name: "Message" }).first().fill(marker)
    await page.getByRole("button", { name: "Send" }).first().click()
    await waitFor(
      () => client.calls.sessions.get({ conversationId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "run-block reply to settle",
    )

    const message = page
      .locator('.workspace-message[data-role="agent"]')
      .filter({ hasText: `Runnable: ${marker}` })
    const blocks = message.locator("[data-run-block]")
    await waitFor(
      () => blocks.count(),
      (count) => count === 2,
      abort,
      "reply to draw 2 Run blocks",
    )

    const prints = blocks.nth(0)
    const waits = blocks.nth(1)

    await prints.locator("[data-run-button]").click()
    const first = await waitFor(
      async () => ({
        state:
          (await prints.count()) > 0 ? await prints.getAttribute("data-run-state") : null,
        refused: await prints.locator(".workspace-run-failure").allInnerTexts(),
      }),
      ({ state, refused }) => state === "exited" || refused.length > 0,
      abort,
      "first Run block to exit",
    )
    assert.deepEqual(first.refused, [], "the first Run was not refused")

    const grid = prints.locator('[data-slot="terminal-grid"]')
    await waitFor(
      () => gridRows(grid),
      (rows) => rows.some((row) => row.trim() === RUN_PRINTS),
      abort,
      `Run output to print ${RUN_PRINTS}`,
    )

    await grid.hover()
    await page.mouse.wheel(0, -400)
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    )
    assert.equal(
      await prints.locator('[data-slot="terminal-scrolled"]').count(),
      0,
      "scrolling the chat over Run output does not scroll terminal history",
    )

    const rows = await gridRows(grid)
    const printedAt = rows.findIndex((row) => row.trim() === RUN_PRINTS)
    const above = rows.slice(0, Math.max(printedAt, 0)).join("").trimEnd()
    assert.ok(
      printedAt >= 0 &&
        above.endsWith(RUN_COMMAND) &&
        above.slice(0, -RUN_COMMAND.length).trim().length > 0,
      `Run output shows prompt and command above ${RUN_PRINTS}`,
    )

    const status = prints.locator("[data-run-exit]")
    assert.ok((await status.count()) > 0, "finished Run shows exit status")
    assert.match(await status.innerText(), /^exit 0 · \d/)

    const runs = (await client.calls.window.listTerminals()).terminals.filter(
      (each) => each.kind === "run" && each.conversationId === chatId,
    )
    assert.ok(
      runs.some((each) => each.state === "exited" && each.exitStatus === 0),
      "gateway lists finished run as exited 0",
    )
    assert.ok(
      (await prints.locator("[data-run-button]").innerText()).includes("Run again"),
      "finished Run offers Run again",
    )

    const output = prints.locator("[data-run-output]")
    const fold = prints.locator("[data-run-fold]")
    assert.equal(await output.count(), 1, "watched Run stays open after exit")
    await waitFor(
      async () => {
        if ((await output.count()) === 0 || (await grid.count()) === 0) return false
        const [box, gridBox] = await Promise.all([
          output.boundingBox(),
          grid.boundingBox(),
        ])
        return Boolean(box && gridBox && box.height < gridBox.height)
      },
      (fitted) => fitted,
      abort,
      "ended Run box to fit its printed rows",
    )

    await fold.click()
    await waitFor(
      () => output.count(),
      (count) => count === 0,
      abort,
      "Run bar chevron to fold output",
    )
    assert.equal(await fold.getAttribute("aria-expanded"), "false")
    await fold.click()
    await waitFor(
      () => output.count(),
      (count) => count === 1,
      abort,
      "Run bar chevron to unfold output",
    )

    await waits.locator("[data-run-button]").click()
    await waitFor(
      async () =>
        (await waits.count()) > 0 ? waits.getAttribute("data-run-state") : null,
      (state) => state === "running",
      abort,
      "console fence Run to start",
    )
    await waits.getByRole("button", { name: "Stop" }).click()
    await waitFor(
      async () =>
        (await waits.count()) > 0 ? waits.getAttribute("data-run-state") : null,
      (state) => state === "exited",
      abort,
      "Stop to end console fence Run",
    )
    const stoppedExit = await waits
      .locator("[data-run-exit]")
      .getAttribute("data-run-exit")
    assert.notEqual(stoppedExit, "0", "stopped run does not report exit 0")

    const panesBefore = await page.locator(PANE).count()
    const terminalPane = page.locator(".workspace-terminal-pane")
    const openBesideAndClose = async (block: Locator, run: string, after: string) => {
      await block.getByRole("button", { name: "Open Beside" }).click()
      await waitFor(
        () => terminalPane.count(),
        (count) => count > 0,
        abort,
        `Open Beside to open a terminal pane for ${run}`,
      )
      assert.equal(
        await page.locator(PANE).count(),
        panesBefore + 1,
        `Open Beside adds a pane beside the chat for ${run}`,
      )
      assert.equal(
        await block.locator("[data-run-output]").count(),
        0,
        `${run} hides inline output while shown in a pane`,
      )
      await terminalPane
        .first()
        .getByRole("button", { name: /^(Close|End Terminal)$/ })
        .click()
      await waitFor(
        async () => ({
          panes: await terminalPane.count(),
          state: await block.getAttribute("data-run-state"),
        }),
        ({ panes, state }) => panes === 0 && state === after,
        abort,
        `closing the pane to leave ${run} ${after}`,
      )
    }

    await openBesideAndClose(prints, "an ended Run", "idle")

    await waits.locator("[data-run-button]").click()
    await waitFor(
      async () =>
        (await client.calls.window.listTerminals()).terminals.filter(
          (each) => each.kind === "run" && each.conversationId === chatId,
        ).length,
      (count) => count === runs.length + 1,
      abort,
      "Run again to start a new run",
    )
    await waitFor(
      () => waits.getAttribute("data-run-state"),
      (state) => state === "running",
      abort,
      "the window to show the new run",
    )
    await openBesideAndClose(waits, "a running Run", "exited")

    for (const each of (await client.calls.window.listTerminals()).terminals) {
      if (each.kind === "run" && each.conversationId === chatId) {
        await client.calls.window
          .closeTerminal({ terminalId: each.terminalId })
          .catch(() => undefined)
      }
    }

    assert.deepEqual(opened.errors(), [])
  },
)

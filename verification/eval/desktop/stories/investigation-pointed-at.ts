import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { LABELS, openInvestigation } from "../investigation.ts"

export default story(
  {
    rule: "INVESTIGATE-009",
    scenario: "pointing-at-a-run-moves-nothing",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (parts) => {
    const { abort } = parts
    const { window, page } = await openInvestigation(parts)
    const cells = page.locator(".investigation-cells .investigation-cell")
    const places = () =>
      cells.evaluateAll((all) =>
        all.map((cell) => {
          const { x, y, width, height } = cell.getBoundingClientRect()
          return [x, y, width, height].join(" ")
        }),
      )
    const says = (label: string | undefined, what: string) =>
      waitFor(
        () =>
          page
            .locator(".desktop-tooltip:not([hidden])")
            .textContent()
            .catch(() => null),
        (words) => words === label,
        abort,
        what,
      )
    const before = await places()
    assert.equal(before.length, LABELS.length)
    for (const [run, label] of LABELS.entries()) {
      await cells.nth(run).hover()
      await says(label, `the words of run ${run + 1} to float over the page`)
      assert.deepEqual(await places(), before, `run ${run + 1} moved the page`)
    }

    await page.mouse.move(0, 0)
    await page.getByRole("button", { name: "The list stays empty." }).focus()
    await page.keyboard.press("Shift+Tab")
    await says(LABELS.at(-1), "the keyboard to reach the newest run")
    await page.keyboard.press("ArrowLeft")
    await says(LABELS.at(-2), "the arrow key to reach the run before it")

    assert.deepEqual(window.errors(), [])
  },
)

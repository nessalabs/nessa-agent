import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn, openArtifactInWindow } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const REPORT = [
  "# Report",
  "",
  "## Sources",
  "",
  "| Source | What it gave us |",
  "| --- | --- |",
  "| adr.github.io | The modern umbrella definition of an architectural decision and a decision log. |",
  "| Oxide RFD | A full lifecycle model built on git branches and pull requests. |",
  "",
].join("\n")

const SHOTS = process.env.NESSA_EVAL_SHOTS

/** The table's width beside the room its page gives it, and its first column's share. */
async function measure(artifact: Locator) {
  return artifact.evaluate((root) => {
    const table = root.querySelector("table") as HTMLElement
    const page = table.parentElement as HTMLElement
    const [first, second] = Array.from(
      (table as HTMLTableElement).rows[0]!.cells,
      (cell) => cell.getBoundingClientRect().width,
    )
    return {
      table: table.getBoundingClientRect().width,
      page: page.clientWidth,
      share: first! / (first! + second!),
    }
  })
}

async function choose(page: Page, artifact: Locator, width: "Standard" | "Wide") {
  await artifact.getByRole("button", { name: "More" }).first().click()
  await page.getByRole("menuitemradio", { name: width }).click()
  await page.keyboard.press("Escape")
}

export default story(
  {
    rule: "ARTIFACT-016",
    scenario: "tables-fill-the-page-width",
    needs: ["world.local", "world.window.chromium", "agent.mock", "artifact.window"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the report",
      [writeFile("outputs/report.md", REPORT), publish("outputs/report.md")],
      "published",
      abort,
    )
    const window = await people.owner.window("chromium")
    const page = window.page
    await page.setViewportSize({ width: 1600, height: 900 })
    await openArtifactInWindow(page, chat, "report.md", abort)
    const artifact = page.locator("[data-artifact-view]")
    await waitFor(() => artifact.locator("table").count(), (n) => n > 0, abort, "the table")

    // A column resized on the standard page, as a person drags its border.
    await artifact.locator('[data-artifact-action="edit"]').click()
    await artifact.locator("td").first().hover()
    const handle = artifact.locator(".nessa-document-table-resize")
    await handle.waitFor()
    const box = (await handle.boundingBox())!
    await page.mouse.move(box.x + box.width / 2, box.y + 10)
    await page.mouse.down()
    await page.mouse.move(box.x + box.width / 2 + 60, box.y + 10, { steps: 6 })
    await page.mouse.up()
    const standard = await measure(artifact)
    assert.ok(Math.abs(standard.table - standard.page) < 2, JSON.stringify(standard))

    await choose(page, artifact, "Wide")
    await waitFor(
      () => measure(artifact),
      (wide) => wide.page > standard.page + 100,
      abort,
      "the page to widen",
    )
    const wide = await measure(artifact)
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/wide-table.png` })
    assert.ok(Math.abs(wide.table - wide.page) < 2, `the table fills the wide page: ${JSON.stringify(wide)}`)
    assert.ok(Math.abs(wide.share - standard.share) < 0.01, "the resized column keeps its share")

    await choose(page, artifact, "Standard")
    await waitFor(
      () => measure(artifact),
      (back) => back.page < wide.page - 100,
      abort,
      "the page to narrow",
    )
    const back = await measure(artifact)
    assert.ok(Math.abs(back.table - back.page) < 2, `the table fits the standard page again: ${JSON.stringify(back)}`)
    assert.deepEqual(window.errors(), [])
  },
)

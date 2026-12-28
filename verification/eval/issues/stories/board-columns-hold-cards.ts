import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import {
  WITH_WINDOW,
  card,
  openProjectTasks,
  ownerWindow,
  showBoard,
} from "../window/issues-view.ts"
import { type Seeded, seedIssue } from "../window/seed.ts"

const SEEDED: readonly (readonly [string, Seeded])[] = [
  ["Card todo one", "todo"],
  ["Card todo two", "todo"],
  ["Card parked", "backlog"],
  ["Card finished", "done"],
  ["Card worked", "working"],
]

export default story(
  {
    rule: "IBOARD-002",
    scenario: "board-columns-hold-their-cards",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, secondProject)
    await asApp(people, async (client) => {
      for (const [title, status] of SEEDED)
        await seedIssue(client, title, status, projectId)
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProjectTasks(page)
    await showBoard(page)
    for (const [title] of SEEDED) await card(page, title).waitFor({ timeout: 15_000 })
    const columns = await page.locator(".issues-column").evaluateAll((each) =>
      each.map((column) => ({
        status: column.getAttribute("data-status"),
        count: column.querySelector(".issues-column-count")?.textContent ?? null,
        cards: Array.from(column.querySelectorAll(".issue-card")).map((one) =>
          (one.getAttribute("aria-label") ?? "").replace(/^#\d+ /, ""),
        ),
      })),
    )
    for (const column of columns) {
      const want = SEEDED.filter(([, status]) => status === column.status).map(
        ([title]) => title,
      )
      assert.deepEqual(
        [...column.cards].sort(),
        [...want].sort(),
        `the ${column.status} column holds ${JSON.stringify(column.cards)}`,
      )
      assert.equal(
        column.count,
        String(want.length),
        `${column.status} counts ${column.count}`,
      )
    }
    assert.deepEqual(
      columns.map((column) => column.status),
      ["backlog", "todo", "working", "review", "done"],
      "the board shows every status side by side",
    )
    assert.equal(
      await page.getByRole("tablist", { name: "Which tasks" }).count(),
      0,
      "the board has no tabs",
    )
    assert.deepEqual(window.errors(), [])
  },
)

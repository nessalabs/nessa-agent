import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"
import { type Seeded, seedIssue } from "../window/seed.ts"

const SEEDED: readonly (readonly [string, Seeded])[] = [
  ["Todo one", "todo"],
  ["Todo two", "todo"],
  ["Parked one", "backlog"],
  ["Finished one", "done"],
  ["Dropped one", "canceled"],
  ["Being worked", "working"],
]

export default story(
  {
    rule: "IBOARD-002",
    scenario: "list-groups-issues-by-status",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    await asApp(people, async (client) => {
      for (const [title, status] of SEEDED) await seedIssue(client, title, status)
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await page.getByRole("tab", { name: /^All/ }).click()
    for (const [title] of SEEDED) await row(page, title).waitFor({ timeout: 15_000 })
    const groups = await page
      .locator(".issues-list-group, .issues-list-row")
      .evaluateAll((each) => {
        const found: {
          status: string | null
          count: string | null
          rows: (string | null)[]
        }[] = []
        for (const one of each) {
          if (one.classList.contains("issues-list-group"))
            found.push({
              status: one.getAttribute("data-group"),
              count: one.querySelector(".issues-count")?.textContent ?? null,
              rows: [],
            })
          else
            found
              .at(-1)
              ?.rows.push(
                one.querySelector(".issues-column-ring")?.getAttribute("data-status") ??
                  null,
              )
        }
        return found
      })
    for (const group of groups)
      assert.ok(
        group.rows.length > 0 && group.rows.every((status) => status === group.status),
        `the ${group.status} group holds ${JSON.stringify(group.rows)}`,
      )
    for (const [, status] of SEEDED) {
      const group = groups.find((each) => each.status === status)
      const want = SEEDED.filter(([, each]) => each === status).length
      assert.equal(
        group?.rows.length,
        want,
        `${status} groups ${group?.rows.length} rows`,
      )
      assert.equal(group?.count, String(want), `${status} heading counts ${group?.count}`)
    }
    const tabs = await page.locator(".issues-tab").allInnerTexts()
    assert.match(tabs.find((each) => each.startsWith("All")) ?? "", /All\s*6\b/)
    assert.deepEqual(window.errors(), [])
  },
)

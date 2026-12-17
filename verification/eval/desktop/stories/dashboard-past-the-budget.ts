import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const NAME = "spread.dashboard.json"
const PUBLISHED_PATH = `outputs/${NAME}`
const SAMPLE = JSON.parse(
  readFileSync(
    new URL(
      "../../../../src/desktop/workspace/adapters/in-memory/sample-issues.dashboard.json",
      import.meta.url,
    ),
    "utf8",
  ),
)
const DASHBOARD = JSON.stringify({
  ...SAMPLE,
  title: "Issues since the year 1",
  summary: "Opened per week since the year 1: {allTime}.",
  sources: [
    ...SAMPLE.sources,
    {
      id: "spread",
      name: "Two far-apart issues",
      file: "spread.json",
      rows: [{ created: "0001-01-01" }, { created: "9999-12-31" }],
    },
  ],
  metrics: [
    ...SAMPLE.metrics,
    {
      id: "allTime",
      label: "Opened per week, all time",
      description: "Every week from the first issue to the last.",
      source: "spread",
      formula: { perWeek: { field: "created" } },
    },
  ],
  blocks: [{ kind: "trend", metric: "allTime" }, ...SAMPLE.blocks],
})

export default story(
  {
    rule: "DASHBOARD-007",
    scenario: "dashboard-past-the-budget-explains-its-dash",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    await createChatInWindow(
      page,
      client,
      agent,
      "open chat for dashboard budget check",
      "dashboard budget check ready",
      abort,
    )

    await agent.queueTurn({
      steps: [
        { do: "write", path: PUBLISHED_PATH, text: DASHBOARD },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: PUBLISHED_PATH },
          },
        },
        { do: "text", chunks: ["dashboard published"] },
        { do: "end" },
      ],
    })
    await page
      .getByRole("textbox", { name: "Message" })
      .first()
      .fill("publish the dashboard")
    await page.getByRole("button", { name: "Send" }).first().click()

    const chip = page.locator(`[data-artifact-chip="${NAME}"]`)
    await waitFor(
      () => chip.getAttribute("data-artifact-kind").catch(() => null),
      (kind) => kind === "dashboard",
      abort,
      "the published dashboard to show as a dashboard card",
    )
    await chip.click()

    const closed = page.locator("[data-dashboard] [data-traced='closed']").first()
    await waitFor(
      () => closed.textContent().catch(() => null),
      (text) => text === "47",
      abort,
      "the rest of the dashboard to still work out 47 closed issues",
    )

    const dash = page.locator(".dashboard-summary [data-traced='allTime']")
    await waitFor(
      () => dash.textContent().catch(() => null),
      (text) => text === "–",
      abort,
      "the trend past the week budget to show a dash in the summary",
    )
    await dash.click()

    const trace = page.locator("[data-dashboard-trace]")
    await waitFor(
      () => trace.textContent().catch(() => ""),
      (text) =>
        /allTime spans [\d,]+ weeks, more than the 1,000 a trend can show/.test(
          text ?? "",
        ) && (text ?? "").includes("spread.json"),
      abort,
      "the dash to open a trace that says the trend spans too many weeks",
    )
    assert.deepEqual(window.errors(), [])
  },
)

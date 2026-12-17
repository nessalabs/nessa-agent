import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const NAME = "issues.dashboard.json"
const PUBLISHED_PATH = `outputs/${NAME}`
const DASHBOARD = readFileSync(
  new URL(
    "../../../../src/desktop/workspace/adapters/in-memory/sample-issues.dashboard.json",
    import.meta.url,
  ),
  "utf8",
)

export default story(
  {
    rule: "DASHBOARD-004",
    scenario: "published-dashboard-traces-a-number",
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
      "open chat for dashboard trace check",
      "dashboard trace check ready",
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
      "the dashboard to show 47 closed issues worked out from its rows",
    )
    await closed.click()

    const trace = page.locator("[data-dashboard-trace]")
    await waitFor(
      () => trace.textContent().catch(() => ""),
      (text) =>
        (text ?? "").includes('is(issue.state, "closed")') &&
        (text ?? "").includes("issues.json") &&
        (text ?? "").includes("Rows used"),
      abort,
      "the trace to show the formula, the source file and the rows behind 47",
    )

    await trace.getByRole("button", { name: "Show full size" }).click()
    const dashboard = page.locator("[data-dashboard]")
    await waitFor(
      () => dashboard.getAttribute("data-trace-full"),
      (full) => full !== null,
      abort,
      "the trace to fill the dashboard",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      async () => [await dashboard.getAttribute("data-trace-full"), await trace.count()],
      ([full, count]) => full === null && count === 1,
      abort,
      "Escape to put the trace back beside the dashboard",
    )
    await page.keyboard.press("Escape")
    await waitFor(
      () => trace.count(),
      (count) => count === 0,
      abort,
      "a second Escape to close the trace",
    )
    assert.deepEqual(window.errors(), [])
  },
)

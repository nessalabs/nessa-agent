import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PAGE = [
  "<!doctype html><html><body>",
  "<h1>Report</h1>",
  '<a href="https://example.com/">out</a>',
  "<script>fetch('https://example.com/').then(() => document.title = 'reached', () => document.title = 'blocked')</script>",
  "</body></html>",
].join("")

export default story(
  {
    rule: "ARTIFACT-013",
    scenario: "html-page-sandboxed",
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
      [writeFile("outputs/report.html", PAGE), publish("outputs/report.html")],
      "published",
      abort,
    )
    const window = await people.owner.window("chromium")
    const page = window.page
    await page.locator('[data-published-file="report.html"]').click()
    const artifact = page.locator("[data-artifact-view]")
    const frame = artifact.locator("iframe")
    assert.equal(await frame.getAttribute("sandbox"), "allow-scripts")
    const inner = frame.contentFrame()
    await waitFor(
      () => inner.locator("h1").textContent(),
      (text) => text === "Report",
      abort,
      "the page to render",
    )
    await waitFor(
      () =>
        inner
          .locator("title")
          .textContent()
          .catch(() => ""),
      (title) => title === "blocked",
      abort,
      "the page to reach no network",
    )
    assert.equal(await artifact.locator('[data-artifact-action="edit"]').count(), 0)
    assert.equal(await artifact.getByText("<h1>").count(), 0, "its source is never shown")
    assert.deepEqual(window.errors(), [])
  },
)

import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PAGE = [
  "<!doctype html><html><head><title>Report</title></head><body>",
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
    await waitFor(
      () =>
        artifact
          .locator("[data-artifact-frame], [data-artifact-page-unavailable]")
          .count(),
      (count) => count === 1,
      abort,
      "the page, or the window saying it has no sandbox to show it in",
    )
    const frame = artifact.locator("[data-artifact-frame]")
    if ((await frame.count()) === 1) {
      const src = (await frame.getAttribute("src")) ?? ""
      assert.notEqual(new URL(src, page.url()).origin, new URL(page.url()).origin)
      assert.equal(await frame.getAttribute("sandbox"), "allow-scripts allow-same-origin")
      const inner = frame.contentFrame().locator("iframe").contentFrame()
      await waitFor(
        () => inner.locator("h1").textContent(),
        (text) => text === "Report",
        abort,
        "the page to render",
      )
      await waitFor(
        () => inner.locator("title").textContent(),
        (title) => title === "blocked",
        abort,
        "the page to reach no network",
      )
    }
    assert.equal(await artifact.locator('[data-artifact-action="edit"]').count(), 0)
    assert.equal(await artifact.getByText("<h1>").count(), 0, "its source is never shown")
    assert.equal(
      await artifact.getByText("fetch(").count(),
      0,
      "its source is never shown",
    )
    assert.deepEqual(window.errors(), [])
  },
)

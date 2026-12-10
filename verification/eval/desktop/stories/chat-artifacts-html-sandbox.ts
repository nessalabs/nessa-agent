import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn, openArtifactInWindow } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PAGE = [
  "<!doctype html><html><body>",
  "<h1>Report</h1>",
  '<a id="out" href="https://example.com/">out</a>',
  "<script>",
  "document.addEventListener('securitypolicyviolation', (event) => { if (event.violatedDirective.startsWith('connect-src')) document.body.dataset.network = 'blocked' });",
  "fetch('https://example.com/', { mode: 'no-cors' }).then(() => { document.body.dataset.network = 'reached' }, () => {});",
  "try { document.body.dataset.parent = String(window.parent.document.title) } catch { document.body.dataset.parent = 'unreachable' }",
  "document.body.dataset.ipc = typeof window.__TAURI_INTERNALS__ === 'undefined' && typeof window.__TAURI__ === 'undefined' ? 'none' : 'present';",
  "</script>",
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
    await openArtifactInWindow(page, chat, "report.html", abort)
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
      const body = inner.locator("body")
      await waitFor(
        () => body.getAttribute("data-network"),
        (network) => network === "blocked",
        abort,
        "the page's request to be refused by its policy",
      )
      assert.equal(await body.getAttribute("data-parent"), "unreachable")
      assert.equal(await body.getAttribute("data-ipc"), "none")
      const before = page.url()
      const opened: string[] = []
      await page.exposeFunction("__evalOpened", (url: string) => opened.push(url))
      await page.evaluate(() => {
        const host = window as unknown as { open: (url: string) => void }
        host.open = (url: string) =>
          (window as unknown as { __evalOpened: (url: string) => void }).__evalOpened(url)
      })
      await inner.locator("#out").click()
      await waitFor(
        () => Promise.resolve(opened.length),
        (count) => count === 1,
        abort,
        "the link to go to the host opener",
      )
      assert.equal(opened[0], "https://example.com/")
      assert.equal(page.url(), before, "a link never navigates the window")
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

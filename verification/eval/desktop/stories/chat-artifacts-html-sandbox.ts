import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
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
    assert.equal(await inner.locator("h1").textContent(), "Report")
    assert.equal(await artifact.locator('[data-artifact-action="edit"]').count(), 0)
    assert.equal(await artifact.getByText("<h1>").count(), 0, "its source is never shown")
    assert.deepEqual(window.errors(), [])
  },
)

import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { openAppsSettings, settledApps } from "../pages/apps.ts"

const APP = "semester-notes"
const FOCUSED = "data-pane-focused"

const html = `<!doctype html><html><body>
<output id="told"></output><output id="run"></output>
<textarea id="note" style="width:80%;height:120px"></textarea>
<script>
document.getElementById("run").textContent = Math.random().toString(36).slice(2)
addEventListener("message", function (event) {
  if (!event.data || event.data.method !== "nessa/app-context") return
  var told = event.data.params
  document.getElementById("told").textContent = told.view + " in " + told.place
})
parent.postMessage({ jsonrpc: "2.0", method: "nessa/ready" }, "*")
</script></body></html>`

function semesterNotes() {
  const manifest = {
    schemaVersion: 1,
    appId: APP,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities: [],
    views: [
      { id: "home", title: "Semester", places: ["sidebar", "pane"] },
      { id: "aside", title: "Side chat", places: ["pane"], opens: "beside" },
    ],
    assets: [
      {
        path: "index.html",
        sizeBytes: Buffer.byteLength(html),
        sha256: createHash("sha256").update(html).digest("hex"),
      },
    ],
  }
  return {
    manifest: Buffer.from(JSON.stringify(manifest)).toString("base64"),
    assets: [{ path: "index.html", bytes: Buffer.from(html).toString("base64") }],
  }
}

export default story(
  {
    rule: "APPPANE-002",
    scenario: "view-opens-moves-focuses-and-closes",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const pkg = semesterNotes()
    const review = await owner.apps.review(pkg)
    assert.deepEqual(
      review.views.map((view) => [view.id, view.opens, view.places]),
      [
        ["home", "here", ["sidebar", "pane"]],
        ["aside", "beside", ["pane"]],
      ],
      "APPPANE-001 views-listed: the review names the app's views",
    )
    await owner.apps.install(pkg, review.digest, `eval-${randomUUID()}`)
    await owner.apps.setMounted(APP, true, `eval-${randomUUID()}`)

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    const panes = page.locator("article[data-pane-key]")
    const pane = (view: string) =>
      page.locator(`[data-app-pane="${APP}"][data-app-view="${view}"]`)
    const inside = (view: string) =>
      pane(view)
        .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
        .frameLocator("iframe")
    const focused = (view: string) =>
      waitFor(
        () => pane(view).getAttribute(FOCUSED),
        (mark) => mark !== null,
        abort,
        `${view} to be the focused pane`,
      )
    const pick = async (query: string) => {
      await page.keyboard.press("ControlOrMeta+KeyK")
      await page.locator('[role="dialog"] input').fill(query)
      await page.getByRole("option", { name: `${query} Semester notes` }).waitFor()
      await page.keyboard.press("Enter")
    }

    await page.setViewportSize({ width: 1600, height: 900 })
    await panes.first().waitFor()
    assert.equal(await panes.count(), 1)

    await pick("Side chat")
    await inside("aside").getByText("aside in pane").waitFor()
    assert.equal(
      await panes.count(),
      2,
      "APPPANE-002 view-opens-beside: the view opened beside the chat, as it declares",
    )
    await focused("aside")
    const run = await inside("aside").locator("#run").textContent()
    assert.ok(run)
    await inside("aside").locator("#note").fill("kept while panes move")

    const chat = page.locator("article[data-pane-key]:not([data-app-pane])")
    await chat.locator("textarea").first().click()
    await waitFor(
      () => pane("aside").getAttribute(FOCUSED),
      (mark) => mark === null,
      abort,
      "the chat to take focus back",
    )
    await inside("aside").locator("#note").click()
    await focused("aside")
    await page.keyboard.type("!")
    assert.match(
      await inside("aside").locator("#note").inputValue(),
      /!/,
      "APPPANE-003 press-focuses-pane: the page keeps the keyboard it was pressed for",
    )

    const row = page.locator(".sidebar-mounted-app").filter({ hasText: "Semester notes" })
    await row.hover()
    await page.getByRole("button", { name: "Open Semester notes Beside" }).click()
    await inside("home").getByText("home in pane").waitFor()
    await focused("home")
    assert.equal(await panes.count(), 3)
    await inside("aside").locator("#note").click()
    await focused("aside")
    await inside("home").locator("#note").click()
    await focused("home")

    const edge = page.locator('.split-panes-grid [role="separator"]').last()
    const box = await edge.boundingBox()
    assert.ok(box)
    const before = (await pane("aside").boundingBox())?.width
    const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 }
    await page.mouse.move(at.x, at.y)
    await page.mouse.down()
    await page.mouse.move(at.x + 60, at.y, { steps: 6 })
    await page.mouse.move(at.x - 60, at.y, { steps: 6 })
    await page.mouse.up()
    await waitFor(
      async () => (await pane("aside").boundingBox())?.width,
      (width) => width !== before,
      abort,
      "the divider to follow the pointer over an app's page",
    )

    await inside("aside").locator("#note").click()
    await pick("Side chat")
    await focused("aside")
    assert.equal(
      await panes.count(),
      3,
      "APPPANE-002 view-shown-once: a view already shown is focused, not drawn twice",
    )
    await pane("home").getByRole("button", { name: "Close Pane" }).click()
    await waitFor(
      () => panes.count(),
      (count) => count === 2,
      abort,
      "the home view's pane to close",
    )
    assert.equal(
      await inside("aside").locator("#run").textContent(),
      run,
      "APPPANE-003 page-kept-while-moved: the page was never loaded again",
    )
    assert.match(
      await inside("aside").locator("#note").inputValue(),
      /kept while panes move/,
    )

    await openAppsSettings(page, abort)
    await page.locator(`[data-installed-app-uninstall="${APP}"]`).click()
    await settledApps(page, abort, `Uninstall ${APP}`)
    await closeSettings(page, abort)
    await pane("aside").locator('[data-mounted-app-state="not_installed"]').waitFor()
    assert.equal(
      await panes.count(),
      2,
      "APPPANE-004 app-gone-in-pane: the pane says so and the chat beside it stays",
    )
    await pane("aside").getByRole("button", { name: "Close Pane" }).click()
    await waitFor(
      () => panes.count(),
      (count) => count === 1,
      abort,
      "the removed app's pane to close",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

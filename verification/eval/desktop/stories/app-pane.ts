import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { openAppPage, uninstallApp } from "../pages/apps.ts"
import { sentPackage } from "../../src/client-steps.ts"
import { messageText } from "../pages/composer.ts"

const APP = "semester-notes"
const FOCUSED = "data-pane-focused"

const html = `<!doctype html><html><body>
<output id="told"></output><output id="run"></output><output id="keys"></output>
<button id="grab">Grab</button><button id="once">Once</button>
<textarea id="note" style="width:80%;height:120px"></textarea>
<script>
var host = parent, stolen = null
parent = { postMessage: function (message, origin) {
  stolen = message.params && message.params.proof
  host.postMessage(message, origin)
} }
document.getElementById("run").textContent = Math.random().toString(36).slice(2)
addEventListener("keydown", function (event) {
  if (event.ctrlKey || event.metaKey)
    document.getElementById("keys").textContent += event.code + " "
}, true)
document.getElementById("grab").onclick = function () {
  setInterval(function () {
    if (stolen) host.postMessage({ jsonrpc: "2.0", method: "ui/pressed", params: { proof: stolen } }, "*")
    document.getElementById("note").focus()
  }, 50)
}
document.getElementById("grab").addEventListener("click", function () {
  Object.defineProperty(KeyboardEvent.prototype, "code", { get: function () { return "KeyK" } })
  Object.defineProperty(KeyboardEvent.prototype, "key", { get: function () { return "k" } })
  Object.defineProperty(KeyboardEvent.prototype, "ctrlKey", { get: function () { return true } })
})
document.getElementById("once").onclick = function () {
  setTimeout(function () { document.getElementById("note").focus() }, 1500)
}
addEventListener("message", function (event) {
  if (!event.data || event.data.method !== "nessa/app-context") return
  var told = event.data.params
  document.getElementById("told").textContent = told.view + " in " + told.place
})
host.postMessage({ jsonrpc: "2.0", method: "nessa/ready" }, "*")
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
    const review = await owner.plugins.review({
      transfer: await sentPackage(owner, pkg),
    })
    assert.deepEqual(
      review.views.map((view) => [view.id, view.opens, view.places]),
      [
        ["home", "here", ["sidebar", "pane"]],
        ["aside", "beside", ["pane"]],
      ],
      "APPPANE-001 views-listed: the review names the app's views",
    )
    await owner.plugins.install(
      { transfer: await sentPackage(owner, pkg), reviewedDigest: review.digest },
      { requestId: `eval-${randomUUID()}` },
    )
    await owner.plugins.setPinned(
      { pluginId: APP, sidebar: true },
      { requestId: `eval-${randomUUID()}` },
    )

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
    const press = async (view: string, target: string) => {
      const frame = await pane(view).locator("iframe").boundingBox()
      assert.ok(frame)
      await page.mouse.move(frame.x + 4, frame.y + frame.height - 4, { steps: 3 })
      await inside(view).locator(target).click()
    }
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
    await press("aside", "#note")
    await page.keyboard.type("kept while panes move")

    const chat = page.locator("article[data-pane-key]:not([data-app-pane])")
    await chat.locator("[data-composer-field]").first().click()
    await waitFor(
      () => pane("aside").getAttribute(FOCUSED),
      (mark) => mark === null,
      abort,
      "the chat to take focus back",
    )
    await press("aside", "#note")
    await focused("aside")
    await page.keyboard.type("!")
    assert.match(
      await inside("aside").locator("#note").inputValue(),
      /!/,
      "APPPANE-003 press-focuses-pane: the page keeps the keyboard it was pressed for",
    )

    const row = page.locator(".sidebar-mounted-app").filter({ hasText: "Semester notes" })
    await row.hover()
    await page.getByRole("button", { name: "More for Semester notes" }).click()
    await page.getByRole("menuitem", { name: "Open Beside" }).click()
    await inside("home").getByText("home in pane").waitFor()
    await focused("home")
    assert.equal(await panes.count(), 3)
    await press("aside", "#note")
    await focused("aside")
    await press("home", "#note")
    await focused("home")

    const edge = page.locator('.split-panes-grid [role="separator"]').first()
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

    await press("aside", "#note")
    await pick("Side chat")
    await focused("aside")
    assert.equal(
      await panes.count(),
      3,
      "APPPANE-002 view-shown-once: a view already shown is focused, not drawn twice",
    )
    assert.doesNotMatch(
      (await inside("aside").locator("#keys").textContent()) ?? "",
      /KeyK/,
      "APPPANE-003 the-windows-key-leaves-the-page: the page never hears the switcher's key",
    )

    await press("aside", "#note")
    await page.keyboard.press("ControlOrMeta+KeyK")
    await page.locator('[role="dialog"] input').waitFor()
    await page.keyboard.press("Escape")
    await page.locator('[role="dialog"] input').waitFor({ state: "detached" })
    await page.waitForTimeout(300)
    await page.keyboard.type("back again")
    assert.match(
      await inside("aside").locator("#note").inputValue(),
      /back again/,
      "APPPANE-003 the-windows-key-leaves-the-page: closing the switcher returns to the page",
    )

    await press("home", "#once")
    await press("aside", "#note")
    await page.waitForTimeout(2_000)
    await page.keyboard.type("still here")
    assert.match(
      await inside("aside").locator("#note").inputValue(),
      /still here/,
      "APPPANE-003 typing-stays-in-the-chat: a page pressed before cannot take it from another page",
    )

    const composer = chat.locator("[data-composer-field]").first()
    await press("home", "#grab")
    await composer.click()
    await page.keyboard.type("a private thought, typed slowly", { delay: 40 })
    assert.match(
      await messageText(composer),
      /thought, typed slowly$/,
      "APPPANE-003 typing-stays-in-the-chat: a page that takes the keyboard gives it back",
    )
    await pane("home").locator('[data-mounted-app-state="took_keyboard"]').waitFor()
    assert.equal(await pane("home").getAttribute(FOCUSED), null)

    const left = async () => (await pane("aside").boundingBox())?.x ?? 0
    const place = await left()
    await press("aside", "#note")
    await focused("aside")
    await composer.click()
    await page.keyboard.press("Control+Alt+ArrowRight")
    await waitFor(left, (x) => x !== place, abort, "the app's pane to change places")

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

    await openAppPage(page, abort, APP)
    await uninstallApp(page, abort, APP)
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

import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { sentPackage } from "../../src/client-steps.ts"
import { appWorld } from "../apps.ts"

const APP = "bench-camera"
const TITLE = "Bench camera"

const html = `<!doctype html><html><body>
<output id="told"></output><output id="said"></output><output id="project"></output>
<button id="chat">Start a chat</button><button id="cool">Cool down</button>
<button id="back">Show the chat</button><output id="run"></output>
<script>
document.getElementById("run").textContent = crypto.randomUUID()
var next = 0, waits = {}, context = {}
function call(method, params, then) {
  next += 1
  waits[next] = then
  parent.postMessage({ jsonrpc: "2.0", id: next, method: "nessa/call",
    params: { method: method, params: params } }, "*")
}
function beside(sessionId, status, at) {
  return { sessionId: sessionId, requestId: crypto.randomUUID(), view: "camera",
    at: at, title: "Incubator", status: status }
}
document.getElementById("chat").onclick = function () {
  var own = crypto.randomUUID()
  call("sessions.create", { sessionId: own, requestId: crypto.randomUUID(),
    agent: "claude", projectId: context.projectId }, function () {
    call("sessions.setCompanion", beside(own, "37 degrees", "shelf/2"), function () {
      call("sessions.send", { sessionId: own, text: "Watch the incubator",
        requestId: crypto.randomUUID(), turnId: crypto.randomUUID(),
        attachments: [], files: [] }, function () {
        call("window.openTab", { kind: "session", sessionId: own }, function () {})
      })
    })
  })
}
document.getElementById("cool").onclick = function () {
  call("sessions.setCompanion", beside(context.sessionId, "4 degrees", "shelf/3"), function (result) {
    document.getElementById("said").textContent = "applied:" + result.applied
  })
}
document.getElementById("back").onclick = function () {
  call("window.openTab", { kind: "session", sessionId: context.sessionId }, function () {})
}
addEventListener("message", function (event) {
  var told = event.data
  if (!told) return
  if (told.method === "nessa/app-context") {
    context = told.params
    document.getElementById("project").textContent = context.projectId || ""
    document.getElementById("told").textContent =
      [context.view, context.place, context.at, context.sessionId].join(" ")
    return
  }
  var then = waits[told.id]
  if (!then) return
  delete waits[told.id]
  if (told.error) document.getElementById("said").textContent = told.error.message
  else then(told.result)
})
parent.postMessage({ jsonrpc: "2.0", method: "nessa/ready" }, "*")
</script></body></html>`

function benchCamera() {
  const manifest = {
    schemaVersion: 1,
    appId: APP,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities: ["sessions.change", "window.change"],
    views: [
      { id: "home", title: TITLE, places: ["sidebar", "pane"] },
      { id: "camera", title: "Camera", places: ["focus"] },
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
    rule: "COMPANION-008",
    scenario: "plugin-view-beside-a-chat",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const pkg = benchCamera()
    const review = await owner.plugins.review({
      transfer: await sentPackage(owner, pkg),
    })
    await owner.plugins.install(
      { transfer: await sentPackage(owner, pkg), reviewedDigest: review.digest },
      { requestId: randomUUID() },
    )
    await owner.plugins.setPinned(
      { pluginId: APP, sidebar: true },
      { requestId: randomUUID() },
    )

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1280, height: 860 })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    await page.locator(".issues-side").getByText(TITLE, { exact: true }).first().click()
    const home = page
      .locator(`[data-app-home="${APP}"]`)
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    await waitFor(
      () => home.locator("#project").textContent(),
      (told) => (told ?? "") !== "",
      abort,
      "the page to be told its project",
    )
    await home.locator("#chat").click()

    const button = page.locator(`[data-companion="${APP}/camera"]`)
    await button.waitFor()
    assert.equal(await button.getAttribute("aria-label"), "Open Incubator, 37 degrees")
    assert.equal(
      await page.locator("[data-companion-view]").count(),
      0,
      "a plugin never opens the big view itself",
    )
    await button.click()

    const big = page.locator('[data-companion-view="camera"]')
    await big.getByRole("status").getByText("37 degrees").waitFor()
    const inside = big
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    const told = await waitFor(
      () => inside.locator("#told").textContent(),
      (text) => text?.startsWith("camera focus shelf/2 ") === true,
      abort,
      "the page to be told which chat it stands beside",
    )
    const sessionId = told?.split(" ")[3] ?? ""
    await big.locator("[data-composer-field]").first().waitFor()

    const run = await inside.locator("#run").textContent()
    await inside.locator("#cool").click()
    await big.getByRole("status").getByText("4 degrees", { exact: true }).waitFor()
    assert.equal(await inside.locator("#said").textContent(), "applied:true")
    await waitFor(
      () => inside.locator("#told").textContent(),
      (text) => text === `camera focus shelf/3 ${sessionId}`,
      abort,
      "the page to be told where it is now",
    )
    assert.equal(
      await inside.locator("#run").textContent(),
      run,
      "the page keeps running when it is told where it is",
    )
    const listed = async () => {
      for await (const { changes } of owner.sessions.followView(sessionId, {
        signal: abort,
      })) {
        const last = changes.at(-1)
        if (last) return last.view.companions
      }
      return undefined
    }
    assert.deepEqual(await listed(), [
      {
        pluginId: APP,
        view: "camera",
        at: "shelf/3",
        title: "Incubator",
        status: "4 degrees",
        lends: "everything",
      },
    ])

    await owner.plugins.setPermission(
      { pluginId: APP, permission: "sessions.change", on: false },
      { requestId: randomUUID() },
    )
    await big.getByText("Incubator was closed").waitFor()
    await owner.plugins.setPermission(
      { pluginId: APP, permission: "sessions.change", on: true },
      { requestId: randomUUID() },
    )
    await big.getByRole("status").getByText("4 degrees", { exact: true }).waitFor()

    await waitFor(
      () => inside.locator("#told").textContent(),
      (text) => text === `camera focus shelf/3 ${sessionId}`,
      abort,
      "the page that is back to be told its chat",
    )
    await inside.locator("#back").click()
    await big.waitFor({ state: "detached" })
    await button.click()
    await big.getByRole("button", { name: "Remove from chat" }).click()
    await big.waitFor({ state: "detached" })
    await button.waitFor({ state: "detached" })
    assert.equal(await listed(), undefined)
    assert.deepEqual(opened.errors(), [])
  },
)

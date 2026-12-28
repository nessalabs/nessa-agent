import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld } from "../apps.ts"
import { sentPackage } from "../../src/client-steps.ts"
import { messageText } from "../pages/composer.ts"

const APP = "chat-starter"

const html = `<!doctype html><html><body>
<button id="start">Start</button><button id="open">Open chat</button><button id="other">Open another</button><output id="said"></output><output id="later"></output>
<script>
var next = 0, waiting = {}, project, chat = crypto.randomUUID()
function ask(method, params) {
  return new Promise(function (resolve, reject) {
    next += 1
    waiting[next] = { resolve: resolve, reject: reject }
    parent.postMessage({ jsonrpc: "2.0", id: next, method: method, params: params }, "*")
  })
}
function say(text) { document.getElementById("said").textContent = text }
function answer(asked, done) { asked.then(function () { say(done) }, function (cause) { say(cause.message) }) }
addEventListener("message", function (event) {
  var message = event.data
  if (!message || message.jsonrpc !== "2.0") return
  if (message.method === "nessa/app-context") { project = message.params.projectId; return }
  var asked = waiting[message.id]
  if (!asked) return
  delete waiting[message.id]
  if (message.error) asked.reject(new Error(message.error.message))
  else asked.resolve(message.result)
})
document.getElementById("start").onclick = function () {
  answer(ask("nessa/call", { method: "sessions.create", params: { sessionId: chat, requestId: crypto.randomUUID(), agent: ${JSON.stringify(AGENT)}, projectId: project, approvalMode: "auto" } })
    .then(function () {
      return ask("nessa/call", { method: "sessions.send", params: { sessionId: chat, requestId: crypto.randomUUID(), turnId: crypto.randomUUID(), text: "Measure the first run.", attachments: [], files: [] } })
    }), "started")
}
function openChat(left) {
  ask("nessa/open", { kind: "session", sessionId: chat }).then(function () {
    say("opened")
    setTimeout(function () {
      ask("nessa/open", { kind: "session", sessionId: chat }).then(later, function (cause) { later(cause.message) })
    }, 1000)
  }, function (cause) {
    if (cause.message === "not_found" && left > 0) setTimeout(openChat, 200, left - 1)
    else say(cause.message)
  })
}
function later(text) { document.getElementById("later").textContent = typeof text === "string" ? text : "opened" }
document.getElementById("open").onclick = function () { openChat(50) }
document.getElementById("other").onclick = function () { answer(ask("nessa/open", { kind: "session", sessionId: crypto.randomUUID() }), "opened") }
parent.postMessage({ jsonrpc: "2.0", method: "nessa/ready" }, "*")
</script></body></html>`

function chatStarter() {
  const manifest = {
    schemaVersion: 1,
    appId: APP,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities: ["sessions.change", "window.change"],
    views: [{ id: "home", title: "Chat starter", places: ["sidebar", "pane"] }],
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
    rule: "APPREF-001",
    scenario: "page-opens-its-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const pkg = chatStarter()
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
    await page.locator(".sidebar-mounted-app").filter({ hasText: "Chat starter" }).click()
    const app = page
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    const press = async (name: string, wanted: string) => {
      await app.getByRole("button", { name, exact: true }).click()
      await waitFor(
        () => app.locator("#said").textContent(),
        (said) => said === wanted,
        abort,
        `APPREF-001: ${name} to say ${wanted}`,
      )
    }
    await press("Start", "started")
    await press("Open another", "not_found")
    assert.ok(
      await app.getByRole("button", { name: "Start" }).isVisible(),
      "APPREF-001: a refused reference leaves the page shown",
    )
    const message = page
      .locator('.workspace-message[data-role="user"]')
      .filter({ hasText: "Measure the first run." })
    await app.getByRole("button", { name: "Open chat" }).click()
    await message.first().waitFor({ state: "visible" })
    await waitFor(
      () => app.locator("#later").textContent(),
      (said) => said === "not_focused",
      abort,
      "APPREF-002: the hidden page to be refused when it asks again",
    )
    await page.keyboard.type("and the second")
    assert.equal(
      await messageText(
        page.locator("[data-pane-focused] .desktop-composer [data-composer-field]"),
      ),
      "and the second",
      "APPREF-002: what is typed next reaches the chat",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

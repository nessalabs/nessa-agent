import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld } from "../apps.ts"
import { sentPackage } from "../../src/client-steps.ts"

const APP = "lab-notes"

const html = `<!doctype html><html><body>
<button id="start">Start</button><output id="failed"></output><ul id="list"></ul>
<script>
var next = 0, waiting = {}, project, after, held = {}
function call(method, params) {
  return new Promise(function (resolve, reject) {
    next += 1
    waiting[next] = { resolve: resolve, reject: reject }
    parent.postMessage({ jsonrpc: "2.0", id: next, method: "nessa/call", params: { method: method, params: params } }, "*")
  })
}
function failed(cause) { document.getElementById("failed").textContent = String(cause && cause.message || cause) }
function draw() {
  document.getElementById("list").replaceChildren.apply(document.getElementById("list"), Object.keys(held).sort().map(function (key) {
    var row = document.createElement("li")
    row.textContent = key + " = " + held[key].json + (held[key].conversationId ? " by an agent" : " by the page")
    return row
  }))
}
function look() {
  call("record.list", after ? { prefix: "notes/", after: after } : { prefix: "notes/" }).then(function (page) {
    if (page.restarted) held = {}
    page.records.forEach(function (record) { held[record.key] = record })
    after = page.cursor
    draw()
    setTimeout(look, page.more ? 0 : 300)
  }).catch(failed)
}
addEventListener("message", function (event) {
  var message = event.data
  if (!message || message.jsonrpc !== "2.0") return
  if (message.method === "nessa/app-context") {
    if (project === undefined && message.params.projectId) { project = message.params.projectId; look() }
    return
  }
  var asked = waiting[message.id]
  if (!asked) return
  delete waiting[message.id]
  if (message.error) asked.reject(new Error(message.error.message))
  else asked.resolve(message.result)
})
document.getElementById("start").onclick = function () {
  var chat = crypto.randomUUID()
  call("record.write", { key: "notes/plan", json: JSON.stringify("measure twice"), ifRevision: 0 })
    .then(function () {
      return call("conversation.create", { conversationId: chat, requestId: crypto.randomUUID(), agent: ${JSON.stringify(AGENT)}, channelId: project, approvalMode: "auto" })
    })
    .then(function () {
      return call("conversation.send", { conversationId: chat, requestId: crypto.randomUUID(), executionId: crypto.randomUUID(), text: "Write what you find.", attachments: [], files: [] })
    })
    .catch(failed)
}
parent.postMessage({ jsonrpc: "2.0", method: "nessa/ready" }, "*")
</script></body></html>`

function labNotes() {
  const manifest = {
    schemaVersion: 1,
    appId: APP,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities: ["records.change", "chats.change", "workspace.change"],
    views: [{ id: "home", title: "Lab notes", places: ["sidebar", "pane"] }],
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
    rule: "PLUGREC-008",
    scenario: "page-sees-agents-record",
    needs: [
      "world.local",
      "agent.mock",
      "world.window.chromium",
      "world.window.host",
      "records.read",
    ],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const pkg = labNotes()
    const review = await owner.calls.plugins.review({
      transfer: await sentPackage(owner, pkg),
    })
    await owner.calls.plugins.install(
      { transfer: await sentPackage(owner, pkg), reviewedDigest: review.digest },
      { requestId: randomUUID() },
    )
    await owner.calls.plugins.setPinned(
      { appId: APP, sidebar: true },
      { requestId: randomUUID() },
    )
    await world.agent(AGENT).queueTurn({
      steps: [
        {
          do: "tool",
          title: "Write a record",
          call: {
            server: "nessa-records",
            tool: "write_record",
            arguments: { key: "notes/result", value: { score: 71.5 } },
          },
        },
      ],
    })

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.locator(".sidebar-mounted-app").filter({ hasText: "Lab notes" }).click()
    const app = page
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    await app.getByRole("button", { name: "Start" }).click()
    const rows = await waitFor(
      () => app.locator("li").allTextContents(),
      (found) => found.length === 2,
      abort,
      `PLUGREC-008: the page to show its own record and the agent's (${await app
        .locator("#failed")
        .textContent()})`,
    )
    assert.deepEqual(rows, [
      'notes/plan = "measure twice" by the page',
      'notes/result = {"score":71.5} by an agent',
    ])
    assert.equal(
      await page.getByRole("dialog").count(),
      0,
      "PLUGREC-008: nothing was asked of the person",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

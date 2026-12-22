import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { answerSetup } from "../pages/apps.ts"
import { motionSettled } from "../pages/motion.ts"

const APP = "week-helper"
const TEXT = "Sum up what we decided this week"

const html = `<!doctype html><html><body>
<button id="list">Find chats</button><button id="send">Sum up</button>
<output id="chats"></output><output id="said"></output>
<script>
var next = 0, waiting = {}, first = null
function call(method, params) {
  return new Promise(function (resolve) {
    next += 1
    waiting[next] = resolve
    parent.postMessage({ jsonrpc: "2.0", id: next, method: "nessa/call", params: { method: method, params: params } }, "*")
  })
}
addEventListener("message", function (event) {
  var answered = event.data && waiting[event.data.id]
  if (answered) answered(event.data)
})
document.getElementById("list").onclick = function () {
  call("conversation.list", {}).then(function (answer) {
    var chats = answer.result ? answer.result.conversations : []
    first = chats.length ? chats[0].conversationId : null
    document.getElementById("chats").textContent = answer.error ? answer.error.message : "found " + chats.length
  })
}
document.getElementById("send").onclick = function () {
  var id = crypto.randomUUID()
  document.getElementById("said").textContent = ""
  call("conversation.send", {
    conversationId: first, requestId: id, executionId: id,
    text: ${JSON.stringify(TEXT)}, attachments: [], files: []
  }).then(function (answer) {
    document.getElementById("said").textContent = answer.error ? answer.error.message : "sent"
  })
}
parent.postMessage({ jsonrpc: "2.0", method: "nessa/ready" }, "*")
</script></body></html>`

function weekHelper() {
  const manifest = {
    schemaVersion: 1,
    appId: APP,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    source: "labs.example.com",
    requestedCapabilities: ["allChats"],
    views: [{ id: "home", title: "Week helper", places: ["pane"], opens: "beside" }],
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
    rule: "APPCHATS-003",
    scenario: "a-page-works-in-the-persons-chats",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const { conversationId } = await owner.conversation.create({
      agent: "codex",
      approvalMode: "full",
    })
    await owner.conversation.submit(
      owner.conversation.prepare(conversationId, "Ship on Friday"),
    )
    const pkg = weekHelper()
    const { digest } = await owner.apps.review(pkg)
    await owner.apps.approveVersion(
      APP,
      digest,
      { approved: true, package: pkg },
      randomUUID(),
    )

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    await openSettings(page, abort, "Plugins")
    const add = page.locator(
      `[data-plugin="catalogue:${APP}:${digest}"] [data-plugin-add]`,
    )
    await add.click()
    const ask = page.locator(`[data-setup-critical="allChats"]`)
    await ask.waitFor()
    assert.match(
      await ask.innerText(),
      /Use all your chats[\s\S]*full access to this computer/,
      "APPCHATS-001 critical-cards: the card says what it gives",
    )
    const allow = ask.getByRole("switch")
    assert.equal(
      await allow.getAttribute("aria-checked"),
      "false",
      "APPCHATS-001 off-until-allowed: the permission starts off",
    )
    await allow.click()
    await answerSetup(page, abort, APP, true)
    await waitFor(
      () => owner.apps.installed(),
      (apps) => apps.some((app) => app.appId === APP && app.setup?.step === "live"),
      abort,
      "the plugin to be set up",
    )
    await closeSettings(page, abort)

    await openChat(page, conversationId)
    await page.keyboard.press("ControlOrMeta+KeyK")
    await page.locator('[role="dialog"] input').fill("Week helper")
    await page
      .getByRole("option", { name: /Week helper/ })
      .first()
      .waitFor()
    await page.keyboard.press("Enter")
    const inside = page
      .locator(`[data-app-pane="${APP}"]`)
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    await inside.locator("#list").waitFor()
    await motionSettled(page, abort, "the plugin's pane to finish opening")
    await inside.locator("#list").click()
    await inside
      .locator("#chats")
      .filter({ hasText: /^found 1$/ })
      .waitFor()
    await inside.locator("#send").click()
    await inside
      .locator("#said")
      .filter({ hasText: /^sent$/ })
      .waitFor()

    const sender = page.locator(`[data-message-plugin="${APP}"]`)
    await sender.waitFor()
    assert.equal(
      await sender.innerText(),
      "Sent by Week helper, a plugin",
      "APPCHATS-005 sender-is-the-plugin: the chat names the plugin above its message",
    )
    const seen = await owner.conversation.read(conversationId)
    const writers = [
      ...seen.messages.map((message) => [message.userText, message.plugin]),
      ...seen.pending.map((message) => [message.text, message.plugin]),
    ]
    assert.ok(writers.some(([text, plugin]) => text === TEXT && plugin === APP))
    assert.ok(
      writers.some(([text, plugin]) => text === "Ship on Friday" && plugin === undefined),
    )

    await owner.apps.setPermission(APP, "allChats", false, randomUUID())
    await inside.locator("#send").click()
    await inside
      .locator("#said")
      .filter({ hasText: /^(?!sent$).+/ })
      .waitFor()
    const { messages, pending } = await owner.conversation.read(conversationId)
    assert.equal(
      [
        ...messages.map((message) => message.userText),
        ...pending.map((message) => message.text),
      ].filter((text) => text === TEXT).length,
      writers.filter(([text]) => text === TEXT).length,
      "APPCHATS-004 turned-off-mid-session: turned off, the open page sends nothing more",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

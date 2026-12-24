import { createHash } from "node:crypto"
import type { FrameLocator, Locator, Page } from "playwright"
import type { PersonClient } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { closeSettings, openSettings } from "../src/window-settings.ts"
import { openChat } from "../turns/pages/chat.ts"
import { answerSetup, pressAdd } from "./pages/apps.ts"
import { motionSettled } from "./pages/motion.ts"
import { approveVersion, sentPackage } from "../src/client-steps.ts"

export const WEEK_HELPER = "week-helper"
export const WEEK_HELPER_SAYS = "Sum up what we decided this week"

const htmlSaying = (says: string) => `<!doctype html><html><body>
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
    text: ${JSON.stringify(says)}, attachments: [], files: []
  }).then(function (answer) {
    document.getElementById("said").textContent = answer.error ? answer.error.message : "sent"
  })
}
parent.postMessage({ jsonrpc: "2.0", method: "nessa/ready" }, "*")
</script></body></html>`

function weekHelper(says: string) {
  const html = htmlSaying(says)
  const manifest = {
    schemaVersion: 1,
    appId: WEEK_HELPER,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    source: "labs.example.com",
    requestedCapabilities: ["chats.change.everywhere"],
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

export async function addWeekHelper(
  owner: PersonClient,
  page: Page,
  abort: AbortSignal,
  allow: (ask: Locator) => Promise<void>,
  says = WEEK_HELPER_SAYS,
): Promise<void> {
  const pkg = weekHelper(says)
  const { digest } = await owner.calls.plugins.review({
    transfer: await sentPackage(owner, pkg),
  })
  await approveVersion(owner, WEEK_HELPER, digest, pkg)
  await openSettings(page, abort, "Plugins")
  await pressAdd(page, WEEK_HELPER, digest)
  const ask = page.locator(`[data-setup-critical="chats.change.everywhere"]`)
  await ask.waitFor()
  await allow(ask)
  await answerSetup(page, abort, WEEK_HELPER, true)
  await waitFor(
    () => owner.calls.plugins.list().then(({ apps }) => apps),
    (apps) => apps.some((app) => app.appId === WEEK_HELPER && app.setup?.step === "live"),
    abort,
    "the plugin to be set up",
  )
  await closeSettings(page, abort)
}

export async function openWeekHelper(
  page: Page,
  abort: AbortSignal,
  conversationId: string,
): Promise<FrameLocator> {
  await openChat(page, conversationId)
  await page.keyboard.press("ControlOrMeta+KeyK")
  await page.locator('[role="dialog"] input').fill("Week helper")
  await page
    .getByRole("option", { name: /Week helper/ })
    .first()
    .waitFor()
  await page.keyboard.press("Enter")
  const inside = page
    .locator(`[data-app-pane="${WEEK_HELPER}"]`)
    .frameLocator(`iframe[data-mounted-app-frame="${WEEK_HELPER}"]`)
    .frameLocator("iframe")
  await inside.locator("#list").waitFor()
  await motionSettled(page, abort, "the plugin's pane to finish opening")
  return inside
}

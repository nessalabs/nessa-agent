import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import type { Page } from "playwright"
import type { PersonClient } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { AGENT } from "./apps.ts"
import { settled } from "./conversations.ts"
import { newChat, sendText, sentPackage } from "../src/client-steps.ts"

export const CHAT_HELPER = "chat-helper"

const html = `<!doctype html><html><body>
<output id="run"></output><ol id="told"></ol><output id="read"></output>
<script>
document.getElementById("run").textContent = Math.random().toString(36).slice(2)
addEventListener("message", function (event) {
  var message = event.data
  if (!message || message.jsonrpc !== "2.0") return
  if (message.id === "read") {
    document.getElementById("read").textContent = message.error ? message.error.message : "read"
    return
  }
  if (message.method !== "nessa/app-context" && message.method !== "nessa/command") return
  var line = document.createElement("li"), told = message.params
  line.textContent = message.method === "nessa/app-context"
    ? "context " + told.view
    : told.id + " " + told.reference.kind + " " + told.reference.conversationId
  document.getElementById("told").append(line)
  if (message.method === "nessa/command")
    parent.postMessage({ jsonrpc: "2.0", id: "read", method: "nessa/call", params: { method: "conversation.read", params: { conversationId: told.reference.conversationId } } }, "*")
})
parent.postMessage({ jsonrpc: "2.0", method: "nessa/ready" }, "*")
</script></body></html>`

function chatHelperPackage() {
  const manifest = {
    schemaVersion: 1,
    appId: CHAT_HELPER,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities: ["chats.read"],
    views: [
      { id: "home", title: "Chat helper", places: ["pane"] },
      { id: "aside", title: "Side notes", places: ["pane"], opens: "beside" },
    ],
    commands: [{ id: "note", title: "Take side notes", on: ["chat"], view: "aside" }],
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

export async function chatsAndHelper(
  owner: PersonClient,
  abort: AbortSignal,
): Promise<readonly [string, string]> {
  const chats: string[] = []
  for (const text of ["The first chat.", "The second chat."]) {
    const chat = randomUUID()
    await newChat(owner, { conversationId: chat, agent: AGENT })
    await sendText(owner, chat, text)
    assert.equal(await settled(owner, chat, text, abort), "completed")
    chats.push(chat)
  }
  const pkg = chatHelperPackage()
  const review = await owner.calls.plugins.review({
    transfer: await sentPackage(owner, pkg),
  })
  await owner.calls.plugins.install(
    {
      transfer: await sentPackage(owner, pkg),
      reviewedDigest: review.digest,
      turnedOff: [],
    },
    { requestId: randomUUID() },
  )
  const [first, second] = chats
  return [first, second]
}

export function sideNotes(page: Page, abort: AbortSignal) {
  const pane = page.locator(`[data-app-pane="${CHAT_HELPER}"][data-app-view="aside"]`)
  const inside = pane
    .frameLocator(`iframe[data-mounted-app-frame="${CHAT_HELPER}"]`)
    .frameLocator("iframe")
  const told = (count: number) =>
    waitFor(
      () => inside.locator("#told li").allTextContents(),
      (lines) => lines.length >= count,
      abort,
      `the page to be told ${count} things`,
    )
  return { inside, told }
}

import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { AGENT, appWorld } from "../apps.ts"
import { settled } from "../conversations.ts"
import { openAppsSettings, settledApps } from "../pages/apps.ts"

const APP = "chat-helper"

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

function chatHelper() {
  const manifest = {
    schemaVersion: 1,
    appId: APP,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    icon: null,
    requestedCapabilities: ["read"],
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

export default story(
  {
    rule: "PLUGCMD-003",
    scenario: "command-opens-view-and-says-which-chat",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const chats: string[] = []
    for (const text of ["The first chat.", "The second chat."]) {
      const chat = randomUUID()
      await owner.conversation.create({ conversationId: chat, agent: AGENT })
      await owner.conversation.submit(owner.conversation.prepare(chat, text))
      assert.equal(await settled(owner, chat, text, abort), "completed")
      chats.push(chat)
    }
    const [first, second] = chats
    const pkg = chatHelper()
    const review = await owner.apps.review(pkg)
    await owner.apps.install(pkg, review.digest, randomUUID())

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    const panes = page.locator("article[data-pane-key]")
    const pane = page.locator(`[data-app-pane="${APP}"][data-app-view="aside"]`)
    const inside = pane
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    const told = (count: number) =>
      waitFor(
        () => inside.locator("#told li").allTextContents(),
        (lines) => lines.length >= count,
        abort,
        `the page to be told ${count} things`,
      )
    const row = (chat: string | undefined) =>
      page.locator(`[data-session-row="${chat}"]`).first()
    const command = page.getByRole("menuitem", { name: "Take side notes" })

    await row(first).click({ button: "right" })
    await page.locator(`[data-chat-commands="${APP}"]`).getByText("Chat helper").waitFor()
    const items = await page.getByRole("menuitem").allTextContents()
    assert.equal(
      items.at(-1),
      "Take side notes",
      "PLUGCMD-002 menu-lists-commands: a plugin's command comes after Nessa's own",
    )
    await command.click()
    assert.deepEqual(
      await told(2),
      ["context aside", `note chat ${first}`],
      "PLUGCMD-003 told-after-context: the page is told its view, then which chat",
    )
    assert.equal(
      await panes.count(),
      2,
      "PLUGCMD-003 command-opens-view: the page opened beside the chat, as its view declares",
    )
    await waitFor(
      () => inside.locator("#read").textContent(),
      (answer) => answer !== "",
      abort,
      "the page to be answered when it reads the chat",
    )
    assert.equal(
      await inside.locator("#read").textContent(),
      "conversation_not_found",
      "PLUGCMD-004 told-chat-still-refused: being told of a chat does not let the page read it",
    )

    const run = await inside.locator("#run").textContent()
    await row(second).click()
    await page
      .locator("article[data-pane-key]:not([data-app-pane])")
      .getByRole("button", { name: "Pane Actions" })
      .first()
      .click()
    await command.click()
    assert.deepEqual(
      await told(3),
      ["context aside", `note chat ${first}`, `note chat ${second}`],
      "PLUGCMD-003 open-view-is-told, told-once: an open page is told of the next chat only",
    )
    assert.equal(
      await inside.locator("#run").textContent(),
      run,
      "PLUGCMD-003 open-view-is-told: the page was not loaded again",
    )

    await openAppsSettings(page, abort)
    await page.locator(`[data-installed-app-uninstall="${APP}"]`).click()
    await settledApps(page, abort, `Uninstall ${APP}`)
    await closeSettings(page, abort)
    await row(first).click({ button: "right" })
    await page.getByRole("menuitem", { name: "Fork" }).waitFor()
    assert.equal(
      await command.count(),
      0,
      "PLUGCMD-002 menu-lists-commands: a removed plugin's command goes with it",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

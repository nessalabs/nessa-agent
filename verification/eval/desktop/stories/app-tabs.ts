import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { AGENT, appWorld } from "../apps.ts"
import { openAppPage, uninstallApp } from "../pages/apps.ts"
import { everyProject, newChat, sentPackage } from "../../src/client-steps.ts"

const APP = "semester-notes"
const TITLE = "Semester notes"
const SITE = "https://nessa.test/"

const html = `<!doctype html><html><body>
<output id="run"></output><output id="said"></output><output id="project"></output>
<button id="page">Open the site</button><button id="chat">Start a chat</button>
<button id="other">Open another chat</button><button id="twice">Open two</button>
<input id="which" />
<script>
var next = 0, asked = {}, said = document.getElementById("said")
document.getElementById("run").textContent = Math.random().toString(36).slice(2)
function call(method, params) {
  next += 1
  parent.postMessage({ jsonrpc: "2.0", id: next, method: "nessa/call",
    params: { method: method, params: params } }, "*")
  return next
}
function open(tab) { asked[call("tab.open", tab)] = tab.kind }
var site = { kind: "page", url: "${SITE}" }
function chat() { return { kind: "chat", conversationId: document.getElementById("which").value } }
document.getElementById("page").onclick = function () { open(site) }
var made = 0, sent = 0, own = ""
document.getElementById("chat").onclick = function () {
  own = crypto.randomUUID()
  made = call("conversation.create", { conversationId: own, requestId: crypto.randomUUID(),
    agent: "claude", channelId: document.getElementById("project").textContent })
}
document.getElementById("other").onclick = function () { open(chat()) }
document.getElementById("twice").onclick = function () { open(site); open(site) }
addEventListener("message", function (event) {
  var told = event.data
  if (!told) return
  if (told.method === "nessa/app-context")
    document.getElementById("project").textContent = told.params.projectId || ""
  if (told.id === made && made) {
    made = 0
    if (told.error) said.textContent += "create:" + told.error.message + " "
    else sent = call("conversation.send", { conversationId: own, text: "Plan my week",
      requestId: crypto.randomUUID(), executionId: crypto.randomUUID(), attachments: [], files: [] })
    return
  }
  if (told.id === sent && sent) {
    sent = 0
    if (told.error) said.textContent += "send:" + told.error.message + " "
    else open({ kind: "chat", conversationId: own })
    return
  }
  if (asked[told.id] === undefined) return
  said.textContent += told.error ? told.error.message + " " : told.result.opens.join("+") + " "
  delete asked[told.id]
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
    requestedCapabilities: ["chats.change", "workspace.change"],
    views: [{ id: "home", title: "Semester", places: ["sidebar", "pane"] }],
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
    rule: "APPTAB-004",
    scenario: "opens-in-the-apps-place",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const pkg = semesterNotes()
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
    const project = (await owner.calls.plugins.list()).apps.find(
      (app) => app.appId === APP,
    )?.setup?.projectId
    assert.ok(project, "setup made the app's own project")
    const elsewhere = randomUUID()
    const made = (await everyProject(owner)).channels.find(
      (channel) => channel.channelId === project,
    )
    assert.ok(made?.agent && made.model)
    const { channelId } = (
      await owner.calls.projects.create(
        { name: "Bench", agent: made.agent, model: made.model, coordinator: false },
        { requestId: randomUUID() },
      )
    ).channel
    await newChat(owner, {
      conversationId: elsewhere,
      requestId: randomUUID(),
      agent: AGENT,
      channelId,
    })

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1280, height: 860 })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    const row = page.locator(".issues-side").getByText(TITLE, { exact: true }).first()
    await row.click()
    const home = page.locator(`[data-app-home="${APP}"]`)
    const inside = home
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    const tabs = page.locator(".project-tabs [role=tab]")
    const said = (what: string) =>
      waitFor(
        () => inside.locator("#said").textContent(),
        (text) => text?.trim() === what,
        abort,
        `the page to be told ${what}`,
      )
    const press = (id: string) => inside.locator(`#${id}`).click()
    const back = async () => {
      await tabs.first().click()
      await home.waitFor()
    }

    await waitFor(
      () => inside.locator("#project").textContent(),
      (told) => told === project,
      abort,
      "the page to be told its project",
    )
    const run = await inside.locator("#run").textContent()
    assert.ok(run)

    await press("page")
    await home.waitFor({ state: "hidden" })
    await said("page+chat")
    assert.equal(
      await page.evaluate(() => document.activeElement?.getAttribute("aria-selected")),
      "true",
      "the keyboard follows to the opened tab, not into the hidden app",
    )
    await waitFor(
      () => tabs.count(),
      (count) => count === 2,
      abort,
      "the site's tab",
    )
    await back()
    await press("page")
    await home.waitFor({ state: "hidden" })
    assert.equal(
      await tabs.count(),
      2,
      "APPTAB-004: a page already open is brought forward, not opened twice",
    )

    await back()
    await press("chat")
    await home.waitFor({ state: "hidden" })
    await page.locator("article[data-pane-key] textarea").first().waitFor()
    assert.equal(await tabs.count(), 3)
    await back()
    assert.equal(
      await inside.locator("#run").textContent(),
      run,
      "APPTAB-004 page-keeps-running: the app's page was never loaded again",
    )

    await inside.locator("#which").fill(elsewhere)
    await press("other")
    const told = page.getByText(`${TITLE} couldn’t open a tab`)
    await told.waitFor()
    await said("page+chat page+chat page+chat app_tab_not_its_own")
    assert.equal(
      await tabs.count(),
      3,
      "APPTAB-001 tab-not-its-own: a chat outside its project opens nothing",
    )

    await press("twice")
    await home.waitFor({ state: "hidden" })
    await back()
    await waitFor(
      () => inside.locator("#said").textContent(),
      (text) => text?.includes("app_tab_needs_press") === true,
      abort,
      "the second ask on one press to be refused",
    )

    await page.locator(".issues-side").getByText("Bench", { exact: true }).first().click()
    await row.hover()
    await page.getByRole("button", { name: `Open ${TITLE} Beside` }).click()
    const pane = page.locator(`[data-app-pane="${APP}"]`)
    const beside = pane
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    const paneRun = await beside.locator("#run").textContent()
    await waitFor(
      async () => {
        await beside.locator("#page").click()
        return beside.locator("#said").textContent()
      },
      (text) => text?.includes("page+chat") === true,
      abort,
      "the page in the pane to be told its tab opened",
    )
    await page.locator("[data-pane-key]").nth(2).waitFor()
    assert.equal(
      await beside.locator("#run").textContent(),
      paneRun,
      "APPTAB-004 beside-the-pane: the asking page stays where it is",
    )
    await row.click()
    await home.waitFor()

    await owner.calls.plugins.setPermission(
      { appId: APP, permission: "workspace.change", on: false },
      { requestId: randomUUID() },
    )
    await waitFor(
      async () => {
        await press("page")
        return inside.locator("#said").textContent()
      },
      (text) => text?.includes("app_tabs_off") === true,
      abort,
      "an opening to be refused once the permission is off",
    )
    await page.getByText(/isn’t allowed to open tabs/).waitFor()
    assert.equal(await tabs.count(), 3, "tabs already open stay")
    assert.equal(await inside.locator("#run").textContent(), run)

    await row.click()
    await openAppPage(page, abort, APP)
    await uninstallApp(page, abort, APP)
    await closeSettings(page, abort)
    await row.waitFor({ state: "detached" })
    await home.waitFor({ state: "detached" })
    assert.equal(
      await tabs.count(),
      0,
      "APPTAB-005 uninstall-closes-the-place: its tabs went with it",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

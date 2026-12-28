import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import type { FrameLocator } from "playwright"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { AGENT, appWorld } from "../apps.ts"
import { openAppPage, uninstallApp } from "../pages/apps.ts"
import { everyProject, newChat, sentPackage } from "../../src/client-steps.ts"

const APP = "semester-notes"
const TITLE = "Semester notes"
const SITE = "https://nessa.test/"
const OPENS = "page+session+artifact+view+browser+terminal+artifacts+sessions+newSession"

const html = `<!doctype html><html><body>
<output id="run"></output><output id="said"></output><output id="project"></output>
<button id="page">Open the site</button><button id="chat">Start a chat</button>
<button id="save">Write a plan</button><button id="view">Open one</button>
<output id="at"></output><button id="other">Open another chat</button><button id="twice">Open two</button>
<input id="which" />
<button id="browser">A browser</button>
<button id="artifacts">What I made</button><button id="sessions">My chats</button>
<button id="newSession">A new chat</button>
<script>
var next = 0, asked = {}, said = document.getElementById("said")
document.getElementById("run").textContent = Math.random().toString(36).slice(2)
function call(method, params) {
  next += 1
  parent.postMessage({ jsonrpc: "2.0", id: next, method: "nessa/call",
    params: { method: method, params: params } }, "*")
  return next
}
function open(tab) { asked[call("window.openTab", tab)] = tab.kind }
var site = { kind: "page", url: "${SITE}" }
function chat() { return { kind: "session", sessionId: document.getElementById("which").value } }
document.getElementById("page").onclick = function () { open(site) }
var made = 0, sent = 0, own = ""
document.getElementById("chat").onclick = function () {
  own = crypto.randomUUID()
  made = call("sessions.create", { sessionId: own, requestId: crypto.randomUUID(),
    agent: "claude", projectId: document.getElementById("project").textContent })
}
document.getElementById("view").onclick = function () {
  open({ kind: "view", at: "week/1", title: "Week one" })
}
var saved = 0
document.getElementById("save").onclick = function () {
  saved = call("artifacts.create", { requestId: crypto.randomUUID(), name: "plan.md",
    mediaType: "text/markdown", content: "# The plan\\n\\nMeasure first.",
    projectId: document.getElementById("project").textContent })
}
;["browser", "artifacts", "sessions", "newSession"].forEach(function (kind) {
  document.getElementById(kind).onclick = function () { open({ kind: kind }) }
})
document.getElementById("other").onclick = function () { open(chat()) }
document.getElementById("twice").onclick = function () { open(site); open(site) }
addEventListener("message", function (event) {
  var told = event.data
  if (!told) return
  if (told.method === "nessa/app-context")
    document.getElementById("project").textContent = told.params.projectId || ""
  if (told.method === "nessa/app-context")
    document.getElementById("at").textContent = told.params.place + ":" + (told.params.at || "")
  if (told.id === made && made) {
    made = 0
    if (told.error) said.textContent += "create:" + told.error.message + " "
    else sent = call("sessions.send", { sessionId: own, text: "Plan my week",
      requestId: crypto.randomUUID(), turnId: crypto.randomUUID(), attachments: [], files: [] })
    return
  }
  if (told.id === saved && saved) {
    saved = 0
    if (told.error) said.textContent += "save:" + told.error.message + " "
    else open({ kind: "artifact", sessionId: told.result.sessionId,
      artifactId: told.result.artifactId })
    return
  }
  if (told.id === sent && sent) {
    sent = 0
    if (told.error) said.textContent += "send:" + told.error.message + " "
    else open({ kind: "session", sessionId: own })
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
    requestedCapabilities: ["artifacts.change", "sessions.change", "window.change"],
    views: [
      { id: "home", title: "Semester", places: ["sidebar", "pane"] },
      { id: "begin", title: "Begin", places: ["newTab"] },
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
    rule: "APPTAB-004",
    scenario: "opens-in-the-apps-place",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const pkg = semesterNotes()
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
    const project = (await owner.plugins.list()).items.find((app) => app.pluginId === APP)
      ?.setup?.projectId
    assert.ok(project, "setup made the app's own project")
    const elsewhere = randomUUID()
    const made = (await everyProject(owner)).channels.find(
      (channel) => channel.projectId === project,
    )
    assert.ok(made?.agent && made.model)
    const { projectId: channelId } = (
      await owner.projects.create(
        { name: "Bench", agent: made.agent, model: made.model, coordinator: false },
        { requestId: randomUUID() },
      )
    ).project
    await newChat(owner, {
      sessionId: elsewhere,
      requestId: randomUUID(),
      agent: AGENT,
      projectId: channelId,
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
    const drawn = (frame: FrameLocator) =>
      frame
        .locator("body")
        .evaluate(
          () =>
            new Promise<void>((done) =>
              requestAnimationFrame(() => requestAnimationFrame(() => done())),
            ),
        )
    const back = async () => {
      await tabs.first().click()
      await home.waitFor()
      await drawn(inside)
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
    await said(OPENS)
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
    await page.locator("article[data-pane-key] [data-composer-field]").first().waitFor()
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
    await said(`${`${OPENS} `.repeat(3)}plugin_tab_not_its_own`)
    assert.equal(
      await tabs.count(),
      3,
      "APPTAB-001 tab-not-its-own: a chat outside its project opens nothing",
    )

    await press("save")
    await home.waitFor({ state: "hidden" })
    const plan = page.locator("[data-artifact-tab]")
    await plan.getByText("Measure first.").waitFor()
    assert.equal(
      await tabs.count(),
      4,
      "APPTAB-004 artifact-of-its-own: what the app wrote opens as an artifact",
    )
    await tabs
      .last()
      .getByText("The plan")
      .or(tabs.last().getByText("plan"))
      .first()
      .waitFor()
    await back()

    await press("view")
    await home.waitFor({ state: "hidden" })
    const week = page.locator("[data-app-view]:not([hidden])")
    const weekPage = week
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    await waitFor(
      () => weekPage.locator("#at").textContent(),
      (at) => at === "tab:week/1",
      abort,
      "APPTAB-006: the page in the tab to be told what it shows",
    )
    await page.getByRole("tab", { name: "Week one" }).waitFor()
    const weekRun = await weekPage.locator("#run").textContent()
    await weekPage.locator("#page").click()
    await week.waitFor({ state: "hidden" })
    assert.equal(await tabs.count(), 5, "the site it asked for was already open")
    await page.getByRole("tab", { name: "Week one" }).click()
    assert.equal(await weekPage.locator("#run").textContent(), weekRun)
    await page.getByRole("button", { name: "Close Week one" }).click()
    await waitFor(
      () => tabs.count(),
      (count) => count === 4,
      abort,
      "the page's tab to close",
    )
    await back()

    const shownInside = page
      .locator("[data-app-view]:not([hidden])")
      .frameLocator(`iframe[data-mounted-app-frame="${APP}"]`)
      .frameLocator("iframe")
    const begin = async (kind: string) => {
      await page.getByRole("button", { name: "Add", exact: true }).click()
      await waitFor(
        () => shownInside.locator("#at").textContent(),
        (at) => at === "newTab:",
        abort,
        "APPTAB-007 own-new-tab: the app's own page in its New tab",
      )
      assert.equal(await page.locator(".project-new-tab").count(), 0)
      assert.equal(
        await page.evaluate(() => document.activeElement?.getAttribute("aria-selected")),
        "true",
        "the keyboard follows to the New tab",
      )
      const before = await tabs.count()
      await drawn(shownInside)
      await shownInside.locator(`#${kind}`).click()
      if (kind === "view")
        await page.getByRole("tab", { name: "Week one", selected: true }).waitFor()
      else
        await page.locator("[data-app-view]:not([hidden])").waitFor({ state: "detached" })
      assert.equal(
        await tabs.count(),
        before,
        `APPTAB-007 takes-its-place: ${kind} opens where the New tab was`,
      )
    }
    const closeShown = async () => {
      const count = await tabs.count()
      await page
        .locator(".project-tabs [role=tab][aria-selected=true]")
        .locator("xpath=..")
        .getByRole("button", { name: /^Close / })
        .click()
      await waitFor(
        () => tabs.count(),
        (now) => now === count - 1,
        abort,
        "the shown tab to close",
      )
    }
    await begin("sessions")
    await page.getByRole("heading", { name: "Chats", exact: true }).waitFor()
    await closeShown()
    await begin("artifacts")
    await page
      .locator(".project-tabs [aria-selected=true]")
      .getByText("Artifacts")
      .waitFor()
    assert.equal(
      await page.evaluate(() => document.activeElement?.getAttribute("aria-selected")),
      "true",
      "the keyboard follows to what took the New tab's place",
    )
    await closeShown()
    await begin("browser")
    await closeShown()
    await begin("view")
    await closeShown()
    await begin("newSession")
    await page.locator("[data-composer-field]:visible").first().waitFor()
    await closeShown()
    await back()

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
      (text) => text?.includes(OPENS) === true,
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

    await owner.plugins.setPermission(
      { pluginId: APP, permission: "window.change", on: false },
      { requestId: randomUUID() },
    )
    await waitFor(
      async () => {
        await press("page")
        return inside.locator("#said").textContent()
      },
      (text) => text?.includes("plugin_tabs_off") === true,
      abort,
      "an opening to be refused once the permission is off",
    )
    await page.getByText(/isn’t allowed to open tabs/).waitFor()
    assert.equal(await tabs.count(), 4, "tabs already open stay")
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

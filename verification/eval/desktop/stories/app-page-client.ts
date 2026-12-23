import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, openPagePlugin } from "../apps.ts"

const html = `<!doctype html><html><body>
<output id="project"></output>
<button id="start">Start</button><button id="note">Note</button><button id="stale">Note again</button><button id="open">Open chat</button><button id="issue">Open issue</button><button id="keys">List keys</button><output id="said"></output>
<script>
const client = nessa.client
const chat = crypto.randomUUID()
const say = (text) => { document.getElementById("said").textContent = text }
const press = (id, act) => {
  document.getElementById(id).onclick = () => act().then(say, (cause) => say([cause.name, nessa.refusal(cause), cause.applied, JSON.stringify(cause.details ?? null)].join(" ")))
}
nessa.onContext(({ projectId, view, place }) => {
  document.getElementById("project").textContent = [projectId, view, place].join(" ")
})
press("start", async () => {
  await client.sessions.create({ conversationId: chat, agent: ${JSON.stringify(AGENT)}, channelId: nessa.context.projectId, approvalMode: "auto" })
  await client.sessions.send({ conversationId: chat, executionId: crypto.randomUUID(), text: "Measure the first run.", attachments: [], files: [] })
  return "started with " + (await client.sessions.get({ conversationId: chat })).messages[0].userText
})
press("note", async () => "revision " + (await client.records.set({ key: "notes/1", json: "{}" })).revision)
press("stale", async () => "revision " + (await client.records.set({ key: "notes/1", json: "1", ifRevision: 0 })).revision)
press("keys", () => new Promise((resolve) => {
  window.addEventListener("message", ({ source, data }) => {
    if (source === window.parent && data.id === "own") resolve([typeof client.keys, data.error?.data?.code, data.error?.data?.applied].join(" "))
  })
  window.parent.postMessage({ jsonrpc: "2.0", id: "own", method: "nessa/call", params: { method: "credential.list", params: {} } }, "*")
}))
press("issue", async () => { await client.issues.create({ projectId: nessa.context.projectId, title: "Not allowed" }); return "opened an issue" })
async function open(left) {
  try {
    await nessa.open({ kind: "chat", conversationId: chat })
  } catch (cause) {
    if (nessa.refusal(cause) !== "not_found" || left === 0) throw cause
    await new Promise((resolve) => setTimeout(resolve, 200))
    return open(left - 1)
  }
  return "opened"
}
press("open", () => open(50))
</script></body></html>`

export default story(
  {
    rule: "PAGECLIENT-001",
    scenario: "page-works-through-the-client",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    const app = await openPagePlugin(owner, page, {
      appId: "client-notes",
      title: "Client notes",
      html,
      rights: ["chats.change", "workspace.change", "records.change"],
    })
    const reads = (id: string, wanted: RegExp, what: string) =>
      waitFor(
        () => app.locator(`#${id}`).textContent(),
        (text) => wanted.test(text ?? ""),
        abort,
        what,
      )
    const press = async (name: string, wanted: RegExp, what: string) => {
      await app.getByRole("button", { name, exact: true }).click()
      await reads("said", wanted, what)
    }

    await reads(
      "project",
      /^\S+ home sidebar$/,
      "PAGECLIENT-004: the page to be told its project, view and place",
    )
    await press(
      "Start",
      /^started with Measure the first run\.$/,
      "PAGECLIENT-002: a chat started, sent to and read through the client",
    )
    await press("Note", /^revision \d+$/, "PAGECLIENT-002: a record kept")
    await press(
      "Note again",
      /^Refusal app_record_conflict (no|unknown) \{"revision":\d+\}$/,
      "PAGECLIENT-003: the refusal to name the revision held",
    )
    await press(
      "Open issue",
      /^Refusal forbidden no /,
      "PAGECLIENT-003: the gateway to refuse what the plugin did not ask for",
    )
    await press(
      "List keys",
      /^undefined forbidden no$/,
      "GROUPS-006: no call for the person's keys, and the gateway to refuse one made by hand",
    )
    await app.getByRole("button", { name: "Open chat" }).click()
    await page
      .locator('.workspace-message[data-role="user"]')
      .filter({ hasText: "Measure the first run." })
      .first()
      .waitFor({ state: "visible" })
    assert.deepEqual(opened.errors(), [])
  },
)

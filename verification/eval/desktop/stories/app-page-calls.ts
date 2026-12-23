import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, openPagePlugin } from "../apps.ts"

const html = `<!doctype html><html><body>
<output id="project"></output>
<button id="start">Start</button><button id="note">Note</button><button id="stale">Note again</button><button id="issue">Open issue</button><button id="keys">List keys</button><output id="said"></output>
<script>
const { calls } = nessa
const chat = crypto.randomUUID()
const say = (text) => { document.getElementById("said").textContent = text }
const press = (id, act) => {
  document.getElementById(id).onclick = () => act().then(say, (cause) => say([cause.name, nessa.refusal(cause), cause.applied, JSON.stringify(cause.details ?? null)].join(" ")))
}
nessa.onContext(({ projectId }) => { document.getElementById("project").textContent = projectId })
press("start", async () => {
  await calls.sessions.create({ conversationId: chat, agent: ${JSON.stringify(AGENT)}, channelId: nessa.context.projectId, approvalMode: "auto" })
  await calls.sessions.send({ conversationId: chat, executionId: crypto.randomUUID(), text: "Measure the first run.", attachments: [], files: [] })
  const { messages } = await calls.sessions.get({ conversationId: chat })
  return "started with " + messages[0].userText
})
press("note", async () => "revision " + (await calls.records.set({ key: "notes/1", json: "{}" })).revision)
press("stale", async () => "revision " + (await calls.records.set({ key: "notes/1", json: "1", ifRevision: 0 })).revision)
press("issue", async () => { await calls.issues.create({ projectId: nessa.context.projectId, title: "Not allowed" }); return "opened an issue" })
press("keys", () => new Promise((resolve) => {
  window.addEventListener("message", ({ source, data }) => {
    if (source === window.parent && data.id === "own") resolve([typeof calls.keys, data.error?.data?.code, data.error?.data?.applied].join(" "))
  })
  window.parent.postMessage({ jsonrpc: "2.0", id: "own", method: "nessa/call", params: { method: "credential.list", params: {} } }, "*")
}))
</script></body></html>`

export default story(
  {
    rule: "PAGECLIENT-008",
    scenario: "page-works-through-the-calls",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const app = await openPagePlugin(owner, opened.page, {
      appId: "calls-notes",
      title: "Calls notes",
      html,
      rights: ["chats.change", "records.change"],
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

    await reads("project", /^\S+$/, "the page to be told its project")
    await press(
      "Start",
      /^started with Measure the first run\.$/,
      "a chat started, sent to and read by topic",
    )
    await press("Note", /^revision \d+$/, "a record kept")
    await press(
      "Note again",
      /^Refusal app_record_conflict (no|unknown) \{"revision":\d+\}$/,
      "the refusal to name the revision held, and what the gateway says of the change",
    )
    await press(
      "Open issue",
      /^Refusal forbidden no /,
      "the gateway to refuse what the plugin did not ask for",
    )
    await press(
      "List keys",
      /^undefined forbidden no$/,
      "GROUPS-006: no call for the person's keys, and the gateway to refuse one made by hand",
    )
    assert.deepEqual(opened.errors(), [])
  },
)

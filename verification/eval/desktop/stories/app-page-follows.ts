import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, openPagePlugin } from "../apps.ts"

const html = `<!doctype html><html><body>
<button id="start">Start</button><button id="remove">Remove plan</button><output id="failed"></output><output id="turns"></output><ul id="list"></ul>
<script>
const { records, sessions } = nessa.client
const chat = crypto.randomUUID()
const failed = (cause) => { document.getElementById("failed").textContent = String(cause) }
const press = (id, act) => { document.getElementById(id).onclick = () => act().catch(failed) }
let projectId
nessa.onContext((context) => { projectId = context.projectId })
async function show() {
  const held = new Map()
  for await (const { start, changes } of records.follow({ prefix: "notes/" })) {
    if (start) held.clear()
    for (const record of changes) held.set(record.key, record)
    document.getElementById("list").replaceChildren(...[...held.values()].map(({ key, json, sessionId }) => {
      const row = document.createElement("li")
      row.textContent = key + " = " + json + (sessionId === chat ? " by the agent" : " by the page")
      return row
    }))
  }
}
async function turns() {
  let ended = 0
  for await (const { changes } of sessions.follow(chat, { from: "first" })) {
    ended += changes.filter(({ kind }) => kind === "turn.ended").length
    document.getElementById("turns").textContent = ended + " ended"
  }
}
show().catch(failed)
press("start", async () => {
  await records.set({ key: "notes/plan", json: '"measure"' })
  await sessions.create({ sessionId: chat, agent: ${JSON.stringify(AGENT)}, projectId, approvalMode: "auto" })
  turns().catch(failed)
  await sessions.send({ sessionId: chat, turnId: crypto.randomUUID(), text: "Write it.", attachments: [], files: [] })
})
press("remove", () => records.delete({ key: "notes/plan" }))
</script></body></html>`

export default story(
  {
    rule: "FOLLOW-042",
    scenario: "a-page-is-told-what-an-agent-writes",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const app = await openPagePlugin(owner, opened.page, {
      appId: "live-notes",
      title: "Live notes",
      html,
      rights: ["sessions.change", "records.change"],
    })
    await world.agent(AGENT).queueTurn({
      steps: [
        {
          do: "tool",
          title: "Write a record",
          call: {
            server: "nessa-records",
            tool: "write_record",
            arguments: { key: "notes/result", value: 7 },
          },
        },
      ],
    })
    const rows = (wanted: readonly string[], what: string) =>
      waitFor(
        async () => ({
          rows: await app.locator("li").allTextContents(),
          failed: await app.locator("#failed").textContent(),
        }),
        ({ rows: shown }) => shown.join("|") === wanted.join("|"),
        abort,
        what,
      )

    await app.getByRole("button", { name: "Start" }).click()
    await rows(
      ['notes/plan = "measure" by the page', "notes/result = 7 by the agent"],
      "FOLLOW-042: the page to be told its own record and the agent's",
    )
    await waitFor(
      () => app.locator("#turns").textContent(),
      (text) => text === "1 ended",
      abort,
      "FOLLOW-042: the page to be told that the turn ended",
    )
    await app.getByRole("button", { name: "Remove plan" }).click()
    await rows(
      ["notes/result = 7 by the agent"],
      "FOLLOW-042: the deleted record to be gone from the page",
    )
    assert.equal(await app.locator("#failed").textContent(), "")
    assert.deepEqual(opened.errors(), [])
  },
)

import assert from "node:assert/strict"
import type { WebSocketRoute } from "playwright"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, openPagePlugin } from "../apps.ts"

const html = `<!doctype html><html><body>
<output id="project"></output>
<button id="start">Start</button><button id="send">Send</button><button id="read">Read</button><button id="write">Write</button><output id="said"></output>
<script>
const { client: calls } = nessa
const chat = crypto.randomUUID()
let presses = 0
nessa.onContext(({ projectId }) => { document.getElementById("project").textContent = projectId })
const press = (id, act) => {
  document.getElementById(id).onclick = () => {
    const say = (text) => { document.getElementById("said").textContent = ++presses + " " + text }
    act().then(say, (cause) => say([cause.name, cause.reason, nessa.refusal(cause), cause.applied].join(" ")))
  }
}
press("start", async () => {
  await calls.sessions.create({ sessionId: chat, agent: ${JSON.stringify(AGENT)}, projectId: nessa.context.projectId, approvalMode: "auto" })
  return "started"
})
press("send", async () => {
  await calls.sessions.send({ sessionId: chat, turnId: crypto.randomUUID(), text: "Measure the first run.", attachments: [], files: [] })
  const { messages } = await calls.sessions.get({ sessionId: chat })
  return "turns " + messages.length
})
press("read", async () => "records " + (await calls.records.list()).items.length)
press("write", async () => "revision " + (await calls.records.set({ key: "notes/1", json: "{}" })).revision)
</script></body></html>`

type Frame = { readonly id?: unknown; readonly method?: unknown }

type Cut = {
  readonly method: string
  readonly code: 4002 | 4010
  readonly after: "asked" | "answered"
}

export default story(
  {
    rule: "PAGECLIENT-010",
    scenario: "closed-session-in-a-window",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    let cut: Cut | undefined
    let asked: string[] = []
    let sockets = 0
    let pluginIsOpen = false
    await opened.page.routeWebSocket(
      /\/(?:browser\/session|connection)(?:\?|$)/,
      (socket: WebSocketRoute) => {
        const gateway = socket.connectToServer()
        if (!pluginIsOpen) return
        sockets += 1
        let answerTo: unknown
        const end = (code: number) => {
          cut = undefined
          void socket.close({ code, reason: "cut by the story" })
          void gateway.close()
        }
        socket.onMessage((message) => {
          const { id, method } = JSON.parse(String(message)) as Frame
          if (typeof method === "string" && /^(records|sessions)\./u.test(method))
            asked.push(method)
          if (cut !== undefined && cut.method === method) {
            if (cut.after === "asked") return end(cut.code)
            answerTo = id
          }
          gateway.send(message)
        })
        gateway.onMessage((message) => {
          if (cut !== undefined && answerTo !== undefined) {
            if ((JSON.parse(String(message)) as Frame).id === answerTo)
              return end(cut.code)
          }
          socket.send(message)
        })
      },
    )
    await opened.page.reload()
    const app = await openPagePlugin(owner, opened.page, {
      appId: "closed-notes",
      title: "Closed notes",
      html,
      rights: ["sessions.change", "records.change"],
    })
    pluginIsOpen = true
    let presses = 0
    const press = async (name: string, wanted: string, what: string, how?: Cut) => {
      cut = how
      asked = []
      presses += 1
      await app.getByRole("button", { name, exact: true }).click()
      await waitFor(
        () => app.locator("#said").textContent(),
        (text) => text === `${presses} ${wanted}`,
        abort,
        what,
      )
      return asked
    }

    await waitFor(
      () => app.locator("#project").textContent(),
      (text) => /^\S+$/u.test(text ?? ""),
      abort,
      "the page to be told its project",
    )
    await press("Start", "started", "a chat to start")
    assert.equal(sockets, 1)

    for (const code of [4010, 4002] as const) {
      const read = await press(
        "Read",
        "records 0",
        `a read to be asked again after close ${code}`,
        { method: "records.list", code, after: "asked" },
      )
      assert.deepEqual(read, ["records.list", "records.list"])
    }
    assert.equal(sockets, 3)

    const sent = await press(
      "Send",
      "turns 1",
      "a message whose answer was lost to be sent once",
      { method: "sessions.send", code: 4010, after: "answered" },
    )
    assert.deepEqual(sent, ["sessions.send", "sessions.send", "sessions.get"])

    const written = await press(
      "Write",
      "CallFailed lost app_session_closed unknown",
      "a change the gateway does not remember to fail as lost",
      { method: "records.set", code: 4010, after: "asked" },
    )
    assert.deepEqual(written, ["records.set"])
    await press("Write", "revision 1", "the next call to go through")
    assert.deepEqual(opened.errors(), [])
  },
)

import assert from "node:assert/strict"
import type { WebSocketRoute } from "playwright"
import { story, waitFor } from "../../src/index.ts"
import { appWorld, openPagePlugin } from "../apps.ts"

const html = `<!doctype html><html><body>
<button id="read">Read</button><button id="write">Write</button><output id="said"></output>
<script>
const { calls } = nessa
const press = (id, act) => {
  document.getElementById(id).onclick = () => act().then(
    (text) => { document.getElementById("said").textContent = text },
    (cause) => { document.getElementById("said").textContent = [cause.name, cause.reason, nessa.refusal(cause), cause.applied].join(" ") },
  )
}
press("read", async () => "read " + (await calls.records.list()).records.length)
press("write", async () => "revision " + (await calls.records.set({ key: "notes/1", json: "{}" })).revision)
</script></body></html>`

type Frame = { readonly type?: unknown; readonly method?: unknown }

export default story(
  {
    rule: "PAGECLIENT-009",
    scenario: "closed-session-in-a-window",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const app = await openPagePlugin(owner, opened.page, {
      appId: "closed-notes",
      title: "Closed notes",
      html,
      rights: ["records.change"],
    })
    const asked: string[] = []
    const closeOn = new Set<string>()
    await opened.page.routeWebSocket(/\/session(?:\?|$)/, (socket: WebSocketRoute) => {
      const gateway = socket.connectToServer()
      socket.onMessage((message) => {
        const { method } = JSON.parse(String(message)) as Frame
        if (typeof method === "string" && method.startsWith("record.")) {
          asked.push(method)
          if (closeOn.delete(method)) {
            void socket.close({ code: 4000, reason: "cut by the story" })
            void gateway.close()
            return
          }
        }
        gateway.send(message)
      })
    })
    const press = async (name: string, wanted: RegExp, what: string) => {
      await app.getByRole("button", { name, exact: true }).click()
      await waitFor(
        () => app.locator("#said").textContent(),
        (text) => wanted.test(text ?? ""),
        abort,
        what,
      )
    }

    closeOn.add("record.list")
    await press("Read", /^read 0$/, "a read to be asked again over the next session")
    assert.deepEqual(asked, ["record.list", "record.list"])

    closeOn.add("record.write")
    await press(
      "Write",
      /^CallFailed lost app_session_closed unknown$/,
      "a change that is not remembered to fail as lost",
    )
    await press("Write", /^revision \d+$/, "the next call to open a session")
    assert.deepEqual(asked.slice(2), ["record.write", "record.write"])
    assert.deepEqual(opened.errors(), [])
  },
)

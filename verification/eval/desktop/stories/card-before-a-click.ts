import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText } from "../../turns/turns.ts"
import {
  askAloud,
  cardLeaves,
  clicksMade,
  countdownEnds,
  openPanelPage,
  showField,
  showThing,
} from "../pages/hold-to-ask.ts"

const use = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool" as const,
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})

export default story(
  {
    rule: "ONSCREEN-031",
    scenario: "before-a-click",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const errors: string[] = []
    const opened = (path: string, height: number) =>
      openPanelPage({
        beside: hostWindow.page,
        path,
        height,
        endpoint: served.url.replace(/^http/, "ws"),
        credential: readFileSync(served.appTokenFile, "utf8").trim(),
        errors,
      })
    const panel = await opened("index.html", 760)
    const bar = await opened("ask.html", 280)
    const card = await opened("card.html", 420)
    const view = card.getByRole("region", { name: "Nessa" })
    const answered = async (count: number) => {
      const messages = await waitFor(
        async () => {
          const [chat] = (await client.sessions.list()).items
          return chat
            ? (await client.sessions.get({ sessionId: chat.sessionId })).messages
            : []
        },
        (all) => all.length === count && all.at(-1)?.status === "completed",
        abort,
        `ask ${count} to be answered`,
      )
      const last = messages.at(-1)
      assert.ok(last)
      return { answer: replyText(last) }
    }
    try {
      await panel
        .locator('[data-slot="chat-tabs-messages"]')
        .waitFor({ timeout: STEP_MS })

      const button = (name: string) => view.getByRole("button", { name })
      const asks = async (words: string, name: string, kind: string, hears = "by") => {
        const reason = `Because you said: ${words}.`
        const click = { at: { x: 500, y: 500 }, name, reason, kind }
        await codex.queueTurn({
          steps: [
            use("click", click, "done"),
            { do: "text", chunks: [`Heard: \${done.${hears}}`] },
            { do: "end" },
          ],
        })
        await askAloud(bar, words, abort)
        return reason
      }
      await showField(panel, { text: "" })

      await showThing(panel, { name: "Receipts", kind: "asked" })
      await asks("Open my receipts", "Receipts", "asked")
      assert.match((await answered(1)).answer, /Heard: It was clicked at once/)
      assert.equal(await clicksMade(panel), 1)
      assert.equal(await view.count(), 0, "a plain click shows no card")

      const reason = await asks("Go on", "Receipts", "unsure")
      await view.getByText("Click “Receipts” in Mail?").waitFor({ timeout: STEP_MS })
      await view.getByText(reason).waitFor({ timeout: STEP_MS })
      const labelAt = () =>
        button("Click in 6").evaluate((node) => {
          const label = document.createRange()
          label.setStart(node, 0)
          label.setEnd(node.querySelector("kbd") ?? node, 0)
          const all = node.getBoundingClientRect()
          const scale = all.width / (node as HTMLElement).offsetWidth
          return Math.round((label.getBoundingClientRect().x - all.x) / scale)
        })
      const isReady = (is: boolean) =>
        view
          .locator(`button:${is ? "enabled" : "disabled"}`, { hasText: "Click in 6" })
          .waitFor({ timeout: STEP_MS })
      await isReady(false)
      const before = await labelAt()
      await isReady(true)
      assert.equal(await labelAt(), before, "the words stay still as the keys arrive")
      assert.equal(await clicksMade(panel), 1, "it waits")
      await countdownEnds(panel)
      assert.match((await answered(2)).answer, /Heard: The countdown ended/)
      await cardLeaves(card)
      assert.equal(await clicksMade(panel), 2)

      await showThing(panel, { name: "Send", kind: "changes" })
      await asks("Finish this mail", "Send", "asked", "error")
      await view.getByText("Click “Send” in Mail?").waitFor({ timeout: STEP_MS })
      assert.equal(await button("Click in").count(), 0, "no countdown before it sends")
      await button("Don’t").click()
      assert.match((await answered(3)).answer, /Heard: stopped/)
      await cardLeaves(card)
      assert.equal(await clicksMade(panel), 2, "nothing was sent")

      await asks("Send it now", "Send", "changes")
      await view.getByText("Click “Send” in Mail?").waitFor({ timeout: STEP_MS })
      await button("Click").click()
      assert.match((await answered(4)).answer, /Heard: The person said yes/)
      assert.equal(await clicksMade(panel), 3)
      await cardLeaves(card)

      assert.deepEqual(errors, [])
    } finally {
      await card.close()
      await bar.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)

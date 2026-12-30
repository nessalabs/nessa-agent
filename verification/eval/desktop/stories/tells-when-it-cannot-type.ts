import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS, replyText } from "../../turns/turns.ts"
import { askAloud, fieldNow, openPanelPage, showField } from "../pages/hold-to-ask.ts"

const use = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool" as const,
  title: tool,
  call: { server: "nessa-agents", tool, arguments: args },
  save,
  keepErrors: true,
})

export default story(
  {
    rule: "ONSCREEN-009",
    scenario: "tells-when-it-cannot-type",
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
      return replyText(last)
    }
    const over = () =>
      waitFor(
        () => fieldNow(panel),
        ({ turns }) => turns === 0,
        abort,
        "Nessa Panel to let the field go",
      )
    try {
      await panel
        .locator('[data-slot="chat-tabs-messages"]')
        .waitFor({ timeout: STEP_MS })

      await showField(panel, { text: "Dear", keysHeld: true })
      await codex.queueTurn({
        steps: [
          use("read_field", {}, "read"),
          use("type_text", { text: " Mia", reading: 1 }, "typed"),
          { do: "text", chunks: ["Told: ${typed.error}. ${typed.meaning}"] },
          { do: "end" },
        ],
      })
      await askAloud(bar, "Finish the greeting", abort)
      const held = await answered(1)
      assert.ok(held.includes("Told: keys_held. "), held)
      assert.equal((await fieldNow(panel)).text, "Dear", "nothing was typed")
      await over()

      await showField(panel, null)
      await codex.queueTurn({
        steps: [
          use("read_field", {}, "read"),
          { do: "text", chunks: ["Told: ${read.error}"] },
          { do: "end" },
        ],
      })
      await askAloud(bar, "And now", abort)
      const nowhere = await answered(2)
      assert.ok(nowhere.includes("Told: not_asked_here"), nowhere)

      assert.deepEqual(errors, [])
    } finally {
      await bar.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)

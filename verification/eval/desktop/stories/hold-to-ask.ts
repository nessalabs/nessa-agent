import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS } from "../../turns/turns.ts"
import { openMicrophones, say, soundHeard } from "../pages/dictation.ts"
import { askAloud, askHost, hold, openPanelPage } from "../pages/hold-to-ask.ts"

export default story(
  {
    rule: "HOLDASK-003",
    scenario: "one-chat-gets-the-words-and-the-picture",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const errors: string[] = []
    const opened = (path: string, height: number) =>
      openPanelPage({
        beside: hostWindow.page,
        path,
        height,
        endpoint: served.url.replace(/^http/, "ws"),
        credential,
        errors,
      })
    const panel = await opened("index.html", 760)
    const bar = await opened("ask.html", 280)
    const chats = async () => (await client.sessions.list()).items
    const messages = async () => {
      const [chat] = await chats()
      return chat
        ? (await client.sessions.get({ sessionId: chat.sessionId })).messages
        : []
    }
    const askInTurn = async (words: string) => {
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["It is right."] }, { do: "end" }],
      })
      await askAloud(bar, words, abort)
    }
    try {
      await panel
        .locator('[data-slot="chat-tabs-messages"]')
        .waitFor({ timeout: STEP_MS })

      await askInTurn("Is this answer right?")
      const [first] = await waitFor(
        messages,
        (all) => all.length === 1 && all[0]?.status === "completed",
        abort,
        "the first ask to be answered",
      )
      assert.equal(first?.userText, "Is this answer right?")
      assert.equal(first?.attachments.length, 1, "the picture went with the words")

      await askInTurn("And the second step?")
      const both = await waitFor(
        messages,
        (all) => all.length === 2 && all[1]?.status === "completed",
        abort,
        "the second ask to be answered in the same chat",
      )
      assert.equal(both[1]?.userText, "And the second step?")
      assert.equal(both[1]?.attachments.length, 1)
      assert.equal((await chats()).length, 1, "both asks are in one chat")

      await hold(bar, "held")
      await bar.getByText("Listening…").waitFor({ timeout: STEP_MS })
      await say(bar, "never mind")
      await bar.getByText("never mind").waitFor({ timeout: STEP_MS })
      await hold(bar, "cancelled")
      await waitFor(
        () => openMicrophones(bar),
        (open) => open === 0,
        abort,
        "the microphone to close after another key",
      )

      await hold(bar, "held")
      await bar.getByText("Listening…").waitFor({ timeout: STEP_MS })
      await waitFor(
        () => openMicrophones(bar),
        (open) => open > 0,
        abort,
        "the microphone to open",
      )
      const heardBefore = await soundHeard(bar)
      await waitFor(
        () => soundHeard(bar),
        (heard) => heard !== heardBefore,
        abort,
        "sound to arrive",
      )
      await hold(bar, "let-go")
      await bar.getByText("Nessa didn’t hear anything").waitFor({ timeout: STEP_MS })

      assert.equal((await messages()).length, 2, "nothing else was sent")
      assert.equal((await askHost(panel)).notSent, 0, "the panel stayed out of the way")
      assert.deepEqual(errors, [])
    } finally {
      await bar.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)

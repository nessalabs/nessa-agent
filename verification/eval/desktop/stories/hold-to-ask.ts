import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { STEP_MS } from "../../turns/turns.ts"
import { giveMicrophone, openMicrophones, say } from "../pages/dictation.ts"

type AskWindow = Window & {
  __fakeHostHold: (phase: string, seen?: boolean) => number
  __fakeHostAsk: { barDone: number; notSent: number }
}

const hold = (page: Page, phase: "held" | "let-go" | "cancelled") =>
  page.evaluate((next) => (window as unknown as AskWindow).__fakeHostHold(next), phase)
const host = (page: Page) =>
  page.evaluate(() => (window as unknown as AskWindow).__fakeHostAsk)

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
    const { origin } = new URL(hostWindow.page.url())
    const errors: string[] = []
    const opened = async (path: string, height: number) => {
      const page = await hostWindow.page.context().newPage()
      page.on("pageerror", (error) => errors.push(error.message))
      await page.setViewportSize({ width: 420, height })
      await page.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential,
        panel: true,
      })
      await page.goto(`${origin}/${path}`, { waitUntil: "domcontentloaded" })
      await giveMicrophone(page)
      return page
    }
    const panel = await opened("index.html", 760)
    const bar = await opened("ask.html", 280)
    const chats = async () => (await client.sessions.list()).items
    const messages = async () => {
      const [chat] = await chats()
      return chat
        ? (await client.sessions.get({ sessionId: chat.sessionId })).messages
        : []
    }
    const askAloud = async (words: string) => {
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["It is right."] }, { do: "end" }],
      })
      await waitFor(
        () => hold(bar, "held"),
        (heard) => heard > 0,
        abort,
        "the bar to hear the keys",
      )
      await bar.getByText("Listening…").waitFor({ timeout: STEP_MS })
      await say(bar, words)
      await bar.getByText(words).waitFor({ timeout: STEP_MS })
      assert.equal(await bar.getByRole("img").count(), 0, "the bar shows no picture")
      await hold(bar, "let-go")
      await bar.locator('.ask-bar[data-shown="false"]').waitFor({
        state: "attached",
        timeout: STEP_MS,
      })
      assert.equal(await openMicrophones(bar), 0)
    }
    try {
      await panel
        .locator('[data-slot="chat-tabs-messages"]')
        .waitFor({ timeout: STEP_MS })

      await askAloud("Is this answer right?")
      const [first] = await waitFor(
        messages,
        (all) => all.length === 1 && all[0]?.status === "completed",
        abort,
        "the first ask to be answered",
      )
      assert.equal(first?.userText, "Is this answer right?")
      assert.equal(first?.attachments.length, 1, "the picture went with the words")

      await askAloud("And the second step?")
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
      await hold(bar, "let-go")
      await bar.getByText("Nessa didn’t hear anything").waitFor({ timeout: STEP_MS })

      assert.equal((await messages()).length, 2, "nothing else was sent")
      assert.equal((await host(panel)).notSent, 0, "the panel stayed out of the way")
      assert.deepEqual(errors, [])
    } finally {
      await bar.close()
      await panel.close()
      await hostWindow.close()
    }
  },
)

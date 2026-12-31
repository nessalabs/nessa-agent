import assert from "node:assert/strict"
import { sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation, waitForTurn } from "../../turns/turns.ts"
import { builtApp, PANEL } from "../native-app/built-app.ts"
import { end, publish, say, writeFile } from "../steps/artifacts.ts"

const HANGS_AFTER_MS = 1_500
const HANGS = `<!doctype html><h1>Hangs</h1>
<script>setTimeout(() => { for (;;) {} }, ${HANGS_AFTER_MS})</script>`
const TITLE = "Hanging page chat"
const COMPOSER = '[role="textbox"][aria-label="Message"], textarea[aria-label="Message"]'
const PANEL_PAGE = "tauri://localhost"
const REPLACED = "replacing it"
const LONGEST_MS = 10_000

export default story(
  {
    rule: "PANELWATCH-002",
    scenario: "panel-comes-back-from-a-hanging-page",
    needs: ["world.local", "world.window.native", "agent.mock"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed hanging page chat",
      abort,
    )
    await client.sessions.rename({ sessionId: conversationId, title: TITLE })
    const view = () => client.sessions.get({ sessionId: conversationId })
    const ask = async (text: string, steps: readonly unknown[]) => {
      const known = new Set((await view()).messages.map((each) => each.turnId))
      await kiro.queueTurn({ steps: [...steps, end] } as Parameters<
        typeof kiro.queueTurn
      >[0])
      await sendText(client, conversationId, text)
      return waitForTurn(
        client,
        conversationId,
        known,
        text,
        abort,
        `the turn for ${text}`,
      )
    }
    await ask("make a page", [
      writeFile("outputs/hangs.html", HANGS),
      publish("outputs/hangs.html"),
      say("Made it."),
    ])
    const artifactId = (await view()).artifacts[0]?.artifactId
    assert.ok(artifactId)

    const app = await builtApp(world, abort)
    let kept: readonly string[]
    try {
      const inspect = await app.inspected(PANEL)
      const panel = await inspect(PANEL_PAGE)
      await panel.until<boolean>(
        `(() => {
          const open = document.querySelector('[data-slot="chat-tabs-messages"]')
          const row = [...document.querySelectorAll("[data-slot=conversation-history-item]")]
            .find((each) => each.textContent.includes("${TITLE}"))
          if (row) row.click()
          else if (open?.getAttribute("aria-pressed") === "false") open.click()
          return row !== undefined
        })()`,
        (clicked) => clicked,
        "the chat to be listed in the panel",
      )
      await panel.until<string>(
        "document.body.innerText",
        (text) => text.includes("Made it."),
        "the panel to open the chat",
      )
      await panel.read(
        `document.querySelector('${COMPOSER}').focus();
         document.execCommand("insertText", false, "half a thought")`,
      )
      const askedAt = world.clock.wallNow()
      await ask("show the page", [
        {
          do: "tool",
          title: "Show a view",
          call: {
            server: "nessa-agents",
            tool: "show_view",
            arguments: {
              kind: "page",
              page: { artifactId, title: "Hangs", height: "short" },
              fallback: "A page.",
            },
          },
        },
        say("There it is."),
      ])
      await waitFor(
        () => app.output(),
        (said) => said.includes(REPLACED),
        abort,
        "the panel's host to replace the stuck window",
      )
      panel.close()
      const next = await inspect(PANEL_PAGE)
      const back = await next.until<{ card: string; typed: string }>(
        `(() => {
          const composer = document.querySelector('${COMPOSER}')
          return { card: document.querySelector("[data-page]")?.textContent ?? "",
                   typed: composer?.value ?? composer?.textContent ?? "" }
        })()`,
        ({ card }) => card.includes("This page stopped responding"),
        "the new panel to show the chat with the page that stopped",
      )
      next.close()
      const tookMs = world.clock.wallNow() - askedAt - HANGS_AFTER_MS
      assert.match(back.typed, /half a thought/)
      assert.ok(tookMs < LONGEST_MS, `the panel was back after ${Math.round(tookMs)} ms`)
      assert.equal(app.output().split(REPLACED).length, 2, "the panel was replaced once")
      process.stderr.write(`the panel was back after ${Math.round(tookMs)} ms\n`)
    } catch (error) {
      throw new Error(`${String(error)}\n${app.output().slice(-4_000)}`, { cause: error })
    } finally {
      kept = await app.stop()
      client.close()
    }
    assert.deepEqual(kept, [], "the built app left a process behind")
  },
)

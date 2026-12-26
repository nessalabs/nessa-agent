import assert from "node:assert/strict"
import type { SessionView } from "@nessa/client/internal"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { makeChannel, sendFromHome } from "../pages/channels.ts"
import { chat, openChat } from "../pages/chat.ts"
import { STEP_MS, isEnded, replyText, sendFromDock, waitForTurn } from "../turns.ts"

const HIDDEN = "Unposted words"

const post = (text: string, save = "posted") => ({
  do: "tool",
  title: "post_message",
  call: { server: "nessa-agents", tool: "post_message", arguments: { text } },
  save,
  keepErrors: true,
})
const say = (...chunks: string[]) => ({ do: "text", chunks })
const end = { do: "end" }

export default story(
  {
    rule: "POST-003",
    scenario: "lead-chat-shows-only-posts",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const codex = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page
    const made = await makeChannel(page, client, { name: "eval-posts" }, abort)
    const leadId = made.coordinatorSessionId
    assert.ok(typeof leadId === "string")
    const pane = page.locator(chat.focusedPane)
    const shows = (text: string) =>
      pane.getByText(text).first().waitFor({ state: "visible", timeout: STEP_MS })
    const preview = async () =>
      JSON.stringify(
        (await client.sessions.list()).items.find((each) => each.sessionId === leadId),
      )

    await claude.queueTurn({
      steps: [
        say(`${HIDDEN} while it looks.`),
        post("Three things are open."),
        say(`${HIDDEN} after the post.`),
        end,
      ],
    })
    const asked = "what is open"
    assert.equal(await sendFromHome(page, client, asked, abort), leadId)
    const first = await waitForTurn(
      client,
      leadId,
      new Set(),
      asked,
      abort,
      "the lead's posting turn to complete",
    )
    assert.equal(first.view.postsOnly, true)
    assert.deepEqual(first.view.tools, [])
    assert.equal(replyText(first.turn), "Three things are open.")
    await shows("Three things are open.")
    await waitFor(
      preview,
      (text) => text?.includes("Three things are open.") === true,
      abort,
      "the lead's line in the chat list to end on its post",
    )

    const dock = await openChat(page, leadId)
    const handOut = async (work: string, onReport: readonly unknown[]) => {
      await claude.queueTurn({
        steps: [
          {
            do: "tool",
            title: "create_thread",
            call: {
              server: "nessa-agents",
              tool: "create_thread",
              arguments: { message: `do: ${work}`, agent: "codex" },
            },
            save: "thread",
          },
          say(`A thread is on ${work}.`),
          end,
        ],
      })
      await codex.queueTurn({
        steps: [{ do: "pause", ms: 3_000 }, say(`${work} is done`), end],
      })
      const seen = await sendFromDock(client, leadId, dock, work)
      const handed = await waitForTurn(
        client,
        leadId,
        seen,
        work,
        abort,
        `the lead's turn for ${work} to complete`,
      )
      assert.equal(replyText(handed.turn), `A thread is on ${work}.`)
      await claude.queueTurn({ steps: onReport })
      const woken = (view: SessionView) =>
        view.messages.find(
          (each) =>
            !seen.has(each.turnId) &&
            each.turnId !== handed.turn.turnId &&
            isEnded(each.status),
        )
      const view = await waitFor(
        () => client.sessions.get({ sessionId: leadId }),
        (each) => woken(each) !== undefined,
        abort,
        `the report on ${work} to wake the lead`,
      )
      const turn = woken(view)
      assert.ok(turn !== undefined)
      assert.equal(turn.status, "completed")
      assert.equal(turn.userText, "")
      assert.equal(turn.agent, undefined)
      return replyText(turn)
    }
    assert.equal(
      await handOut("the audit", [
        say(`${HIDDEN} about the first report.`),
        post("The audit found a bug."),
        end,
      ]),
      "The audit found a bug.",
    )
    await shows("The audit found a bug.")
    assert.ok((await preview())?.includes("The audit found a bug."))
    assert.equal(
      await handOut("the cleanup", [say(`${HIDDEN} about the second report.`), end]),
      "",
    )
    await shows("A thread is on the cleanup.")
    assert.ok((await preview())?.includes("A thread is on the cleanup."))
    const shown = await pane.innerText()
    for (const hidden of [HIDDEN, "[Thread report]", "Agent report from", "post_message"])
      assert.equal(shown.includes(hidden), false, `the lead chat shows ${hidden}`)

    await codex.queueTurn({
      steps: [post("not here", "refused"), say("Refused: ${refused.error}"), end],
    })
    const ordinary = "post in an ordinary chat"
    const { sessionId } = await newChat(client, { agent: "codex" })
    await sendText(client, sessionId, ordinary)
    const refused = await waitForTurn(
      client,
      sessionId,
      new Set(),
      ordinary,
      abort,
      "the ordinary chat's turn to complete",
    )
    assert.equal(refused.view.postsOnly, undefined)
    assert.ok(replyText(refused.turn).includes("Refused: chat_shows_everything"))
    assert.deepEqual(window.errors(), [])
  },
)
